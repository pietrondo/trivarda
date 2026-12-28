//! The texts of the game in the language the player chose.
//!
//! The files of GFX keep the texts of every language in one table: the
//! texts of a language follow each other, in the order German, English,
//! Italian, French, Polish, Spanish, Korean. The game of the copy of
//! GOG is the English one and it always takes the block of the language
//! of its own build, so the runtime gives it the texts of the language
//! the player chose: it points the rows of every block to them.

/// The words of the header of a file of GFX: the table of the texts
/// starts after them.
const TABLE: usize = 0x60;
/// The word of the header that tells how many texts the file has.
const COUNT: usize = 0x58;
/// The languages every file knows: each of them has a block of texts.
const BLOCKS: usize = 8;

/// Gives the texts of the language to every language of the file.
///
/// The game takes the block of the language of its own build, whatever
/// it is: the rows of every block have to give the texts of the language
/// the player chose.
pub fn translate(data: &mut [u8], block: usize) {
    let Some(rows) = rows_of(data) else {
        return;
    };
    if block >= BLOCKS {
        return;
    }
    let size = rows / BLOCKS;
    let source = TABLE + 4 * block * size;
    let texts: Vec<u32> = (0..size)
        .map(|index| word(data, source + 4 * index))
        .collect();
    for index in 0..rows {
        if index / size == block {
            continue;
        }
        let at = TABLE + 4 * index;
        data[at..at + 4].copy_from_slice(&texts[index % size].to_le_bytes());
    }
}

/// How many texts the file has, if it is a file of texts.
fn rows_of(data: &[u8]) -> Option<usize> {
    if data.len() < TABLE + 4 {
        return None;
    }
    let count = word(data, COUNT) as usize;
    if count <= 12 || (count - 12) % 4 != 0 {
        return None;
    }
    let rows = (count - 12) / 4;
    if rows % BLOCKS != 0 {
        return None;
    }
    // The first text starts right after the table: the file holds texts.
    if word(data, TABLE) as usize != TABLE + 4 * rows {
        return None;
    }
    Some(rows)
}

/// The word of the file at the given place.
fn word(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().expect("four bytes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of GFX with the given number of texts.
    fn file_of(rows: usize) -> Vec<u8> {
        let mut data = vec![0u8; TABLE + 4 * rows + 16];
        let count = (12 + 4 * rows) as u32;
        data[COUNT..COUNT + 4].copy_from_slice(&count.to_le_bytes());
        for index in 0..rows {
            let at = TABLE + 4 * index;
            let text = (1000 + index) as u32;
            data[at..at + 4].copy_from_slice(&text.to_le_bytes());
        }
        // The first row points to the first text, right after the table.
        let first = (TABLE + 4 * rows) as u32;
        data[TABLE..TABLE + 4].copy_from_slice(&first.to_le_bytes());
        data
    }

    #[test]
    fn every_language_gives_the_texts_of_the_one_of_the_player() {
        let mut data = file_of(BLOCKS * 4);
        translate(&mut data, 2);
        for index in 0..BLOCKS * 4 {
            // The texts of the block of the player are the ones of the
            // second block of the file.
            assert_eq!(word(&data, TABLE + 4 * index), (1008 + index % 4) as u32);
        }
    }

    #[test]
    fn a_file_of_pictures_stays_as_it_is() {
        let mut data = vec![0u8; 128];
        let before = data.clone();
        translate(&mut data, 2);
        assert_eq!(data, before);
    }
}
