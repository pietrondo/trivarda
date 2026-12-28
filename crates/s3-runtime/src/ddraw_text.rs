//! The text of the game on the screen.

use super::*;
/// A word of the game, for the launcher to paint at the size of the
/// window.
///
/// The guest paints the words of the game in the surface of the game,
/// which the launcher then enlarges: the font of the game becomes a
/// block of pixels. The launcher paints the words instead, at the size
/// of the window, and there the font of the game is sharp.
#[derive(Clone, Debug)]
pub struct OverlayText {
    /// The place of the word, in the pixels of the game.
    pub x: i32,
    pub y: i32,
    /// The height of the font of the game, in the pixels of the game.
    pub height: i32,
    /// The width of the word, in the pixels of the game: the launcher
    /// takes it, so that its word takes the same place.
    pub width: u32,
    /// The colour of the ink, in the order of Windows.
    pub colour: u32,
    /// The word.
    pub text: String,
}

/// The words of the game, in the format the launcher reads.
pub fn overlay_text(cpu: &Cpu) -> String {
    let mut text = String::new();
    for word in cpu.ddraw.screen_words() {
        let red = word.colour & 0xFF;
        let green = (word.colour >> 8) & 0xFF;
        let blue = (word.colour >> 16) & 0xFF;
        text.push_str(&format!(
            "{} {} {} {} {} {} {} {}\n",
            word.x, word.y, word.height, word.width, red, green, blue, word.text
        ));
    }
    text
}

/// Writes a line of text on the surface of the device context of the game:
/// the TextOutA path, with the font selected in the surface device context.
pub fn draw_text(cpu: &mut Cpu, x: i32, y: i32, text: &str) {
    let number = cpu.ddraw.dc_surface;
    let surface = match number.and_then(|number| cpu.ddraw.surfaces.get(number as usize)) {
        Some(surface) => surface.clone(),
        None => return,
    };
    if crate::win32::trace_wanted("gdi32.dll", "TextOutA") {
        eprintln!(
            "text {x} {y} surface {number:?} primary {} {text:?}",
            surface.primary
        );
    }
    if surface.bpp / 8 == 0 {
        return;
    }
    let font = cpu.ddraw.font_of(cpu.ddraw.text_font);
    let colour = cpu.ddraw.text_color;
    if cpu.ddraw.overlay_on {
        // The launcher paints this word at the size of the window: the
        // guest only writes it down. The game draws the same word again
        // in the next frame: the word of the screen is the last one the
        // game drew, so the old one goes away.
        cpu.ddraw.push_word(surface.address, OverlayText {
            x,
            y,
            height: font.height,
            width: crate::font::extent(text, &font).0,
            colour,
            text: text.to_string(),
        });
        if !crate::bench::active() {
            return;
        }
        // The bench has no launcher to paint the words: the guest draws
        // them, as the game of 1998 did.
    }
    if let Some(mask) = crate::font::render_line(text, &font) {
        paint_mask_surface(
            cpu,
            &surface,
            &mask,
            x + mask.offset_x,
            y,
            colour,
            None,
        );
    }
}

/// Draws text in a rectangle of the DirectDraw surface, honouring wrapping,
/// alignment, clipping and DT_CALCRECT. Returns the height and the rectangle.
pub(crate) fn draw_text_surface(
    cpu: &mut Cpu,
    rect: [i32; 4],
    text: &str,
    flags: u32,
) -> (u32, [i32; 4]) {
    let surface = match cpu
        .ddraw
        .dc_surface
        .and_then(|number| cpu.ddraw.surfaces.get(number as usize))
    {
        Some(surface) => surface.clone(),
        None => return (0, rect),
    };
    if surface.bpp / 8 == 0 {
        return (0, rect);
    }
    let font = cpu.ddraw.font_of(cpu.ddraw.text_font);
    let layout = crate::font::layout_in_rect(text, &font, rect, flags);
    if flags & crate::font::DT_CALCRECT != 0 {
        return (layout.lines_height, layout.rect);
    }
    let no_clip = flags & crate::font::DT_NOCLIP != 0;
    let clip = if no_clip {
        None
    } else {
        Some((rect[0], rect[1], rect[2], rect[3]))
    };
    let colour = cpu.ddraw.text_color;
    for line in &layout.lines {
        if let Some(mask) = crate::font::render_line(&line.text, &font) {
            paint_mask_surface(
                cpu,
                &surface,
                &mask,
                line.x + mask.offset_x,
                line.y,
                colour,
                clip,
            );
        }
    }
    (layout.lines_height, layout.rect)
}

