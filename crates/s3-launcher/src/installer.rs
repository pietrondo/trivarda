//! Lays the game out of a GOG installer.
//!
//! The `inno` crate reads the installer and gives its files, but a GOG
//! installer keeps the name of every file in the condition that installs
//! it, and the crate reads that condition and drops it. So the header of
//! the installer is read again here, to get the names back.

use std::collections::HashSet;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

/// The name and the size the installer gives to a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// Where the file goes, relative to the folder of the game.
    pub path: Option<String>,
    /// The size of the file, as the installer says it.
    pub size: Option<u64>,
}

/// What the extraction of an installer did.
#[derive(Clone, Debug)]
pub struct Report {
    /// The folder the game was laid out in.
    pub root: PathBuf,
    /// How many files were written.
    pub files: usize,
    /// How many bytes were written.
    pub bytes: u64,
    /// How many files got the name the installer gives them.
    pub named: usize,
    /// How many files of the separate patch were written over the copy.
    pub patched: usize,
}

/// True when the path is an installer the launcher can read.
pub fn is_installer(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
}

/// The setup installer to read and the patch beside it, when there is one.
///
/// The path may name the setup installer, the separate patch installer, or
/// the folder that holds them.
pub fn installer_for(path: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
    if path.is_dir() {
        let setup = find_setup(path)?;
        let patch = crate::patch::sibling_patch(&setup);
        return Some((setup, patch));
    }
    if !is_installer(path) || inno::Inno::open(path).is_err() {
        return None;
    }
    if crate::patch::is_patch(path) {
        let setup = crate::patch::sibling_setup(path)?;
        return Some((setup, Some(path.to_path_buf())));
    }
    let patch = crate::patch::sibling_patch(path);
    Some((path.to_path_buf(), patch))
}

/// The setup installer of the game in a folder.
fn find_setup(folder: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_installer(path) && has_game(path))
        .collect();
    found.sort();
    found.into_iter().next()
}

/// True when the installer carries S3.EXE, so it is a setup of the game.
pub(crate) fn has_game(installer: &Path) -> bool {
    let Ok(inno) = inno::Inno::open(installer) else {
        return false;
    };
    let offset = u64::try_from(inno.setup_loader().header_offset()).unwrap_or_default();
    let Ok(header) = header_bytes(installer, offset, inno.version()) else {
        return false;
    };
    let needle = wide("S3.EXE");
    header
        .windows(needle.len())
        .any(|window| window == needle.as_slice())
}

/// The folder where the game of an installer is laid out.
pub fn folder_of(installer: &Path, data_dir: &Path) -> PathBuf {
    let name = installer
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "game".to_string());
    data_dir.join("games").join(name)
}

/// Lays the game out of the installer in the folder given.
///
/// The files are written with the names the installer gives them, so the
/// folder is the copy of the game the player would have after an install.
pub fn extract(installer: &Path, root: &Path) -> Result<Report, String> {
    let mut inno =
        inno::Inno::open(installer).map_err(|error| format!("cannot read the installer: {error}"))?;
    let offset = u64::try_from(inno.setup_loader().header_offset()).unwrap_or_default();
    let header = header_bytes(installer, offset, inno.version())?;
    let entries = entries(&inno, &header);
    let mut report = Report {
        root: root.to_path_buf(),
        files: 0,
        bytes: 0,
        named: 0,
        patched: 0,
    };
    for item in inno.files() {
        let (entry, data) =
            item.map_err(|error| format!("cannot read a file of the installer: {error}"))?;
        let info = entries.get(entry.index());
        let content = content_of(&data, info.and_then(|entry| entry.size));
        let relative = info
            .and_then(|entry| entry.path.clone())
            .unwrap_or_else(|| fallback_of(entry.file().destination()));
        let path = safe_path(root, &relative)
            .ok_or_else(|| format!("the installer puts the file {relative} outside the game"))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("cannot make the folder {}: {error}", parent.display()))?;
        }
        std::fs::write(&path, &content)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        report.files += 1;
        report.bytes += content.len() as u64;
        if info.and_then(|entry| entry.path.as_ref()).is_some() {
            report.named += 1;
        }
    }
    Ok(report)
}

