//! The bigger pictures of the game.
//!
//! The pictures of the game are in containers of their own, in the GFX
//! folder of the copy of the player. The launcher reads the containers of
//! the copy, makes the pictures of them bigger and writes them in the data
//! folder of the launcher, with the names they have in the copy: the game
//! reads the files of the data folder first, so it reads the bigger
//! pictures. Nothing of the game is copied into the program of the launcher.

use std::path::Path;

/// The magic of the header of a container of pictures.
const MAGIC: u32 = 267_012;
/// The size of the header of a container of pictures.
const HEADER: usize = 96;
/// The place of the table of the pictures in the body of the container.
const TABLE: usize = 0x6C;
/// The first pointer of the header that points inside the file.
const FIRST_POINTER: usize = 15;
/// The number of the pointers of the header that point inside the file.
const POINTERS: usize = 6;

/// What the launcher did with the pictures of the copy of the player.
#[derive(Debug, Default)]
pub struct Report {
    /// The files that were made bigger.
    pub files: usize,
    /// The pictures that were made bigger.
    pub pictures: usize,
    /// The files that were left alone: their container is not decoded yet.
    pub skipped: usize,
    /// The files that were taken away: the game reads the pictures of its
    /// copy again.
    pub removed: usize,
}

/// Makes the pictures of the copy of the game bigger, or takes them away.
///
/// The bigger pictures are written in the GFX folder of the data folder of
/// the launcher, with the names they have in the copy of the player: the
/// game reads them first.
pub fn apply(game_root: &Path, data_dir: &Path, bigger: bool) -> Result<Report, String> {
    if bigger {
        make_bigger(game_root, data_dir)
    } else {
        remove(game_root, data_dir)
    }
}

/// Makes the pictures of the copy of the game bigger.
pub fn make_bigger(game_root: &Path, data_dir: &Path) -> Result<Report, String> {
    let source = game_root.join("GFX");
    let target = data_dir.join("GFX");
    let mut report = Report::default();
    for path in files(&source) {
        let Some(name) = path.file_name().map(|name| name.to_owned()) else {
            continue;
        };
        let Ok(data) = std::fs::read(&path) else {
            report.skipped += 1;
            continue;
        };
        // The container of a set of pictures is not decoded yet, except the
        // one of the pictures of the interface: the others are left alone.
        let Some((bigger, pictures)) = bigger_container(&data) else {
            report.skipped += 1;
            continue;
        };
        std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;
        let path = target.join(name);
        std::fs::write(&path, &bigger)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        report.files += 1;
        report.pictures += pictures;
    }
    Ok(report)
}

/// Takes the bigger pictures away: the game reads the pictures of its copy
/// again.
pub fn remove(game_root: &Path, data_dir: &Path) -> Result<Report, String> {
    let mut report = Report::default();
    let target = data_dir.join("GFX");
    for path in files(&target) {
        let Some(name) = path.file_name() else {
            continue;
        };
        // Only the files of the copy of the game are taken away: the
        // folder of the data is ours, but the game may keep other files in
        // it.
        if !game_root.join("GFX").join(name).is_file() {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            report.removed += 1;
        }
    }
    Ok(report)
}

/// The files of a folder that can be containers of pictures.
fn files(folder: &Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .map(|extension| extension.eq_ignore_ascii_case("dat"))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    files
}

/// One picture of a container.
struct Picture {
    width: u16,
    height: u16,
    /// The four bytes that follow the size of the picture.
    extra: [u8; 4],
    /// The words of the picture: the pixels and the mark of the end of
    /// every row.
    words: Vec<u16>,
}

/// A container of pictures we know how to read.
struct Container {
    /// The header of the container.
    header: Vec<u8>,
    /// The body of the container, between the header and the table of the
    /// pictures.
    body: Vec<u8>,
    /// The pictures, in the order of the container.
    pictures: Vec<Picture>,
    /// The bytes that follow the last picture: the sections of the file.
    tail: Vec<u8>,
    /// Where the last picture ends: the tail starts there.
    end: usize,
}

/// Reads the number of four bytes at a place.
fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Reads the number of two bytes at a place.
fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at + 2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

