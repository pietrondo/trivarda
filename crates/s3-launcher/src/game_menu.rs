//! The column of buttons of the menu of the game.
//!
//! The launcher draws its own button in the free space of that column, so
//! the player finds the options where the game keeps its own menus. The
//! place is found by looking at the colours of the picture: the buttons of
//! the menu are the only ones that stand in a column on the beige of the
//! menu, and between two of them there is room for one more.

use eframe::egui;

/// The colour of the buttons of the menu.
const FILL: egui::Color32 = egui::Color32::from_rgb(144, 128, 56);
/// The dark line that goes around the buttons.
const DARK: egui::Color32 = egui::Color32::from_rgb(88, 72, 8);
/// The light line that goes inside the buttons.
const LIGHT: egui::Color32 = egui::Color32::from_rgb(192, 180, 144);
/// The colour of the words of the buttons.
const TEXT: egui::Color32 = egui::Color32::from_rgb(0, 8, 56);
/// How much a pixel may differ from the colour of the buttons.
const TOLERANCE: i32 = 8;

/// True when the pixel is the colour asked, near enough.
fn near(pixel: egui::Color32, colour: egui::Color32) -> bool {
    let difference = |a: u8, b: u8| (a as i32 - b as i32).abs();
    difference(pixel.r(), colour.r()) <= TOLERANCE
        && difference(pixel.g(), colour.g()) <= TOLERANCE
        && difference(pixel.b(), colour.b()) <= TOLERANCE
}

/// The word for the options in the language of the game.
pub fn option_word(language: &str) -> &'static str {
    match language.trim().to_ascii_lowercase().as_str() {
        "de" | "german" | "tedesco" => "Optionen",
        "it" | "italian" | "italiano" => "Opzioni",
        "es" | "spanish" | "spagnolo" => "Opciones",
        "pl" | "polish" | "polacco" => "Opcje",
        _ => "Options",
    }
}

