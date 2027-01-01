//! The characters the keys of the keyboard stand for.

/// The character of a virtual key of Windows for WM_CHAR, if it has one.
pub(super) fn key_char(code: u32, shift: bool) -> Option<u32> {
    let ch = match code {
        0x08 => 0x08,
        0x09 => 0x09,
        0x0D => 0x0D,
        0x1B => 0x1B,
        0x20 => 0x20,
        0x30..=0x39 => {
            let digits = if shift { b")!@#$%^&*(" } else { b"0123456789" };
            digits[(code - 0x30) as usize] as u32
        }
        0x41..=0x5A => {
            let letter = b'A' + (code - 0x41) as u8;
            (if shift { letter } else { letter.to_ascii_lowercase() }) as u32
        }
        0xBD => (if shift { b'_' } else { b'-' }) as u32,
        0xBB => (if shift { b'+' } else { b'=' }) as u32,
        0xBC => (if shift { b'<' } else { b',' }) as u32,
        0xBE => (if shift { b'>' } else { b'.' }) as u32,
        0xBF => (if shift { b'?' } else { b'/' }) as u32,
        0xBA => (if shift { b':' } else { b';' }) as u32,
        0xDE => (if shift { b'"' } else { b'\'' }) as u32,
        0xDB => (if shift { b'{' } else { b'[' }) as u32,
        0xDD => (if shift { b'}' } else { b']' }) as u32,
        0xDC => (if shift { b'|' } else { b'\\' }) as u32,
        0xC0 => (if shift { b'~' } else { b'`' }) as u32,
        _ => return None,
    };
    Some(ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_give_their_characters_with_and_without_shift() {
        assert_eq!(key_char(0x41, false), Some(b'a' as u32));
        assert_eq!(key_char(0x41, true), Some(b'A' as u32));
        assert_eq!(key_char(0x31, false), Some(b'1' as u32));
        assert_eq!(key_char(0x31, true), Some(b'!' as u32));
        assert_eq!(key_char(0xBD, false), Some(b'-' as u32));
        assert_eq!(key_char(0x08, false), Some(0x08));
        assert_eq!(key_char(0x70, false), None);
    }
}
