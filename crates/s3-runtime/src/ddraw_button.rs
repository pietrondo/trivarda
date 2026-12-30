//! The button of the launcher on the picture of the game.
//!
//! The guest draws the button with the colours and the font of the game:
//! the launcher only says where it is and what it says. The picture of the
//! game must stay as the game drew it, so the guest takes a copy of the
//! pixels under the button and puts them back when the picture is written.

use super::*;

/// The button of the launcher, that the guest draws with the font of
/// the game: the launcher only says where it is and what it says.
#[derive(Clone, Debug)]
pub struct LauncherButton {
    /// The rectangle of the button, in the pixels of the game.
    pub rect: [i32; 4],
    /// True when the pointer is on the button.
    pub hovered: bool,
    /// The word on the button.
    pub text: String,
}

/// The colours of the buttons of the menu of the game.
pub(crate) const BUTTON_FILL: (u8, u8, u8) = (144, 128, 56);
pub(crate) const BUTTON_DARK: (u8, u8, u8) = (88, 72, 8);
pub(crate) const BUTTON_LIGHT: (u8, u8, u8) = (192, 180, 144);
const BUTTON_TEXT: (u8, u8, u8) = (0, 8, 56);

/// The colour of a pixel, in the format of the surface.
pub(crate) fn pixel_value(bpp: u32, (red, green, blue): (u8, u8, u8)) -> u32 {
    if bpp == 16 {
        let red = (red as u32 * 31 + 127) / 255;
        let green = (green as u32 * 63 + 127) / 255;
        let blue = (blue as u32 * 31 + 127) / 255;
        (red << 11) | (green << 5) | blue
    } else {
        ((red as u32) << 16) | ((green as u32) << 8) | blue as u32
    }
}

/// Fills a rectangle of a surface with a colour.
pub(crate) fn fill_rect(
    cpu: &mut Cpu,
    surface: &Surface,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    colour: (u8, u8, u8),
) {
    let bytes = surface.bpp / 8;
    if bytes == 0 || right <= left || bottom <= top {
        return;
    }
    let left = left.max(0) as u32;
    let top = top.max(0) as u32;
    let right = (right.max(0) as u32).min(surface.width);
    let bottom = (bottom.max(0) as u32).min(surface.height);
    if right <= left || bottom <= top {
        return;
    }
    let value = pixel_value(surface.bpp, colour);
    for row in top..bottom {
        let address = surface.address + row * surface.pitch + left * bytes;
        for column in 0..(right - left) {
            match bytes {
                2 => cpu.mem.write_u16(address + column * 2, value as u16),
                _ => cpu.mem.write_u32(address + column * 4, value),
            }
        }
    }
}

/// Draws the button of the launcher on the picture of the game.
///
/// The guest draws it, so the word of the button wears the same font and
/// the same colours as the words of the menu of the game.
pub(crate) fn draw_launcher_button(cpu: &mut Cpu) {
    // The copy of the pixels under the button is taken again: the picture
    // of the game must go back to what the game drew, and not to what an
    // older screen had there.
    cpu.ddraw.launcher_pixels = None;
    let Some(button) = cpu.ddraw.launcher_button.clone() else {
        return;
    };
    let Some(surface) = cpu.ddraw.primary().cloned() else {
        return;
    };
    if surface.bpp / 8 == 0 {
        return;
    }
    let [left, top, right, bottom] = button.rect;
    if right <= left || bottom <= top {
        return;
    }
    // The picture of the game must stay as the game drew it: the guest
    // keeps a copy of the pixels under the button and puts them back when
    // the picture is written.
    save_pixels(cpu, &surface, button.rect);
    // The frame of the buttons of the game: the dark line on the top,
    // on the bottom, on the left and on the right, the light line
    // inside and on the bottom. The rectangle of the button is the one
    // of a button of the game: the launcher measures it on the picture.
    let fill = if button.hovered {
        BUTTON_LIGHT
    } else {
        BUTTON_FILL
    };
    fill_rect(cpu, &surface, left, top, right, bottom, fill);
    fill_rect(cpu, &surface, left, top, right, top + 1, BUTTON_DARK);
    fill_rect(cpu, &surface, left + 1, top + 1, right, top + 2, BUTTON_LIGHT);
    fill_rect(cpu, &surface, left, top, left + 1, bottom, BUTTON_DARK);
    fill_rect(cpu, &surface, left + 1, top + 1, left + 2, bottom - 1, BUTTON_LIGHT);
    fill_rect(cpu, &surface, right - 2, top + 2, right - 1, bottom - 2, BUTTON_DARK);
    fill_rect(cpu, &surface, right - 1, top + 1, right, bottom - 1, BUTTON_LIGHT);
    fill_rect(cpu, &surface, left + 1, bottom - 2, right - 1, bottom - 1, BUTTON_DARK);
    fill_rect(cpu, &surface, left + 1, bottom - 1, right - 1, bottom, BUTTON_LIGHT);
    // The word of the button, in the middle, with the font of the game.
    let font = cpu.ddraw.font_of(cpu.ddraw.text_font);
    let Some(mask) = crate::font::render_line(&button.text, &font) else {
        return;
    };
    let x = left + (right - left - mask.width as i32) / 2 + mask.offset_x;
    let y = top + (bottom - top - mask.height as i32) / 2;
    let (red, green, blue) = BUTTON_TEXT;
    let colour = (blue as u32) << 16 | (green as u32) << 8 | red as u32;
    if cpu.ddraw.overlay_on {
        // The launcher paints the word of the button at the size of the
        // window: there the font is sharp too.
        cpu.ddraw.push_word(surface.address, OverlayText {
            x,
            y,
            height: font.height,
            width: mask.width,
            colour,
            text: button.text.clone(),
        });
        return;
    }
    paint_mask_surface(cpu, &surface, &mask, x, y, colour, None);
}