/// The free place of the column of the menu, in the pixels of the game.
///
/// The place is empty, between two buttons of the column, and it is as big
/// as a button of the game: there the launcher can draw its own.
pub fn free_slot(image: &egui::ColorImage) -> Option<egui::Rect> {
    let width = image.size[0] as i32;
    let height = image.size[1] as i32;
    if width < 200 || height < 150 {
        return None;
    }
    let pixel = |x: i32, y: i32| image.pixels[(y as usize) * image.size[0] + x as usize];

    // The columns of pixels that hold the buttons of the menu. Every
    // second row is enough: the buttons of the menu are twenty tall.
    let mut counts = vec![0i32; width as usize];
    for x in 0..width {
        let mut number = 0;
        for y in (0..height).step_by(2) {
            if near(pixel(x, y), FILL) {
                number += 1;
            }
        }
        counts[x as usize] = number;
    }
    // The widest run of columns: that is the column of the buttons.
    let mut best: Option<(i32, i32)> = None;
    let mut x = 0;
    while x < width {
        if counts[x as usize] >= 4 {
            let start = x;
            let mut peak = 0;
            while x < width && counts[x as usize] >= 4 {
                peak = peak.max(counts[x as usize]);
                x += 1;
            }
            if peak >= 20 && best.map_or(true, |(_, other)| peak > other) {
                best = Some((start, peak));
            }
        } else {
            x += 1;
        }
    }
    let (first, _) = best?;
    let mut last = first;
    while last + 1 < width && counts[(last + 1) as usize] >= 4 {
        last += 1;
    }

    // The rows of the buttons, inside the column.
    let span = last - first + 1;
    let mut bands: Vec<(i32, i32)> = Vec::new();
    let mut start: Option<i32> = None;
    for y in 0..height {
        let mut number = 0;
        for x in first..=last {
            if near(pixel(x, y), FILL) {
                number += 1;
            }
        }
        let inside = number * 10 >= span * 6;
        match (inside, start) {
            (true, None) => start = Some(y),
            (false, Some(begin)) => {
                bands.push((begin, y - 1));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(begin) = start {
        bands.push((begin, height - 1));
    }
    if bands.len() < 3 {
        return None;
    }

    // The first gap between two buttons that is big enough for a button.
    let size = bands[0].1 - bands[0].0 + 1;
    for pair in bands.windows(2) {
        let top = pair[0].1 + 1;
        let bottom = pair[1].0 - 1;
        let gap = bottom - top + 1;
        if gap < size {
            continue;
        }
        // The button of the game is a little taller than the colour inside.
        let tall = (size + 4).min(gap);
        let y = top + (gap - tall) / 2;
        return Some(egui::Rect::from_min_max(
            egui::pos2((first - 2) as f32, y as f32),
            egui::pos2((last + 3) as f32, (y + tall) as f32),
        ));
    }
    None
}

/// Where the free place of the menu is on the screen.
///
/// The picture of the game can be stretched, so the width and the height
/// have their own scale.
pub fn place(slot: egui::Rect, picture: egui::Rect, size: (usize, usize)) -> egui::Rect {
    let across = picture.width() / size.0 as f32;
    let down = picture.height() / size.1 as f32;
    egui::Rect::from_min_max(
        picture.min + egui::vec2(slot.min.x * across, slot.min.y * down),
        picture.min + egui::vec2(slot.max.x * across, slot.max.y * down),
    )
}

/// Draws a button in the style of the game.
pub fn draw(painter: &egui::Painter, rect: egui::Rect, label: &str, font_size: f32) {
    let (min, max) = (rect.min, rect.max);
    painter.rect_filled(rect, 0.0, FILL);
    // The dark line on the top and on the left.
    painter.rect_filled(
        egui::Rect::from_min_max(min, egui::pos2(max.x, min.y + 1.0)),
        0.0,
        DARK,
    );
    painter.rect_filled(
        egui::Rect::from_min_max(min, egui::pos2(min.x + 1.0, max.y)),
        0.0,
        DARK,
    );
    // The light line inside, on the top and on the left.
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(min.x + 1.0, min.y + 1.0), egui::pos2(max.x, min.y + 2.0)),
        0.0,
        LIGHT,
    );
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(min.x + 1.0, min.y + 1.0), egui::pos2(min.x + 2.0, max.y)),
        0.0,
        LIGHT,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(font_size.max(8.0)),
        TEXT,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture with a column of buttons, like the menu of the game:
    /// the buttons are thirty tall and forty apart, with a free place
    /// after the ninth and after the twelfth.
    fn menu() -> egui::ColorImage {
        let mut image = egui::ColorImage::new([800, 600], egui::Color32::from_rgb(160, 148, 80));
        for top in [22, 62, 102, 142, 182, 222, 262, 302, 342, 402, 442, 482, 542] {
            for y in top..top + 28 {
                for x in 82..250 {
                    image.pixels[(y as usize) * 800 + x as usize] = FILL;
                }
            }
        }
        image
    }

    #[test]
    fn the_free_place_of_the_menu_is_where_a_button_fits() {
        let slot = free_slot(&menu()).expect("a free place in the column");
        assert_eq!(slot.min.x, 80.0);
        assert_eq!(slot.width(), 172.0);
        assert_eq!(slot.height(), 32.0);
        // The place is between the ninth and the tenth button.
        assert_eq!(slot.min.y, 370.0);
    }

    #[test]
    fn a_column_without_room_gives_no_place() {
        // The buttons are close to each other: there is no room for one more.
        let mut image = egui::ColorImage::new([800, 600], egui::Color32::from_rgb(160, 148, 80));
        for button in 0..13 {
            let top = 22 + (button as i32) * 40;
            for y in top..top + 28 {
                for x in 82..250 {
                    image.pixels[(y as usize) * 800 + x as usize] = FILL;
                }
            }
        }
        assert!(free_slot(&image).is_none());
    }

    #[test]
    fn a_picture_without_buttons_gives_no_place() {
        let image = egui::ColorImage::new([800, 600], egui::Color32::from_rgb(20, 60, 120));
        assert!(free_slot(&image).is_none());
    }


    #[test]
    fn the_free_place_lands_on_the_picture_of_the_game() {
        let slot = egui::Rect::from_min_max(egui::pos2(80.0, 370.0), egui::pos2(252.0, 402.0));
        let picture = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(800.0, 600.0));
        let on = place(slot, picture, (800, 600));
        assert_eq!(on.min, egui::pos2(90.0, 390.0));
        assert_eq!(on.size(), egui::vec2(172.0, 32.0));
    }

    #[test]
    fn the_word_of_the_options_follows_the_game() {
        assert_eq!(option_word("German"), "Optionen");
        assert_eq!(option_word("de"), "Optionen");
        assert_eq!(option_word("Italian"), "Opzioni");
        assert_eq!(option_word("English"), "Options");
    }
}