/// The container of the pictures, when it is one we know.
///
/// The container has a header of 24 numbers, a body of three numbers, a
/// table with the place of every picture but the first, and the pictures
/// one after the other. Every picture has its size, four bytes of its own
/// and its pixels: every row of the pixels ends with a mark that says how
/// wide the picture is.
fn container(data: &[u8]) -> Option<Container> {
    if data.len() < HEADER || read_u32(data, 0)? != MAGIC {
        return None;
    }
    // The size of the file is written in the header: it must be the size.
    if read_u32(data, 48)? as usize != data.len() {
        return None;
    }
    // The third number of the body is the place of the first picture: the
    // table of the pictures is between the body and the first picture.
    let first = read_u32(data, 0x68)? as usize;
    if first < TABLE || (first - TABLE) % 4 != 0 {
        return None;
    }
    let count = (first - TABLE) / 4;
    let mut places = vec![first];
    for index in 0..count {
        places.push(read_u32(data, TABLE + 4 * index)? as usize);
    }
    let mut pictures = Vec::with_capacity(places.len());
    for index in 0..places.len() {
        let at = places[index];
        let width = read_u16(data, at)?;
        let height = read_u16(data, at + 2)?;
        let extra = data.get(at + 4..at + 8)?.try_into().ok()?;
        let words = words(data, at + 8, width, height)?;
        let size = 8 + 2 * words.len();
        // The pictures follow one another: the end of one is the
        // beginning of the next.
        if index + 1 < places.len() && at + size != places[index + 1] {
            return None;
        }
        pictures.push(Picture {
            width,
            height,
            extra,
            words,
        });
    }
    let last = pictures.len() - 1;
    let end = places[last] + 8 + 2 * pictures[last].words.len();
    Some(Container {
        header: data[..HEADER].to_vec(),
        body: data[0x60..0x6C].to_vec(),
        pictures,
        tail: data[end..].to_vec(),
        end,
    })
}

/// The words of a picture: the pixels of every row and the mark of the end
/// of the row. The last row has no mark: the picture ends with it.
fn words(data: &[u8], at: usize, width: u16, height: u16) -> Option<Vec<u16>> {
    let width = width as usize;
    let height = height as usize;
    if width == 0 || height == 0 || width > 1024 || height > 1024 {
        return None;
    }
    let count = (width + 1) * height - 1;
    let bytes = data.get(at..at + 2 * count)?;
    let mut words = Vec::with_capacity(count);
    for index in 0..count {
        words.push(u16::from_le_bytes([bytes[2 * index], bytes[2 * index + 1]]));
    }
    // Every row but the last one ends with its mark.
    for row in 0..height - 1 {
        let mark = words[row * (width + 1) + width];
        if mark != (0x8000 | width as u16) {
            return None;
        }
    }
    Some(words)
}

/// The container with its pictures twice as big.
///
/// Every pixel becomes a block of four, every row is doubled and the
/// picture says how big it is now. The places of the pictures are written
/// again, the size of the file is written again and the pointers that
/// point at the end of the file are moved.
fn bigger_container(data: &[u8]) -> Option<(Vec<u8>, usize)> {
    let container = container(data)?;
    let count = container.pictures.len() - 1;
    // The table of the pictures keeps its place: the first picture starts
    // where it started.
    let mut places = Vec::with_capacity(count + 1);
    let mut at = TABLE + 4 * count;
    places.push(at);
    let mut records = Vec::with_capacity(container.pictures.len());
    for picture in &container.pictures {
        let words = bigger_words(picture);
        at += 8 + 2 * words.len();
        places.push(at);
        records.push((picture, words));
    }
    let delta = at as i64 - container.end as i64;
    let mut header = container.header.clone();
    // The pointers of the header point at the end of the file: the end is
    // further away now.
    for index in 0..POINTERS {
        let at = (FIRST_POINTER + index) * 4;
        let pointer = read_u32(&header, at)? as usize;
        if pointer < container.end {
            // The pointer points inside the pictures: this container is not
            // one we know how to rebuild.
            return None;
        }
        let moved = (pointer as i64 + delta) as u32;
        header[at..at + 4].copy_from_slice(&moved.to_le_bytes());
    }
    let mut out = Vec::with_capacity(at + container.tail.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&container.body);
    for index in 1..=count {
        out.extend_from_slice(&(places[index] as u32).to_le_bytes());
    }
    for (picture, words) in &records {
        out.extend_from_slice(&(picture.width * 2).to_le_bytes());
        out.extend_from_slice(&(picture.height * 2).to_le_bytes());
        out.extend_from_slice(&picture.extra);
        for word in words {
            out.extend_from_slice(&word.to_le_bytes());
        }
    }
    out.extend_from_slice(&container.tail);
    // The size of the file is in the header.
    let size = (out.len() as u32).to_le_bytes();
    out[48..52].copy_from_slice(&size);
    Some((out, container.pictures.len()))
}