/// The pixels of the picture under the button of the launcher.
pub struct LauncherPixels {
    /// Where the pixels are: the address of the surface.
    pub address: u32,
    /// The rectangle of the pixels, in the pixels of the game.
    pub rect: [i32; 4],
    /// How many bytes a pixel takes.
    pub bpp: u32,
    /// The distance between two lines of pixels.
    pub pitch: u32,
    /// The pixels themselves.
    pub pixels: Vec<u8>,
}

/// The part of the rectangle of the button that lies on the surface.
fn on_surface(surface: &Surface, rect: [i32; 4]) -> (u32, u32, u32, u32) {
    let left = rect[0].max(0) as u32;
    let top = rect[1].max(0) as u32;
    let right = (rect[2].max(0) as u32).min(surface.width);
    let bottom = (rect[3].max(0) as u32).min(surface.height);
    (left, top, right, bottom)
}

/// Takes a copy of the pixels of the picture under the button.
///
/// The copy is the picture as the game drew it: the button goes on top of
/// it, and it must be able to go away again.
pub(crate) fn save_pixels(cpu: &mut Cpu, surface: &Surface, rect: [i32; 4]) {
    let bytes = (surface.bpp / 8) as usize;
    let (left, top, right, bottom) = on_surface(surface, rect);
    if bytes == 0 || right <= left || bottom <= top {
        cpu.ddraw.launcher_pixels = None;
        return;
    }
    let mut pixels = Vec::with_capacity(((right - left) * (bottom - top)) as usize * bytes);
    for y in top..bottom {
        let row = surface.address + y * surface.pitch + left * bytes as u32;
        pixels.extend_from_slice(&cpu.mem.read_bytes(row, (right - left) as usize * bytes));
    }
    cpu.ddraw.launcher_pixels = Some(LauncherPixels {
        address: surface.address,
        rect: [left as i32, top as i32, right as i32, bottom as i32],
        bpp: surface.bpp,
        pitch: surface.pitch,
        pixels,
    });
}

/// Puts the pixels of the picture under the button back.
///
/// The button of the launcher is not part of the picture of the game: the
/// game must find its own pixels again.
pub(crate) fn restore_pixels(cpu: &mut Cpu) {
    let Some(saved) = cpu.ddraw.launcher_pixels.take() else {
        return;
    };
    let bytes = (saved.bpp / 8) as usize;
    if bytes == 0 {
        return;
    }
    let left = saved.rect[0] as u32;
    let top = saved.rect[1] as u32;
    let right = saved.rect[2] as u32;
    let bottom = saved.rect[3] as u32;
    let width = (right - left) as usize * bytes;
    for (row, y) in (top..bottom).enumerate() {
        let start = row * width;
        let at = saved.address + y * saved.pitch + left * bytes as u32;
        cpu.mem.write_bytes(at, &saved.pixels[start..start + width]);
    }
}

/// Takes the word of the button of the launcher away.
///
/// The word of the button is not a word of the game: when the button goes
/// away, its word must go away with it.
pub(crate) fn erase_word(cpu: &mut Cpu, rect: [i32; 4]) {
    let Some(surface) = cpu.ddraw.primary().cloned() else {
        return;
    };
    let (left, top, right, bottom) = on_surface(&surface, rect);
    erase_words(cpu, &surface, Some((left, top, right, bottom)));
}

/// Draws the button of the launcher and writes the picture again.
///
/// The launcher shows the picture of the game: when the button goes away
/// (or moves) the game does not draw a new frame to say it, so the guest
/// writes the picture itself.
pub(crate) fn publish_button(cpu: &mut Cpu) {
    draw_launcher_button(cpu);
    write_overlay(cpu);
    write_picture(cpu);
    restore_pixels(cpu);
}
