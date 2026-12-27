//! The column of buttons of the menu of the game.
//!
//! The launcher draws its own button in the free space of that column, so
//! the player finds the options where the game keeps its own menus. The
//! place is found by looking at the colours of the picture: the buttons of
//! the menu are the only ones that stand in a column on the beige of the
//! menu, and between two of them there is room for one more.

use eframe::egui;

/// The colour of the buttons of the menu.
pub const FILL: egui::Color32 = egui::Color32::from_rgb(144, 128, 56);
/// The dark line that goes around the buttons.
pub const DARK: egui::Color32 = egui::Color32::from_rgb(88, 72, 8);
/// The light line that goes inside the buttons.
pub const LIGHT: egui::Color32 = egui::Color32::from_rgb(192, 180, 144);
/// The colour of the words of the buttons.
pub const TEXT: egui::Color32 = egui::Color32::from_rgb(0, 8, 56);
/// The beige of the background of the menu.
pub const BACKGROUND: egui::Color32 = egui::Color32::from_rgb(160, 148, 80);
/// The gold of the words the game writes on the menu.
pub const GOLD: egui::Color32 = egui::Color32::from_rgb(248, 216, 0);
/// How much a pixel may differ from the colour of the buttons.
const TOLERANCE: i32 = 8;

/// True when the pixel is the colour asked, near enough.
fn near(pixel: egui::Color32, colour: egui::Color32) -> bool {
    let difference = |a: u8, b: u8| (a as i32 - b as i32).abs();
    difference(pixel.r(), colour.r()) <= TOLERANCE
        && difference(pixel.g(), colour.g()) <= TOLERANCE
        && difference(pixel.b(), colour.b()) <= TOLERANCE
}

/// The name of the family the launcher gives to the font of the game.
///
/// The game asks GDI for MS Sans Serif, fifteen pixels high: the launcher
/// draws its button with the same face when the system has it.
pub const FONT_FAMILY: &str = "game";

/// True when the font of the game is in the window of the launcher.
static GAME_FONT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Says that the font of the game is in the window of the launcher.
pub fn set_font_installed(installed: bool) {
    GAME_FONT.store(installed, std::sync::atomic::Ordering::Relaxed);
}

/// The font the game uses for the words of its buttons.
pub fn font_id(size: f32) -> egui::FontId {
    let size = size.max(8.0);
    if GAME_FONT.load(std::sync::atomic::Ordering::Relaxed) {
        egui::FontId::new(size, egui::FontFamily::Name(std::sync::Arc::from(FONT_FAMILY)))
    } else {
        egui::FontId::proportional(size)
    }
}

/// The colours of the launcher when the game is on the screen.
///
/// The window of the launcher wears the colours of the menu of the game:
/// the beige of the background, the gold of the buttons and the blue of the
/// words.
pub fn visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = BACKGROUND;
    visuals.window_stroke = egui::Stroke::new(1.0, DARK);
    visuals.window_corner_radius = 0.0.into();
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = DARK;
    let text = egui::Stroke::new(1.0, TEXT);
    let edge = egui::Stroke::new(1.0, DARK);
    visuals.widgets.noninteractive.fg_stroke = text;
    visuals.widgets.noninteractive.bg_stroke = edge;
    visuals.widgets.inactive.bg_fill = FILL;
    visuals.widgets.inactive.weak_bg_fill = FILL;
    visuals.widgets.inactive.bg_stroke = edge;
    visuals.widgets.inactive.fg_stroke = text;
    visuals.widgets.hovered.bg_fill = LIGHT;
    visuals.widgets.hovered.weak_bg_fill = LIGHT;
    visuals.widgets.hovered.bg_stroke = edge;
    visuals.widgets.hovered.fg_stroke = text;
    visuals.widgets.active.bg_fill = GOLD;
    visuals.widgets.active.weak_bg_fill = GOLD;
    visuals.widgets.active.bg_stroke = edge;
    visuals.widgets.active.fg_stroke = text;
    visuals.widgets.open.bg_fill = GOLD;
    visuals.widgets.open.weak_bg_fill = GOLD;
    visuals.widgets.open.bg_stroke = edge;
    visuals.widgets.open.fg_stroke = text;
    visuals.selection.bg_fill = GOLD;
    visuals.selection.stroke = egui::Stroke::new(1.0, DARK);
    visuals
}

/// The words of the launcher when the game is on the screen: the face of
/// the game, so the panel of the options speaks like the menu.
pub fn style(style: &mut egui::Style) {
    for (name, size) in [
        (egui::TextStyle::Body, 13.0),
        (egui::TextStyle::Button, 13.0),
        (egui::TextStyle::Heading, 15.0),
        (egui::TextStyle::Small, 11.0),
        (egui::TextStyle::Monospace, 13.0),
    ] {
        style.text_styles.insert(name, font_id(size));
    }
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
    // A button under the pointer is drawn in the light colour: it is a
    // button all the same, and the launcher must not take its place for
    // a free one.
    let button = |colour: egui::Color32| near(colour, FILL) || near(colour, LIGHT);

    // The columns of pixels that hold the buttons of the menu. Every
    // second row is enough: the buttons of the menu are twenty tall.
    let mut counts = vec![0i32; width as usize];
    for x in 0..width {
        let mut number = 0;
        for y in (0..height).step_by(2) {
            if button(pixel(x, y)) {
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
            if button(pixel(x, y)) {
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
///
/// A button under the pointer wears the light colour of the menu, the
/// way the buttons of the game do.
pub fn draw(painter: &egui::Painter, rect: egui::Rect, label: &str, font_size: f32, hovered: bool) {
    let (min, max) = (rect.min, rect.max);
    painter.rect_filled(rect, 0.0, if hovered { LIGHT } else { FILL });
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
        font_id(font_size),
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
    fn a_button_under_the_pointer_is_not_a_free_place() {
        // The game draws the button under the pointer in the light colour:
        // the launcher must not take the place of that button for its own.
        let mut image = menu();
        for y in 102..130 {
            for x in 82..250 {
                image.pixels[(y as usize) * 800 + x as usize] = LIGHT;
            }
        }
        let slot = free_slot(&image).expect("a free place in the column");
        // The place is still the one between the ninth and the tenth button.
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