/// The words of a picture twice as big.
///
/// Every pixel becomes a block of four and every row is doubled. The mark
/// of the end of a row says how wide the picture is now.
fn bigger_words(picture: &Picture) -> Vec<u16> {
    let width = picture.width as usize;
    let height = picture.height as usize;
    let mut words = Vec::with_capacity((2 * width + 1) * 2 * height - 1);
    for row in 0..height {
        let pixels = &picture.words[row * (width + 1)..row * (width + 1) + width];
        for line in 0..2 {
            for pixel in pixels {
                words.push(*pixel);
                words.push(*pixel);
            }
            // The last row of the picture has no mark: the picture ends
            // with it.
            if row < height - 1 || line == 0 {
                words.push(0x8000 | (2 * width) as u16);
            }
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A container of pictures, made here and not read from the copy of
    /// the game: no file of the game is needed to try the launcher.
    fn build(pictures: &[(u16, u16, &[u16])]) -> Vec<u8> {
        let count = pictures.len() - 1;
        let first = TABLE + 4 * count;
        let mut table = Vec::new();
        let mut records = Vec::new();
        let mut at = first;
        for (index, (width, height, words)) in pictures.iter().enumerate() {
            if index > 0 {
                table.extend_from_slice(&(at as u32).to_le_bytes());
            }
            let mut record = Vec::new();
            record.extend_from_slice(&width.to_le_bytes());
            record.extend_from_slice(&height.to_le_bytes());
            record.extend_from_slice(&[1, 1, *width as u8, 128]);
            for word in *words {
                record.extend_from_slice(&word.to_le_bytes());
            }
            at += record.len();
            records.extend_from_slice(&record);
        }
        let mut file = vec![0u8; HEADER];
        write(&mut file, 0, MAGIC);
        write(&mut file, 14, HEADER as u32);
        // The pointers of the header point at the tail of the file.
        let tail = HEADER + 12 + table.len() + records.len();
        for index in 0..POINTERS {
            write(&mut file, (FIRST_POINTER + index) * 4, (tail + index) as u32);
        }
        file.extend_from_slice(&[0u8; 8]);
        file.extend_from_slice(&(first as u32).to_le_bytes());
        file.extend_from_slice(&table);
        file.extend_from_slice(&records);
        file.extend_from_slice(&[0xAA; 8]);
        let size = file.len() as u32;
        write(&mut file, 48, size);
        file
    }

    /// Writes a number of four bytes at a place.
    fn write(data: &mut [u8], at: usize, value: u32) {
        data[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn the_pictures_of_a_container_are_made_bigger() {
        // Two pictures: the first has two rows of two pixels, the second
        // one has a row of two pixels. The first pixel of the first row
        // is transparent, and every row but the last one ends with its
        // mark.
        let file = build(&[
            (2, 2, &[0x8000 | 0x1111, 0x5678, 0x8000 | 2, 0x9ABC, 0xDEF0]),
            (2, 1, &[0x1111, 0x2222]),
        ]);
        let (bigger, pictures) = bigger_container(&file).expect("the container is read");
        assert_eq!(pictures, 2);
        // The new container is one we can read again.
        let container = container(&bigger).expect("the new container is read");
        assert_eq!(container.pictures.len(), 2);
        assert_eq!(container.pictures[0].width, 4);
        assert_eq!(container.pictures[0].height, 4);
        assert_eq!(container.pictures[1].width, 4);
        assert_eq!(container.pictures[1].height, 2);
        // Every pixel is a block of four and the transparent pixel stays
        // transparent.
        let words = &container.pictures[0].words;
        assert_eq!(words[0], 0x8000 | 0x1111);
        assert_eq!(words[1], 0x8000 | 0x1111);
        assert_eq!(words[2], 0x5678);
        assert_eq!(words[3], 0x5678);
        // The mark of the end of the row says how wide the picture is now.
        assert_eq!(words[4], 0x8000 | 4);
        assert_eq!(words[9], 0x8000 | 4);
        // The size of the file is in the header, and the pointers of the
        // header point at the tail, that is further away now.
        assert_eq!(read_u32(&bigger, 48).unwrap() as usize, bigger.len());
        let old = read_u32(&file, (FIRST_POINTER) * 4).unwrap() as usize;
        let new = read_u32(&bigger, (FIRST_POINTER) * 4).unwrap() as usize;
        assert!(new > old);
        assert_eq!(&bigger[bigger.len() - 8..], &[0xAA; 8]);
    }

    #[test]
    fn a_file_that_is_not_a_container_is_left_alone() {
        // The program of GFX is not a container of pictures.
        assert!(bigger_container(b"MZ\x00\x00\x00\x00").is_none());
        assert!(bigger_container(&[]).is_none());
    }
}
