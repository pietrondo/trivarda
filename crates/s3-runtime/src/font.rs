//! The fonts and the layout of the text the game draws.
//!
//! The game asks GDI for its fonts with a LOGFONT (height, weight, italic,
//! character set and face). On Windows the selected face is rendered by the
//! system GDI at the requested size and weight; the bitmap strike remains as
//! a fallback on other builds. No file of the game is used as a font.

/// A font the game asked for, from LOGFONTA or CreateFontA.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Font {
    /// LOGFONT lfHeight: negative is character height, positive cell height.
    pub height: i32,
    pub width: i32,
    pub weight: u32,
    pub italic: bool,
    pub underline: bool,
    pub strike_out: bool,
    pub charset: u8,
    pub quality: u8,
    pub face: String,
}

impl Default for Font {
    fn default() -> Font {
        Font {
            height: -12,
            width: 0,
            weight: 400,
            italic: false,
            underline: false,
            strike_out: false,
            charset: 0,
            quality: 0,
            face: "Arial".to_string(),
        }
    }
}

impl Font {
    /// Reads the LOGFONTA structure of the game, sixty bytes.
    pub fn from_logfont(bytes: &[u8]) -> Option<Font> {
        if bytes.len() < 60 {
            return None;
        }
        let long = |at: usize| i32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let face_end = 28 + bytes[28..60].iter().position(|b| *b == 0).unwrap_or(32);
        let face = decode_ansi(&bytes[28..face_end]);
        let weight = i32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]).max(0) as u32;
        let mut font = Font {
            height: long(0),
            width: long(4),
            weight,
            italic: bytes[20] != 0,
            underline: bytes[21] != 0,
            strike_out: bytes[22] != 0,
            charset: bytes[23],
            quality: bytes[26],
            face: if face.trim().is_empty() { "Arial".to_string() } else { face },
        };
        if font.height == 0 {
            font.height = -12;
        }
        if font.weight == 0 {
            font.weight = 400;
        }
        Some(font)
    }

    pub fn pixel_height(&self) -> u32 {
        self.height.unsigned_abs().max(8).min(256)
    }
}

/// The measurements of one font, in the units of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metrics {
    pub height: u32,
    pub ascent: u32,
    pub descent: u32,
    pub internal_leading: u32,
    pub external_leading: u32,
    pub ave_char_width: u32,
    pub max_char_width: u32,
    pub weight: u32,
    pub italic: bool,
    pub underline: bool,
    pub strike_out: bool,
    pub charset: u8,
}

/// A rendered line of text and its coverage mask.
pub struct GlyphMask {
    pub width: u32,
    pub height: u32,
    /// The pixel column of the mask that corresponds to the text origin.
    pub offset_x: i32,
    /// One coverage byte for each pixel, row major.
    pub alpha: Vec<u8>,
}

/// One line laid out inside a rectangle.
pub struct PlacedLine {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
}

/// The result of laying out text inside a rectangle.
pub struct Layout {
    pub lines: Vec<PlacedLine>,
    pub lines_height: u32,
    /// The rectangle, with right and bottom updated for DT_CALCRECT.
    pub rect: [i32; 4],
}

pub const DT_LEFT: u32 = 0x0;
pub const DT_CENTER: u32 = 0x1;
pub const DT_RIGHT: u32 = 0x2;
pub const DT_VCENTER: u32 = 0x4;
pub const DT_BOTTOM: u32 = 0x8;
pub const DT_WORDBREAK: u32 = 0x10;
pub const DT_SINGLELINE: u32 = 0x20;
pub const DT_NOCLIP: u32 = 0x100;
pub const DT_CALCRECT: u32 = 0x400;
pub const DT_NOPREFIX: u32 = 0x800;