/// The header of the installer, with the names of the files in it.
///
/// The header is a stream of its own, packed in blocks of four kilobytes
/// with a checksum in front of each of them.
fn header_bytes(
    installer: &Path,
    offset: u64,
    version: inno::version::InnoVersion,
) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    std::fs::File::open(installer)
        .and_then(|mut file| file.read_to_end(&mut data))
        .map_err(|error| format!("cannot read the installer: {error}"))?;
    // The version of the installer comes before its header.
    let mut at = offset as usize + 64;
    if at + 5 > data.len() {
        return Err("the installer has no header".to_string());
    }
    // The checksum of the header, then its size, then the way it is packed.
    at += 4;
    let (size, compressed) = if version >= (6, 7) {
        let size = u64::from_le_bytes(
            data[at..at + 8]
                .try_into()
                .map_err(|_| "the header of the installer is broken".to_string())?,
        ) as usize;
        at += 8;
        (size, data[at] != 0)
    } else {
        let size = u32::from_le_bytes(
            data[at..at + 4]
                .try_into()
                .map_err(|_| "the header of the installer is broken".to_string())?,
        ) as usize;
        at += 4;
        (size, data[at] != 0)
    };
    at += 1;
    if at + size > data.len() {
        return Err("the header of the installer is broken".to_string());
    }
    // The blocks of the header, each of them with a checksum in front.
    let blocks = &data[at..at + size];
    let mut packed = Vec::with_capacity(size);
    let mut block = 0;
    while block < blocks.len() {
        block += 4;
        let length = std::cmp::min(4096, blocks.len() - block);
        packed.extend_from_slice(&blocks[block..block + length]);
        block += length;
    }
    let mut header = Vec::new();
    if compressed && version >= (4, 1, 6) {
        if packed.len() < 5 {
            return Err("the header of the installer is broken".to_string());
        }
        let props = packed[0];
        let dictionary = u32::from_le_bytes(packed[1..5].try_into().unwrap_or_default());
        let mut reader = lzma_rust2::LzmaReader::new_with_props(
            &packed[5..],
            u64::MAX,
            props,
            dictionary,
            None,
        )
        .map_err(|error| format!("cannot unpack the header of the installer: {error}"))?;
        reader
            .read_to_end(&mut header)
            .map_err(|error| format!("cannot unpack the header of the installer: {error}"))?;
    } else {
        flate2::read::ZlibDecoder::new(&packed[..])
            .read_to_end(&mut header)
            .map_err(|error| format!("cannot unpack the header of the installer: {error}"))?;
    }
    Ok(header)
}

/// The name and the size the installer gives to every file.
fn entries<R: Read + Seek>(inno: &inno::Inno<R>, header: &[u8]) -> Vec<Entry> {
    let destinations: Vec<Option<&str>> = inno
        .file_entries()
        .iter()
        .map(|file| file.destination())
        .collect();
    let known: HashSet<&str> = destinations.iter().flatten().copied().collect();
    let strings = strings(header);
    let mut out: Vec<Entry> = Vec::with_capacity(destinations.len());
    // The header writes the files in the order of the entries, so the
    // place of every destination is found from the place of the one before.
    let mut from = 0usize;
    for destination in &destinations {
        let mut entry = Entry::default();
        let Some(text) = destination else {
            out.push(entry);
            continue;
        };
        let Some(index) = find(header, &strings, from, text) else {
            out.push(entry);
            continue;
        };
        from = index + 1;
        // The name of the file is in the condition that installs it, which
        // comes after the destination of the file and before the one of the
        // next file.
        let mut after: Option<(String, Vec<u64>)> = None;
        for (place, (_, text)) in strings.iter().enumerate().skip(index) {
            if place > index && known.contains(text.as_str()) {
                break;
            }
            if let Some(rest) = text.find("after_install") {
                let (id, _, sizes) = condition(&text[rest..]);
                after = Some((id, sizes));
            } else if let Some(rest) = text.find("before_install") {
                let (id, path, _) = condition(&text[rest..]);
                // The name comes with the id of the file it belongs to.
                if after.as_ref().is_some_and(|(other, _)| other == &id) {
                    entry.path = path.map(|path| path.replace('\\', "/"));
                }
                if let Some((other, sizes)) = &after {
                    if other == &id {
                        entry.size = sizes.iter().copied().max();
                    }
                }
            }
        }
        out.push(entry);
    }
    out
}

/// The name of a file the installer does not name.
///
/// A file of the game keeps the place the installer gives it, and a file
/// of the installer itself goes to the parts.
fn fallback_of(destination: Option<&str>) -> String {
    let Some(destination) = destination else {
        return "parts/file".to_string();
    };
    if let Some(rest) = destination.strip_prefix("{app}") {
        let rest = rest.trim_start_matches(['/', '\\']);
        if !rest.is_empty() {
            return rest.replace('\\', "/");
        }
    }
    let name = destination.rsplit(['/', '\\']).next().unwrap_or("file");
    format!("parts/{name}")
}

/// The bytes of a file of the installer.
///
/// GOG packs every file of its own, so the bytes come out of a stream of
/// zlib. The size the installer gives tells whether the file was packed.
pub(crate) fn content_of(data: &[u8], size: Option<u64>) -> Vec<u8> {
    let mut unpacked = Vec::new();
    let packed = flate2::read::ZlibDecoder::new(data)
        .read_to_end(&mut unpacked)
        .is_ok()
        && !unpacked.is_empty();
    match size {
        Some(size) => {
            if unpacked.len() as u64 == size {
                return unpacked;
            }
            if data.len() as u64 == size {
                return data.to_vec();
            }
            if packed {
                unpacked
            } else {
                data.to_vec()
            }
        }
        None => {
            if packed {
                unpacked
            } else {
                data.to_vec()
            }
        }
    }
}