pub(super) fn paint_mask_surface(
    cpu: &mut Cpu,
    surface: &Surface,
    mask: &crate::font::GlyphMask,
    left: i32,
    top: i32,
    colour: u32,
    clip: Option<(i32, i32, i32, i32)>,
) {
    let bytes = surface.bpp / 8;
    if bytes == 0 {
        return;
    }
    let (red, green, blue) = (
        colour & 0xFF,
        (colour >> 8) & 0xFF,
        (colour >> 16) & 0xFF,
    );
    let mix = |background: u32, ink: u32, alpha: u32| -> u32 {
        (background * (255 - alpha) + ink * alpha + 127) / 255
    };
    for row in 0..mask.height {
        for column in 0..mask.width {
            let alpha = mask.alpha[(row * mask.width + column) as usize] as u32;
            if alpha == 0 {
                continue;
            }
            let x = left + column as i32;
            let y = top + row as i32;
            if x < 0
                || y < 0
                || x as u32 >= surface.width
                || y as u32 >= surface.height
            {
                continue;
            }
            if let Some((cl, ct, cr, cb)) = clip {
                if x < cl || x >= cr || y < ct || y >= cb {
                    continue;
                }
            }
            let address =
                surface.address + y as u32 * surface.pitch + x as u32 * bytes;
            match bytes {
                2 => {
                    let old = cpu.mem.read_u16(address) as u32;
                    let red0 = ((old >> 11) & 31) * 255 / 31;
                    let green0 = ((old >> 5) & 63) * 255 / 63;
                    let blue0 = (old & 31) * 255 / 31;
                    let r = mix(red0, red, alpha) * 31 / 255;
                    let g = mix(green0, green, alpha) * 63 / 255;
                    let b = mix(blue0, blue, alpha) * 31 / 255;
                    let pixel = (r << 11) | (g << 5) | b;
                    cpu.mem.write_u16(address, pixel as u16);
                }
                4 => {
                    let old = cpu.mem.read_u32(address);
                    let red0 = (old >> 16) & 0xFF;
                    let green0 = (old >> 8) & 0xFF;
                    let blue0 = old & 0xFF;
                    let r = mix(red0, red, alpha);
                    let g = mix(green0, green, alpha);
                    let b = mix(blue0, blue, alpha);
                    cpu.mem.write_u32(address, (r << 16) | (g << 8) | b);
                }
                _ => {
                    let ink = (red * 30 + green * 59 + blue * 11) / 100;
                    let old = cpu.mem.read_u8(address) as u32;
                    let value = mix(old, ink, alpha) as u8;
                    cpu.mem.write_u8(address, value);
                }
            }
        }
    }
}