/// The Windows-1252 bytes of the game decoded to Unicode.
pub fn decode_ansi(bytes: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}',
        '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
        '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
    ];
    bytes
        .iter()
        .take_while(|byte| **byte != 0)
        .map(|byte| match *byte {
            0x80..=0x9F => HIGH[(*byte - 0x80) as usize],
            other => other as char,
        })
        .collect()
}

/// The metrics of a font.
pub fn metrics(font: &Font) -> Metrics {
    #[cfg(windows)]
    if let Some(metrics) = crate::font_gdi::metrics(font) {
        return metrics;
    }
    fallback_metrics(font)
}

fn fallback_metrics(font: &Font) -> Metrics {
    let height = font.pixel_height();
    let ascent = (height * 4 / 5).max(1);
    Metrics {
        height,
        ascent,
        descent: height.saturating_sub(ascent),
        internal_leading: height / 6,
        external_leading: 0,
        ave_char_width: (height * 7 / 12).max(1),
        max_char_width: height,
        weight: font.weight,
        italic: font.italic,
        underline: font.underline,
        strike_out: font.strike_out,
        charset: font.charset,
    }
}

/// Width and height of one line of text in a font.
pub fn extent(text: &str, font: &Font) -> (u32, u32) {
    if text.is_empty() {
        return (0, metrics(font).height);
    }
    #[cfg(windows)]
    if let Some(size) = crate::font_gdi::extent(text, font) {
        return size;
    }
    let width = text
        .chars()
        .map(|ch| crate::font_bitmap::advance(ch, font.height))
        .sum();
    (width, metrics(font).height)
}

pub fn text_width(text: &str, font: &Font) -> u32 {
    extent(text, font).0
}

/// The coverage mask of one line, or None when the line is empty.
pub fn render_line(text: &str, font: &Font) -> Option<GlyphMask> {
    if text.is_empty() {
        return None;
    }
    #[cfg(windows)]
    if let Some(mask) = crate::font_gdi::render_line(text, font) {
        return Some(mask);
    }
    let (width, height, offset_x, alpha) = crate::font_bitmap::render_line(text, font.height);
    Some(GlyphMask {
        width,
        height,
        offset_x,
        alpha,
    })
}

fn visible_text(text: &str, flags: u32) -> String {
    let mut cleaned = if flags & DT_NOPREFIX != 0 {
        text.to_string()
    } else {
        let mut result = String::new();
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '&' {
                match chars.next() {
                    Some('&') => result.push('&'),
                    Some(next) => result.push(next),
                    None => {}
                }
            } else {
                result.push(ch);
            }
        }
        result
    };
    cleaned = cleaned.replace("\r\n", "\n").replace('\r', "\n");
    if flags & DT_SINGLELINE != 0 {
        cleaned = cleaned.replace('\n', " ");
    }
    cleaned
}

