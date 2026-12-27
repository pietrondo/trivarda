//! The locale of the guest and the strings of it.

use super::*;


/// The text the game asks for, with the letters of the arguments.
pub(super) fn format_text(cpu: &mut Cpu, format: &str, mut arguments: u32) -> String {
    let mut out = String::new();
    let mut chars = format.chars().peekable();
    while let Some(letter) = chars.next() {
        if letter != '%' {
            out.push(letter);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some('s') => {
                let pointer = cpu.mem.read_u32(arguments);
                arguments += 4;
                out.push_str(&cpu.mem.read_cstr(pointer, 256));
            }
            Some('d') => {
                let value = cpu.mem.read_u32(arguments) as i32;
                arguments += 4;
                out.push_str(&value.to_string());
            }
            Some('x') => {
                let value = cpu.mem.read_u32(arguments);
                arguments += 4;
                out.push_str(&format!("{value:x}"));
            }
            _ => out.push('%'),
        }
    }
    out
}


/// Maps the letters of a string, in the way the flags ask for.
///
/// Only the case of the letters is mapped: the rest of the flags of
/// Windows are about the language, and the game speaks English.
pub(super) fn map_string(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let flags = args[1];
    let mut letters: Vec<char> = Vec::new();
    for index in 0..args[3] as u32 {
        let unit = cpu.mem.read_u16(args[2] + 2 * index);
        if unit == 0 {
            break;
        }
        letters.push(char::from_u32(unit as u32).unwrap_or('?'));
    }
    let mapped: Vec<char> = if flags & 0x100 != 0 {
        letters.iter().flat_map(|c| c.to_lowercase()).collect()
    } else if flags & 0x200 != 0 {
        letters.iter().flat_map(|c| c.to_uppercase()).collect()
    } else {
        letters.clone()
    };
    let mut units: Vec<u16> = Vec::new();
    for letter in &mapped {
        let code = *letter as u32;
        if code < 0x1_0000 {
            units.push(code as u16);
        } else {
            // The letter is outside the basic plane: it takes two.
            let value = code - 0x1_0000;
            units.push(0xD800 + (value >> 10) as u16);
            units.push(0xDC00 + (value & 0x3FF) as u16);
        }
    }
    if args[4] == 0 {
        return units.len() as u32;
    }
    for (index, unit) in units.iter().enumerate() {
        if index < args[5] as usize {
            cpu.mem.write_u16(args[4] + 2 * index as u32, *unit);
        }
    }
    units.len() as u32
}


/// The names of the days of the week, in English.
pub(super) const DAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// The names of the days of the week, short.
pub(super) const DAY_NAMES_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// The names of the months of the year, in English.
pub(super) const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The names of the months of the year, short.
pub(super) const MONTH_NAMES_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The information of the locale, written in the buffer of the caller.
///
/// The game asks for the code page and reads the number in the buffer,
/// so the answer has to be the text of the number and not the number.
pub(super) fn locale_info(cpu: &mut Cpu, args: &[u32], wide: bool) -> u32 {
    // lcid, lpctype, lpLCData, cchData
    let text = match args[1] {
        0x0001 => "001",
        0x1003 | 0x1004 => "1252",
        0x1001 => "United States",
        0x1002 => "English",
        // The way the numbers are written.
        0x0c => ", ",
        0x0d => "1",
        0x0e => ".",
        0x0f => ",",
        0x10 => "3",
        0x11 => "2",
        0x12 => "0",
        0x13 => "0",
        // The money.
        0x14 => "$",
        0x15 => "$",
        0x16 => ".",
        0x17 => ",",
        0x18 => "3",
        0x19 => "2",
        0x1a => "2",
        0x1b => "0",
        0x1c => "1",
        // The dates and the times.
        0x1d => "/",
        0x1e => ":",
        0x1f => "M/d/yy",
        0x20 => "dddd, MMMM d, yyyy",
        0x21 => "1",
        0x22 => "1",
        0x23 => "1",
        0x24 => "2",
        0x25 => "0",
        0x26 => "0",
        0x27 => "0",
        0x28 => "AM",
        0x29 => "PM",
        _ => "",
    };
    let text = match args[1] {
        // The names of the days, one for each day of the week.
        0x2a..=0x30 => DAY_NAMES[(args[1] - 0x2a) as usize],
        0x31..=0x37 => DAY_NAMES_SHORT[(args[1] - 0x31) as usize],
        // The names of the months, one for each month of the year.
        0x38..=0x43 => MONTH_NAMES[(args[1] - 0x38) as usize],
        0x44..=0x4f => MONTH_NAMES_SHORT[(args[1] - 0x44) as usize],
        // The signs of the numbers.
        0x50 => "",
        0x51 => "-",
        0x52 => "1",
        0x53 => "0",
        0x54 => "1",
        0x55 => "0",
        0x56 => "1",
        0x57 => "0",
        0x59 => "en",
        0x5a => "United States",
        0x5b => "244",
        0x5c => "English (United States)",
        0x5d => "H'HH':mm:ss",
        0x5e => "0409:00000409",
        0x69 => "nan",
        0x6a => "inf",
        0x6b => "-inf",
        0x6c => "Latn",
        0x6e => "en-US",
        0x70 => "0",
        0x71 => "0",
        0x72 => "English (United States)",
        0x73 => "English (United States)",
        0x74 => "1",
        0x75 => "1",
        0x76 => "%",
        0x77 => "\u{2030}",
        0x78 => "MMMM d",
        0x79 => "h:mm tt",
        0x7a => "en-US",
        0x7b => "en-US",
        0x7c => "dddd, MMMM d, yyyy",
        0x7e => "AM",
        0x7f => "PM",
        _ => text,
    };
    if args[2] == 0 {
        return text.len() as u32;
    }
    if wide {
        let mut units: Vec<u16> = text.encode_utf16().collect();
        units.push(0);
        let count = units.len() as u32 - 1;
        for (index, unit) in units.iter().enumerate() {
            if index as u32 >= args[3] {
                break;
            }
            cpu.mem.write_u16(args[2] + 2 * index as u32, *unit);
        }
        count
    } else {
        write_string(cpu, args[2], args[3], text)
    }
}

