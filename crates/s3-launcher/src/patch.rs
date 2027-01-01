//! The separate GOG patch installer.
//!
//! GOG ships the last build of the game as a setup installer and, for the
//! copies of the build before it, a separate patch installer. The patch
//! keeps the tools of the GOG patcher and the new GOG metadata files
//! (`goggame-*.info`, `.script`, `.hashdb`); it carries no game file of its
//! own. The metadata is applied to the copy laid out from the setup.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};

/// True when the installer is a GOG patch and not a setup of the game.
///
/// The patcher keeps `xdelta3.exe` in its temporary files; a setup of the
/// game does not.
pub fn is_patch(path: &Path) -> bool {
    if !path.is_file()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        return false;
    }
    let Ok(inno) = inno::Inno::open(path) else {
        return false;
    };
    inno.file_entries().iter().any(|file| {
        file.destination().is_some_and(|destination| {
            destination
                .to_ascii_lowercase()
                .ends_with("xdelta3.exe")
        })
    })
}

/// The setup installer beside a patch installer.
pub fn sibling_setup(patch: &Path) -> Option<PathBuf> {
    let folder = patch.parent()?;
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path != patch && crate::installer::has_game(path))
        .collect();
    found.sort();
    found.into_iter().next()
}

/// The patch beside a setup installer, when there is one.
pub fn sibling_patch(setup: &Path) -> Option<PathBuf> {
    let folder = setup.parent()?;
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path != setup && is_patch(path))
        .collect();
    found.sort();
    found.into_iter().next()
}

/// The new files of the patch, written over the copy laid out from the
/// setup. Returns how many files were written.
pub fn apply(patch: &Path, root: &Path) -> Result<usize, String> {
    let mut inno = inno::Inno::open(patch)
        .map_err(|error| format!("cannot read the patch installer: {error}"))?;
    let mut script = None;
    let mut infos: Vec<(String, Vec<u8>)> = Vec::new();
    let mut hashdbs: Vec<Vec<u8>> = Vec::new();
    for item in inno.files() {
        let (_, data) =
            item.map_err(|error| format!("cannot read a file of the patch: {error}"))?;
        let content = crate::installer::content_of(&data, None);
        if content.starts_with(b"PK") {
            hashdbs.push(content);
            continue;
        }
        let Ok(text) = std::str::from_utf8(&content) else {
            continue;
        };
        if text.trim_start().starts_with('{') {
            if let Some(product) = first_quoted(text, "\"productId\"") {
                if text.contains("\"actions\"") {
                    script = Some((product, content));
                    continue;
                }
            }
            if text.contains("\"languages\"") {
                if let Some(language) = first_quoted(text, "\"languages\"") {
                    infos.push((language, content));
                }
            }
        }
    }
    let info_path = existing(root, ".info");
    let language = info_path
        .as_deref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| first_quoted(&text, "\"languages\""));
    let mut written = 0usize;
    if let Some((product, content)) = &script {
        let path = existing(root, ".script")
            .unwrap_or_else(|| root.join(format!("goggame-{product}.script")));
        write(&path, content)?;
        written += 1;
    }
    if let Some(path) = &info_path {
        let chosen = language
            .as_deref()
            .and_then(|wanted| infos.iter().find(|(code, _)| code == wanted))
            .or_else(|| infos.iter().find(|(code, _)| code == "en-US"));
        if let Some((_, content)) = chosen {
            write(path, content)?;
            written += 1;
        }
    }
    if let Some(path) = existing(root, ".hashdb") {
        let files = files_of(root);
        let mut best: Option<(usize, &Vec<u8>)> = None;
        for candidate in &hashdbs {
            let Some(names) = hashdb_names(candidate) else {
                continue;
            };
            let matches = names
                .iter()
                .filter(|name| files.contains(&normalize(name)))
                .count();
            if best.is_none_or(|(count, _)| matches > count) {
                best = Some((matches, candidate));
            }
        }
        if let Some((matches, content)) = best {
            if matches > 0 {
                write(&path, content)?;
                written += 1;
            }
        }
    }
    if written == 0 {
        return Err("the patch carries no file the launcher can apply".to_string());
    }
    Ok(written)
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn existing(root: &Path, suffix: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase());
            name.is_some_and(|name| name.starts_with("goggame-") && name.ends_with(suffix))
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