/// The path of a file of the installer, inside the folder of the game.
fn safe_path(root: &Path, relative: &str) -> Option<PathBuf> {
    let mut path = root.to_path_buf();
    for part in relative.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        path.push(part);
    }
    Some(path)
}

/// The strings of the header, with the place they sit at.
fn strings(header: &[u8]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for align in 0..2 {
        let mut at = align;
        while at + 1 < header.len() {
            let mut chars: Vec<u8> = Vec::new();
            while at + 1 < header.len() {
                let unit = u16::from_le_bytes([header[at], header[at + 1]]);
                if (0x20..0x7f).contains(&unit) {
                    chars.push(unit as u8);
                    at += 2;
                } else {
                    break;
                }
            }
            if chars.len() >= 4 {
                out.push((
                    at - chars.len() * 2,
                    String::from_utf8_lossy(&chars).to_string(),
                ));
            }
            at += 2;
        }
    }
    out.sort_by_key(|(offset, _)| *offset);
    out
}

/// The place of a string of the header.
fn find(
    header: &[u8],
    strings: &[(usize, String)],
    from: usize,
    text: &str,
) -> Option<usize> {
    let needle = wide(text);
    let start = strings.get(from).map_or(0, |(offset, _)| *offset);
    let found = header[start..]
        .windows(needle.len())
        .position(|window| window == needle.as_slice())?;
    let offset = start + found;
    // The string that holds the text is the last one that begins
    // before it.
    let index = strings
        .iter()
        .rposition(|(place, _)| *place <= offset)
        .unwrap_or(0);
    Some(index)
}

/// A string of the header, as the installer writes it.
fn wide(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

/// The parts of a condition of the installer: the id of the file, the
/// name it gets, and the sizes it has.
fn condition(text: &str) -> (String, Option<String>, Vec<u64>) {
    let mut parts = quoted(text);
    let id = parts.next().unwrap_or_default().to_string();
    let path = parts.next().map(str::to_string);
    // The numbers are written after the name of the file, so the id of the
    // file does not add any of them.
    let tail = match text.find('\'') {
        Some(start) => match text[start + 1..].find('\'') {
            Some(end) => &text[start + 2 + end..],
            None => "",
        },
        None => "",
    };
    (id, path, numbers(tail))
}

/// The parts of a condition of the installer, between the quotes.
fn quoted(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let start = rest.find('\'')?;
        let after = &rest[start + 1..];
        let end = after.find('\'')?;
        rest = &after[end + 1..];
        Some(&after[..end])
    })
}

/// The numbers of a condition of the installer.
fn numbers(text: &str) -> Vec<u64> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        rest = &rest[start..];
        let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        if let Ok(number) = rest[..end].parse::<u64>() {
            out.push(number);
        }
        rest = &rest[end..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_file_is_in_its_condition() {
        let text = "before_install('e13a8600c4cc496f5d1cf00a7f07996f', 'GFX\\Siedler3_00.f8007e01f.dat', 1)";
        let (id, path, _) = condition(text);
        assert_eq!(id, "e13a8600c4cc496f5d1cf00a7f07996f");
        assert_eq!(path.as_deref(), Some("GFX\\Siedler3_00.f8007e01f.dat"));
    }

    #[test]
    fn the_size_of_a_file_is_the_biggest_number_of_its_condition() {
        let text = "after_install('e13a8600c4cc496f5d1cf00a7f07996f', 350692, 993674)";
        let (id, path, sizes) = condition(text);
        assert_eq!(id, "e13a8600c4cc496f5d1cf00a7f07996f");
        assert_eq!(path, None);
        assert_eq!(sizes.into_iter().max(), Some(993674));
    }

    #[test]
    fn the_files_of_the_game_stay_in_the_folder_of_the_game() {
        let root = Path::new("/game");
        assert_eq!(
            safe_path(root, "GFX/Siedler3_00.dat"),
            Some(PathBuf::from("/game/GFX/Siedler3_00.dat"))
        );
        assert_eq!(safe_path(root, "../outside.dat"), None);
    }

    #[test]
    fn the_strings_of_the_header_are_found() {
        let header: Vec<u8> = wide("GFX\\Siedler3_00.dat")
            .into_iter()
            .chain(std::iter::repeat(0).take(4))
            .collect();
        let found = strings(&header);
        assert!(found.iter().any(|(_, text)| text.contains("Siedler3_00.dat")));
    }
}