/// The type of the narrow characters, for the table of the game.
pub(super) fn string_type_a(cpu: &mut Cpu, args: &[u32]) -> u32 {
    // lcid, dwInfoType, lpSrcStr, cchSrc, lpCharType
    let count = args[3];
    let source = args[2];
    let table = args[4];
    if !inside(cpu, source, count) || !inside(cpu, table, count) {
        return 0;
    }
    for index in 0..count {
        let byte = cpu.mem.read_u8(source + index);
        cpu.mem.write_u8(table + index, char_type(byte as u32) as u8);
    }
    count
}

/// The type of the wide characters, for the table of the game.
pub(super) fn string_type_w(cpu: &mut Cpu, args: &[u32]) -> u32 {
    // dwInfoType, lpSrcStr, cchSrc, lpCharType
    let count = args[2];
    let source = args[1];
    let table = args[3];
    if !inside(cpu, source, count * 2) || !inside(cpu, table, count * 2) {
        return 0;
    }
    for index in 0..count {
        let unit = cpu.mem.read_u16(source + 2 * index);
        cpu.mem.write_u16(table + 2 * index, char_type(unit as u32));
    }
    count
}

/// The type of a character, in the way Windows tells it.
pub(super) fn char_type(code: u32) -> u16 {
    let mut kind = 0u16;
    if (0x41..=0x5A).contains(&code) {
        kind |= 0x0001 | 0x0100; // upper, letter
    }
    if (0x61..=0x7A).contains(&code) {
        kind |= 0x0002 | 0x0100; // lower, letter
    }
    if (0x30..=0x39).contains(&code) {
        kind |= 0x0004 | 0x0080; // digit, hexadecimal
    }
    if (0x41..=0x46).contains(&code) || (0x61..=0x66).contains(&code) {
        kind |= 0x0080; // hexadecimal
    }
    if code == 0x20 {
        kind |= 0x0008 | 0x0040; // space, blank
    }
    if code < 0x20 || code == 0x7F {
        kind |= 0x0020; // control
    } else if kind == 0 && (0x21..=0x7E).contains(&code) {
        kind |= 0x0010; // punctuation
    }
    kind
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_locale_tells_the_code_page_in_the_buffer() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let length = locale_info(&mut cpu, &[0x0409, 0x1004, 0x0050_1000, 8], false);
        assert_eq!(length, 4);
        assert_eq!(cpu.mem.read_cstr(0x0050_1000, 8), "1252");
    }


    #[test]
    fn the_locale_answers_the_names_of_the_days() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // The second day of the week.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x2b, 0, 0], false), 6);
        // The first month of the year.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x38, 0, 0], false), 7);
        // The sign of the negative numbers.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x51, 0, 0], false), 1);
    }


    #[test]
    fn the_locale_answers_the_separators_of_the_numbers() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // The point of the decimals.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x0e, 0, 0], false), 1);
        // The group of the thousands.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x10, 0, 0], false), 1);
        // The sign of the money.
        assert_eq!(locale_info(&mut cpu, &[0x0409, 0x14, 0, 0], false), 1);
    }


    #[test]
    fn the_type_of_the_letters_goes_into_the_table_of_the_game() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.mem.write_u16(0x0050_1000, 'A' as u16);
        cpu.mem.write_u16(0x0050_1002, '7' as u16);
        let count = string_type_w(&mut cpu, &[1, 0x0050_1000, 2, 0x0050_2000]);
        assert_eq!(count, 2);
        assert_eq!(cpu.mem.read_u16(0x0050_2000) & 0x0003, 0x0001);
        assert_eq!(cpu.mem.read_u16(0x0050_2002) & 0x0004, 0x0004);
    }


}
