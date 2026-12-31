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
/// The least height of a free place that can hold the button.
const MIN_HEIGHT: i32 = 24;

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

/// The size of a word of the game, in the window.
///
/// The guest draws its words with the font of 1998, a raster of the
/// system; the launcher draws them with a TrueType face, whose letters
/// are wider. The size is the one that gives the word the place the
/// game gave it, so the menu of the game keeps its look.
pub fn overlay_size(painter: &egui::Painter, text: &str, wanted: f32, fallback: f32) -> f32 {
    const REFERENCE: f32 = 100.0;
    if wanted <= 0.0 {
        return fallback.max(8.0);
    }
    let width_at = |size: f32| {
        painter
            .layout_no_wrap(text.to_string(), font_id(size), egui::Color32::WHITE)
            .rect
            .width()
    };
    let reference = width_at(REFERENCE);
    if reference <= 0.0 {
        return fallback.max(8.0);
    }
    let estimate = REFERENCE * wanted / reference;
    // The atlas of the font keeps the letters in a whole pixel: the
    // sizes around the estimate are tried, and the one whose word is
    // the closest to the place of the game is kept.
    let mut best = (estimate, (width_at(estimate) - wanted).abs());
    for size in [estimate.floor(), estimate.ceil()] {
        let error = (width_at(size) - wanted).abs();
        if error < best.1 {
            best = (size, error);
        }
    }
    best.0.clamp(4.0, 400.0)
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
    // The game of 1998 has no round corners: nothing of the panel is
    // rounded, not even the bar of the scroll.
    visuals.widgets.noninteractive.corner_radius = 0.0.into();
    visuals.widgets.inactive.corner_radius = 0.0.into();
    visuals.widgets.hovered.corner_radius = 0.0.into();
    visuals.widgets.active.corner_radius = 0.0.into();
    visuals.widgets.open.corner_radius = 0.0.into();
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

/// Paints a choice of the panel with the look of a button of the menu
/// of the game: the box of the fill, the dark line around it and the
/// light line inside, the word of the game in the middle.
pub fn paint_choice(ui: &egui::Ui, rect: egui::Rect, text: &str, selected: bool) {
    let hovered = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|pos| rect.contains(pos));
    let fill = if selected {
        GOLD
    } else if hovered {
        LIGHT
    } else {
        FILL
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, DARK),
        egui::StrokeKind::Inside,
    );
    let inner = egui::Rect::from_min_size(
        rect.min + egui::vec2(1.0, 1.0),
        rect.size() - egui::vec2(2.0, 2.0),
    );
    painter.rect_stroke(
        inner,
        0.0,
        egui::Stroke::new(1.0, LIGHT),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text.to_string(),
        font_id(13.0),
        TEXT,
    );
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
pub fn free_slot(image: &egui::ColorImage, ignore: Option<egui::Rect>) -> Option<egui::Rect> {
    let width = image.size[0] as i32;
    let height = image.size[1] as i32;
    if width < 200 || height < 150 {
        return None;
    }
    // The button that the launcher drew the last time is not a button of
    // the game: it is hidden here, or the place of the next one would
    // move every frame and the button would walk down the menu.
    let hidden = |x: i32, y: i32| {
        ignore.is_some_and(|rect| {
            rect.min.x <= x as f32
                && (x as f32) < rect.max.x
                && rect.min.y <= y as f32
                && (y as f32) < rect.max.y
        })
    };
    let pixel = |x: i32, y: i32| {
        if hidden(x, y) {
            BACKGROUND
        } else {
            image.pixels[(y as usize) * image.size[0] + x as usize]
        }
    };
    // A button under the pointer is drawn in the light colour: it is a
    // button all the same, and the launcher must not take its place for
    // a free one.
    let button = |colour: egui::Color32| near(colour, FILL) || near(colour, LIGHT);
    // The frame of a button is dark on the top, on the left and on the
    // right, and light inside.
    let frame = |colour: egui::Color32| button(colour) || near(colour, DARK);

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
    // The widest run of columns: that is the column of the buttons. The
    // run with the most pixels is not it: the light line on the right of
    // the buttons holds as many pixels as the column itself.
    let mut best: Option<(i32, i32, i32)> = None;
    let mut x = 0;
    while x < width {
        if counts[x as usize] >= 4 {
            let start = x;
            let mut peak = 0;
            while x < width && counts[x as usize] >= 4 {
                peak = peak.max(counts[x as usize]);
                x += 1;
            }
            let run = x - start;
            if peak >= 20 && best.map_or(true, |(_, _, other)| run > other) {
                best = Some((start, peak, run));
            }
        } else {
            x += 1;
        }
    }
    let (first, _, _) = best?;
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
    // The dark line of the frame of a button breaks the band of the
    // button in two: the light line under it belongs to the same button.
    let mut merged: Vec<(i32, i32)> = Vec::new();
    for band in bands {
        match merged.last_mut() {
            Some(last) if band.0 <= last.1 + 2 => last.1 = band.1,
            _ => merged.push(band),
        }
    }
    let bands = merged;
    if bands.len() < 3 {
        return None;
    }

    // The width of the column of the buttons: the frame of a button of
    // the game, measured on the picture, so that the button of the
    // launcher looks like the others.
    let middle = (first + last) / 2;
    let row = bands[0].0 + 2;
    let mut left = middle;
    while left > 0 && frame(pixel(left - 1, row)) {
        left -= 1;
    }
    let mut right = middle;
    while right + 1 < width && frame(pixel(right + 1, row)) {
        right += 1;
    }

    // The frame of every button of the column: the top and the bottom of
    // each one, measured on a column that holds no word of the game.
    let column = left + 2;
    let mut boxes: Vec<(i32, i32)> = Vec::new();
    for band in &bands {
        let row = band.0 + 1;
        let mut top = row;
        while top > 0 && frame(pixel(column, top - 1)) {
            top -= 1;
        }
        let mut bottom = row;
        while bottom + 1 < height && frame(pixel(column, bottom + 1)) {
            bottom += 1;
        }
        boxes.push((top, bottom + 1));
    }
    let height = boxes[0].1 - boxes[0].0;

    // The first free place between two buttons of the column: the space
    // that holds nothing of the game and that is big enough for a button.
    for pair in boxes.windows(2) {
        let top = pair[0].1;
        let gap = pair[1].0 - top;
        if gap < MIN_HEIGHT {
            continue;
        }
        let tall = height.min(gap);
        let y = top + (gap - tall) / 2;
        let place = egui::Rect::from_min_max(
            egui::pos2(left as f32, y as f32),
            egui::pos2((right + 1) as f32, (y + tall) as f32),
        );
        // Nothing of the game may lie in the place of the button: not the
        // words of a voice of the menu, not the frame of another button.
        let free = (place.min.y as i32..place.max.y as i32).all(|y| {
            (place.min.x as i32..place.max.x as i32)
                .all(|x| near(pixel(x, y), BACKGROUND))
        });
        if free {
            return Some(place);
        }
    }
    // The column has no room: the button of the launcher takes the place
    // of the voice of the game that is in the same slot. In the menu of
    // the game that voice is the ninth one, the options of the game.
    if boxes.len() >= 9 {
        let (top, bottom) = boxes[8];
        return Some(egui::Rect::from_min_max(
            egui::pos2(left as f32, top as f32),
            egui::pos2((right + 1) as f32, bottom as f32),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture with a column of buttons, like the menu of the game:
    /// every button has the frame of the game (the dark line on the top,
    /// on the left and on the right, the light line inside) and there is a
    /// free place between the ninth and the tenth button.
    fn menu() -> egui::ColorImage {
        let mut image = egui::ColorImage::new([800, 600], egui::Color32::from_rgb(160, 148, 80));
        for top in [20, 60, 100, 140, 180, 220, 260, 300, 340, 400, 440, 480, 540] {
            button(&mut image, top);
        }
        image
    }

    /// Draws a button of the game, with the frame it has.
    fn button(image: &mut egui::ColorImage, top: i32) {
        let put = |image: &mut egui::ColorImage, y: i32, x: i32, colour: egui::Color32| {
            image.pixels[(y as usize) * 800 + x as usize] = colour;
        };
        for x in 80..=251 {
            put(image, top, x, DARK);
            put(image, top + 1, x, LIGHT);
            put(image, top + 30, x, DARK);
            put(image, top + 31, x, LIGHT);
        }
        for y in top + 2..top + 30 {
            for x in 82..250 {
                put(image, y, x, FILL);
            }
        }
        for y in top..top + 32 {
            put(image, y, 80, DARK);
            put(image, y, 250, DARK);
        }
        for y in top + 1..top + 31 {
            put(image, y, 81, LIGHT);
            put(image, y, 251, LIGHT);
        }
    }

    #[test]
    fn the_free_place_of_the_menu_is_where_a_button_fits() {
        let slot = free_slot(&menu(), None).expect("a free place in the column");
        // The place has the measures of a button of the game.
        assert_eq!(slot.min.x, 80.0);
        assert_eq!(slot.width(), 172.0);
        // The place is between the ninth and the tenth button, and it
        // does not touch them.
        assert_eq!(slot.min.y, 372.0);
        assert_eq!(slot.max.y, 400.0);
    }

    #[test]
    fn the_place_does_not_move_when_the_button_is_drawn() {
        // The button that the launcher drew is in the picture of the
        // game: the place of the next one must not move.
        let mut image = menu();
        let slot = free_slot(&image, None).expect("a free place in the column");
        for y in slot.min.y as i32..slot.max.y as i32 {
            for x in slot.min.x as i32..slot.max.x as i32 {
                image.pixels[(y as usize) * 800 + x as usize] = FILL;
            }
        }
        let again = free_slot(&image, Some(slot)).expect("a free place in the column");
        assert_eq!(again, slot);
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
        let slot = free_slot(&image, None).expect("a free place in the column");
        // The place is still the one between the ninth and the tenth button.
        assert_eq!(slot.min.y, 372.0);
    }

    #[test]
    fn a_column_without_room_gives_the_place_of_the_options() {
        // The buttons are close to each other: there is no room for one
        // more, so the button of the launcher takes the place of the
        // options of the game, the ninth voice of the column.
        let mut image = egui::ColorImage::new([800, 600], egui::Color32::from_rgb(160, 148, 80));
        for number in 0..13 {
            button(&mut image, 20 + number * 40);
        }
        let slot = free_slot(&image, None).expect("the place of the options");
        assert_eq!(slot.min.y, 340.0);
        assert_eq!(slot.height(), 32.0);
    }

    #[test]
    fn a_picture_without_buttons_gives_no_place() {
        let image = egui::ColorImage::new([800, 600], egui::Color32::from_rgb(20, 60, 120));
        assert!(free_slot(&image, None).is_none());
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
    fn the_words_of_the_game_take_the_place_the_game_gave_them() {
        // The guest draws its words with the font of 1998; the launcher
        // draws them with a face whose letters are wider: the size must
        // give the word the place of the game.
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            let size = overlay_size(&painter, "Campaign", 100.0, 15.0);
            let width = painter
                .layout_no_wrap("Campaign".to_string(), font_id(size), egui::Color32::WHITE)
                .rect
                .width();
            assert!(
                (width - 100.0).abs() < 3.0,
                "the word takes its place: {width} for {size}"
            );
            // A word of an old run has no width: the size of the font of
            // the game is used.
            assert_eq!(overlay_size(&painter, "Campaign", 0.0, 15.0), 15.0);
        });
    }

    #[test]
    fn the_word_of_the_options_follows_the_game() {
        assert_eq!(option_word("German"), "Optionen");
        assert_eq!(option_word("de"), "Optionen");
        assert_eq!(option_word("Italian"), "Opzioni");
        assert_eq!(option_word("English"), "Options");
    }
}