fn wrap_words(paragraph: &str, font: &Font, max_width: u32) -> Vec<String> {
    if paragraph.is_empty() {
        return vec![String::new()];
    }
    if max_width == 0 {
        return vec![paragraph.to_string()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in paragraph.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if text_width(&candidate, font) <= max_width {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        if text_width(word, font) <= max_width {
            current = word.to_string();
            continue;
        }
        for ch in word.chars() {
            let trial = format!("{current}{ch}");
            if !current.is_empty() && text_width(&trial, font) > max_width {
                lines.push(std::mem::take(&mut current));
            }
            current.push(ch);
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

/// Lays out text in a rectangle, honouring the DrawText flags.
pub fn layout_in_rect(text: &str, font: &Font, rect: [i32; 4], flags: u32) -> Layout {
    let [left, top, right, bottom] = rect;
    let width = right.saturating_sub(left).max(0) as u32;
    let height = bottom.saturating_sub(top).max(0) as u32;
    let path = visible_text(text, flags);
    if path.is_empty() || width == 0 || height == 0 {
        let rect = if flags & DT_CALCRECT != 0 {
            [left, top, left, top]
        } else {
            rect
        };
        return Layout {
            lines: Vec::new(),
            lines_height: 0,
            rect,
        };
    }
    let word_break = flags & DT_WORDBREAK != 0 && flags & DT_SINGLELINE == 0;
    let mut raw_lines = Vec::new();
    for paragraph in path.split('\n') {
        if word_break {
            raw_lines.extend(wrap_words(paragraph, font, width));
        } else {
            raw_lines.push(paragraph.to_string());
        }
    }
    let font_metrics = metrics(font);
    let line_step = (font_metrics.height + font_metrics.external_leading).max(1);
    let total_height = line_step.saturating_mul(raw_lines.len() as u32);
    let measured: Vec<(String, u32)> = raw_lines
        .into_iter()
        .map(|line| {
            let w = text_width(&line, font);
            (line, w)
        })
        .collect();
    let widest = measured.iter().map(|(_, w)| *w).max().unwrap_or(0);
    let mut adjusted = [left, top, right, bottom];
    if flags & DT_CALCRECT != 0 {
        adjusted[3] = top.saturating_add(total_height as i32);
        if !word_break {
            adjusted[2] = left.saturating_add(widest as i32);
        }
    }
    let rect_width = adjusted[2].saturating_sub(left).max(0) as u32;
    let rect_height = adjusted[3].saturating_sub(top).max(0) as u32;
    let vertical = if flags & DT_BOTTOM != 0 {
        rect_height.saturating_sub(total_height)
    } else if flags & DT_VCENTER != 0 {
        rect_height.saturating_sub(total_height) / 2
    } else {
        0
    };
    let align = flags & 0x3;
    let lines = measured
        .into_iter()
        .enumerate()
        .map(|(index, (line, line_width))| {
            let x = match align {
                DT_CENTER => left + ((rect_width as i64 - line_width as i64) / 2) as i32,
                DT_RIGHT => right - line_width as i32,
                _ => left,
            };
            let y = top + vertical as i32 + (index as u32 * line_step) as i32;
            PlacedLine {
                text: line,
                x,
                y,
                width: line_width,
            }
        })
        .collect();
    Layout {
        lines,
        lines_height: total_height,
        rect: adjusted,
    }
}

/// Translate only the known main-menu captions. All other text remains
/// the player's installed language, including the tutorial and missions.
pub fn menu_label<'a>(text: &'a str, language: &str) -> &'a str {
    if crate::registry::language_code(language) != "it" {
        return text;
    }
    match text {
        "Campaign" => "Campagna",
        "Mission CD Campaign" => "Campagna Mission CD",
        "Amazon Campaign" => "Campagna delle Amazzoni",
        "Campaign: Normal" => "Campagna: normale",
        "Single Player: Scenario" => "Giocatore singolo: scenario",
        "Multi-player Game: LAN" => "Multigiocatore: LAN",
        "Multi-player Game: Internet" => "Multigiocatore: Internet",
        "Load Game" => "Carica partita",
        "Online Help" => "Guida in linea",
        "Tips & Tricks" => "Consigli e trucchi",
        "Credits" => "Riconoscimenti",
        "Exit Game" => "Esci dal gioco",
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn italian_menu_is_opt_in_and_keeps_captions_inside_buttons() {
        let font = Font::default();
        assert_eq!(menu_label("Campaign", "en"), "Campaign");
        assert_eq!(menu_label("Campaign", "it"), "Campagna");
        // The player chooses the language by its name: the name is the
        // same language as the code, or the menu stays in English.
        assert_eq!(menu_label("Campaign", "Italian"), "Campagna");
        assert_eq!(menu_label("Campaign", "auto"), "Campaign");
        assert_eq!(menu_label("Unrelated text", "it"), "Unrelated text");
        for label in ["Single Player: Scenario", "Multi-player Game: Internet", "Amazon Campaign"] {
            assert_ne!(menu_label(label, "it"), label);
            assert!(text_width(menu_label(label, "it"), &font) < 172);
        }
    }

    #[test]
    fn proportional_menu_labels_fit_the_measured_button() {
        let font = Font::default();
        assert!(text_width("Single Player: Scenario", &font) <= 172);
        assert!(text_width("Multi-player Game: Internet", &font) <= 172);
        assert!(text_width("iii", &font) < text_width("WWW", &font));
    }

    #[test]
    fn wrapping_breaks_long_text_inside_the_rectangle() {
        let font = Font::default();
        let rect = [10, 20, 130, 220];
        let text = "Make sure you secure your borders in the north early enough to cut off your opponent.";
        let layout = layout_in_rect(text, &font, rect, DT_WORDBREAK);
        assert!(layout.lines.len() > 1);
        assert!(layout.lines.iter().all(|line| line.width <= 120));
        assert!(layout.lines.iter().all(|line| line.x >= 10));
        let words: Vec<&str> = layout
            .lines
            .iter()
            .flat_map(|line| line.text.split_whitespace())
            .collect();
        assert_eq!(words.join(" "), text);
        assert_eq!(layout.rect, rect);
    }

    #[test]
    fn alignment_and_vertical_placement_use_the_rectangle() {
        let font = Font::default();
        let rect = [20, 30, 220, 90];
        let left = layout_in_rect("A", &font, rect, DT_LEFT | DT_SINGLELINE);
        let center = layout_in_rect("A", &font, rect, DT_CENTER | DT_SINGLELINE);
        let right = layout_in_rect("A", &font, rect, DT_RIGHT | DT_SINGLELINE);
        assert_eq!(left.lines[0].x, 20);
        assert!(center.lines[0].x > 20);
        assert_eq!(right.lines[0].x + right.lines[0].width as i32, 220);
        let middle = layout_in_rect("A", &font, rect, DT_VCENTER | DT_SINGLELINE);
        assert!(middle.lines[0].y > 30);
    }

    #[test]
    fn metrics_follow_height_weight_and_accents() {
        let small = Font { height: -10, ..Font::default() };
        let large = Font { height: -28, ..Font::default() };
        assert!(metrics(&large).height > metrics(&small).height);
        assert!(text_width("Hello", &large) > text_width("Hello", &small));
        let bold = Font { weight: 700, ..large.clone() };
        assert!(text_width("Bold", &bold) >= text_width("Bold", &large));
        assert!(text_width("àèìòù", &large) > 0);
        let rendered = render_line("àèìòù", &large).expect("accented text draws");
        assert_eq!(rendered.alpha.len(), (rendered.width * rendered.height) as usize);
        assert!(rendered.alpha.iter().any(|a| *a != 0));
    }

    #[test]
    fn calibrated_font_renders_different_sizes() {
        let small = Font { height: -11, ..Font::default() };
        let large = Font { height: -24, ..Font::default() };
        let a = render_line("A", &small).unwrap();
        let b = render_line("A", &large).unwrap();
        assert!(b.height > a.height);
        assert!(b.width > a.width);
    }

    #[test]
    fn logfont_round_trip_reads_face_and_flags() {
        let mut bytes = vec![0u8; 60];
        bytes[0..4].copy_from_slice(&(-16_i32).to_le_bytes());
        bytes[16..20].copy_from_slice(&700_i32.to_le_bytes());
        bytes[20] = 1;
        bytes[23] = 0xEE;
        bytes[28..35].copy_from_slice(b"Arial\0\0");
        let font = Font::from_logfont(&bytes).unwrap();
        assert_eq!(font.height, -16);
        assert_eq!(font.weight, 700);
        assert!(font.italic);
        assert_eq!(font.charset, 0xEE);
        assert_eq!(font.face, "Arial");
    }

    #[test]
    fn ansi_accents_decode_to_unicode() {
        assert_eq!(decode_ansi(b"citt\xE0"), "città");
        assert_eq!(decode_ansi(b"\x80\x93\x94"), "€“”");
    }

}