/// Draw to the selected 1-bit DIB, not to the unrelated DirectDraw surface.
/// The game uses a black/white palette and reads its mask as MSB-first bytes.
pub(crate) fn draw_mono_text(
    cpu: &mut Cpu,
    dc: u32,
    rect: [i32; 4],
    text: &str,
    flags: u32,
) -> Option<(u32, [i32; 4])> {
    let dc = *cpu.ddraw.memory_dcs.get(&dc)?;
    let bits = dc.bitmap?;
    let bitmap = cpu.ddraw.dibs.get(&bits).copied().flatten()?;
    if text.is_empty() || rect[2] <= rect[0] || rect[3] <= rect[1] {
        return Some((0, rect));
    }
    let font = cpu.ddraw.font_of(dc.font);
    let layout = crate::font::layout_in_rect(text, &font, rect, flags);
    if flags & crate::font::DT_CALCRECT != 0 {
        return Some((layout.lines_height, layout.rect));
    }
    let ink = dc.colour & 0x00ff_ffff != 0;
    let no_clip = flags & crate::font::DT_NOCLIP != 0;
    let [left, top, right, bottom] = rect;
    for line in &layout.lines {
        let Some(mask) = crate::font::render_line(&line.text, &font) else {
            continue;
        };
        for row in 0..mask.height {
            let py = line.y + row as i32;
            if py < 0 || py as u32 >= bitmap.height {
                continue;
            }
            if !no_clip && (py < top || py >= bottom) {
                continue;
            }
            let bitmap_row = if bitmap.top_down {
                py as u32
            } else {
                bitmap.height - 1 - py as u32
            };
            for column in 0..mask.width {
                if mask.alpha[(row * mask.width + column) as usize] < 96 {
                    continue;
                }
                let px = line.x + mask.offset_x + column as i32;
                if px < 0 || px as u32 >= bitmap.width {
                    continue;
                }
                if !no_clip && (px < left || px >= right) {
                    continue;
                }
                let px = px as u32;
                let at = bits + bitmap_row * bitmap.pitch + px / 8;
                let bit = 0x80 >> (px % 8);
                let old = cpu.mem.read_u8(at);
                cpu.mem.write_u8(at, if ink { old | bit } else { old & !bit });
            }
        }
    }
    Some((layout.lines_height, layout.rect))
}

/// The device of the surface: the game draws its text in it.
pub(super) fn get_dc(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    // shortcut: one device context for the whole game, the last surface
    // that asked for one; a table of them when the game draws in two.
    cpu.ddraw.dc_surface = Some(cpu.mem.read_u32(args[0] + 4));
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 0x0001_0001);
    }
    finish(cpu, S_OK, continuation)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_the_game_becomes_pixels_on_the_surface_of_its_device() {
        // The device context of a surface is the one the game draws text
        // in: the letters have to land on the pixels of that surface.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        let object = create_surface_of(&mut cpu, 0x200);
        let surface = cpu.ddraw.surfaces.first().unwrap().clone();
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0x0041_4000u32, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 17), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(0x0041_4000), 0x0001_0001);
        // A letter of white near the top left of the surface draws pixels.
        cpu.ddraw.text_color = 0x00FF_FFFF;
        draw_text(&mut cpu, 2, 2, "A");
        let mut lit = false;
        for y in 2..20u32 {
            for x in 2..20u32 {
                if cpu.mem.read_u16(surface.address + y * surface.pitch + x * 2) != 0 {
                    lit = true;
                }
            }
        }
        assert!(lit, "the letter must land on the surface pixels");
    }

    #[test]
    fn the_words_of_the_game_are_kept_for_the_launcher() {
        // The launcher paints the words at the size of the window: the
        // guest writes them down and keeps them, until the game draws
        // the screen from scratch again.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        let object = create_surface_of(&mut cpu, 0x200);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0x0041_4000u32, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 17), 0x0040_0001);
        cpu.ddraw.overlay_on = true;
        draw_text(&mut cpu, 10, 20, "Ciao");
        draw_text(&mut cpu, 10, 20, "Ciao");
        assert_eq!(
            cpu.ddraw.screen_words().len(),
            1,
            "the same word in two frames is one word"
        );
        // The game moves the word under the mouse by a couple of pixels:
        // it is still the same word.
        draw_text(&mut cpu, 12, 21, "Ciao");
        assert_eq!(
            cpu.ddraw.screen_words().len(),
            1,
            "the word that the mouse moves is one word"
        );
        assert_eq!(cpu.ddraw.screen_words()[0].text, "Ciao");
        // The launcher needs the width of the word: its face is not the
        // face of the game, and the word must keep its place.
        let font = cpu.ddraw.font_of(cpu.ddraw.text_font);
        assert_eq!(
            cpu.ddraw.screen_words()[0].width,
            crate::font::extent("Ciao", &font).0
        );
        dump_picture(&mut cpu);
        assert_eq!(
            cpu.ddraw.screen_words().len(),
            1,
            "the words stay until the game draws the screen again"
        );
        assert!(overlay_text(&cpu).contains("Ciao"));
    }

}