fn first_quoted(text: &str, key: &str) -> Option<String> {
    let rest = text.split(key).nth(1)?;
    let start = rest.find('"')?;
    let after = &rest[start + 1..];
    let end = after.find('"')?;
    Some(after[..end].to_string())
}

fn files_of(root: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    collect(root, root, &mut out);
    out
}

fn collect(base: &Path, folder: &Path, out: &mut HashSet<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(base, &path, out);
        } else if let Ok(relative) = path.strip_prefix(base) {
            out.insert(normalize(&relative.to_string_lossy()));
        }
    }
}

fn normalize(path: &str) -> String {
    path.replace('/', "\\").to_ascii_uppercase()
}

/// The file names inside the hash database of a patch.
///
/// The database is a zip with one entry; the entry is a count, then the
/// name of every file in a block of 1024 bytes and its hash in 32.
fn hashdb_names(zip: &[u8]) -> Option<Vec<String>> {
    let data = zip_first_entry(zip)?;
    if data.len() < 12 {
        return None;
    }
    let count = u32::from_le_bytes(data[8..12].try_into().ok()?) as usize;
    if data.len() != 12 + count * 1056 {
        return None;
    }
    let mut names = Vec::with_capacity(count);
    for index in 0..count {
        let start = 12 + index * 1056;
        let raw = &data[start..start + 1024];
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
        names.push(String::from_utf8_lossy(&raw[..end]).to_string());
    }
    Some(names)
}

/// The bytes of the first entry of a zip.
fn zip_first_entry(zip: &[u8]) -> Option<Vec<u8>> {
    let eocd = zip
        .windows(4)
        .rposition(|window| window == b"PK\x05\x06")?;
    let central = u32::from_le_bytes(zip.get(eocd + 16..eocd + 20)?.try_into().ok()?) as usize;
    let sig = zip.get(central..central + 4)?;
    if sig != b"PK\x01\x02" {
        return None;
    }
    let method = u16::from_le_bytes(zip.get(central + 10..central + 12)?.try_into().ok()?);
    let compressed = u32::from_le_bytes(zip.get(central + 20..central + 24)?.try_into().ok()?) as usize;
    let name_len = u16::from_le_bytes(zip.get(central + 28..central + 30)?.try_into().ok()?) as usize;
    let extra_len = u16::from_le_bytes(zip.get(central + 30..central + 32)?.try_into().ok()?) as usize;
    let comment_len = u16::from_le_bytes(zip.get(central + 32..central + 34)?.try_into().ok()?) as usize;
    let local = u32::from_le_bytes(zip.get(central + 42..central + 46)?.try_into().ok()?) as usize;
    if zip.get(local..local + 4)? != b"PK\x03\x04" {
        return None;
    }
    let local_name = u16::from_le_bytes(zip.get(local + 26..local + 28)?.try_into().ok()?) as usize;
    let local_extra = u16::from_le_bytes(zip.get(local + 28..local + 30)?.try_into().ok()?) as usize;
    let start = local + 30 + local_name + local_extra;
    let end = start + compressed;
    let raw = zip.get(start..end)?;
    if method == 0 {
        return Some(raw.to_vec());
    }
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(raw)
        .read_to_end(&mut out)
        .ok()?;
    let _ = (name_len, extra_len, comment_len);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored_zip(name: &str, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        let central = out.len() as u32;
        out.extend_from_slice(b"PK\x01\x02");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        let cd_size = out.len() as u32 - central;
        out.extend_from_slice(b"PK\x05\x06");
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&central.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn the_names_of_the_hash_database_are_read() {
        let mut database = vec![0u8; 12];
        database[8..12].copy_from_slice(&1u32.to_le_bytes());
        let mut entry = vec![0u8; 1056];
        entry[..7].copy_from_slice(b"S3.EXE\0");
        database.extend_from_slice(&entry);
        let zip = stored_zip("goggame-1207659185.hashdb", &database);
        let names = hashdb_names(&zip).unwrap();
        assert_eq!(names, vec!["S3.EXE".to_string()]);
    }

    #[test]
    fn the_language_is_the_first_quoted_word_after_its_key() {
        let text = "{\n \"languages\": [\n \"pl-PL\"\n ]\n}";
        assert_eq!(
            first_quoted(text, "\"languages\"").as_deref(),
            Some("pl-PL")
        );
    }
}
