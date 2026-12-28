//! DirectDraw: the objects, the surfaces and the pixels of the game.
//!
//! The game of 1998 asks for DirectDraw 6 at run time, with
//! LoadLibrary and GetProcAddress, and then talks to it with the tables
//! of COM. Here the objects of DirectDraw are built in the memory of the
//! guest, their tables point to the functions of this file, and the
//! picture the game draws is written to a file the launcher shows.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::ddraw_table::{DIRECTDRAW_METHODS, SURFACE_METHODS};
use crate::{Cpu, Reg};

/// The result of a call that worked.
const S_OK: u32 = 0;
/// The result of a call that did nothing.
const S_NOT_IMPLEMENTED: u32 = 0x8000_0001;
/// DirectDraw error: no color key is attached to the surface.
const DDERR_NOCOLORKEY: u32 = 0x8876_0190;
/// The result of a call that ran out of memory.
const E_OUTOFMEMORY: u32 = 0x8007_000E;
/// The flags of a description of a surface: the height, the width and the
/// pixel format. The game asks for them one at a time.
const DDSD_HEIGHT: u32 = 0x2;
const DDSD_WIDTH: u32 = 0x4;
const DDSD_PIXELFORMAT: u32 = 0x1000;

const DDBLT_COLORFILL: u32 = 0x0000_0400;
const DDBLT_KEYSRC: u32 = 0x0000_8000;
const DDBLT_KEYSRCOVERRIDE: u32 = 0x0001_0000;
const DDBLT_ROP: u32 = 0x0002_0000;
const DDBLTFAST_SRCCOLORKEY: u32 = 0x0000_0001;
const DDCKEY_DESTBLT: u32 = 0x0000_0002;
const DDCKEY_SRCBLT: u32 = 0x0000_0008;
const BLACKNESS: u32 = 0x0000_0042;
const WHITENESS: u32 = 0x00FF_0062;
const VIDEO_MEMORY_BYTES: u32 = 16 * 1024 * 1024;

/// The state of DirectDraw inside the guest.
pub struct Ddraw {
    /// The mode of the screen: width, height and bits per pixel.
    pub width: u32,
    pub height: u32,
    pub bpp: u32,
    /// The surfaces, by their number.
    pub surfaces: Vec<Surface>,
    /// Where the picture is written, so the launcher can show it.
    pub frame_path: Option<std::path::PathBuf>,
    /// When the picture of the screen was written the last time.
    pub last_dump: Option<Instant>,
    /// Shared-memory frame slot shared with the launcher when running under it.
    pub frame_shm: Option<crate::frame_shm::FrameShm>,
    /// Guest object pointer of the primary surface, returned by GetGDISurface.
    primary_object: Option<u32>,
    /// The surface the device context of the game draws in.
    pub dc_surface: Option<u32>,
    /// The colour of the text, the one the game set.
    pub text_color: u32,
    /// The words of the game, by the surface they are drawn on: the
    /// guest writes them down and the launcher paints the ones of the
    /// screen at the size of the window, where the font of the game is
    /// sharp.
    pub words: BTreeMap<u32, Vec<OverlayText>>,
    /// True when the launcher paints the words of the game.
    pub overlay_on: bool,
    /// The words of the game, the last time they were written for the
    /// launcher: the file is written again only when they change.
    pub overlay_text: String,
    /// The font selected in the surface device context.
    pub text_font: Option<u32>,
    /// The background mode and colour of the surface device context.
    pub bk_mode: u32,
    pub bk_colour: u32,
    /// The fonts the game created, by their handle.
    pub fonts: BTreeMap<u32, crate::font::Font>,
    /// The button of the launcher, drawn by the guest with the font of the game.
    pub launcher_button: Option<LauncherButton>,
    /// The place the guest locked to write in it: the address of the
    /// surface, the left, the top, the right and the bottom of the place.
    /// The words that were on those pixels are gone when the guest lets
    /// the place go.
    pub locked: Option<(u32, u32, u32, u32, u32)>,
    // Known DIB handles; None denotes a bitmap outside our text-mask scope.
    pub(crate) dibs: BTreeMap<u32, Option<MonoDib>>,
    pub(crate) memory_dcs: BTreeMap<u32, MemoryDc>,
    next_memory_dc: u32,
    next_font: u32,
}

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

/// The monochrome text mask the game later composites itself.
#[derive(Clone, Copy)]
pub(crate) struct MonoDib {
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub top_down: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct MemoryDc {
    pub bitmap: Option<u32>,
    pub colour: u32,
    pub font: Option<u32>,
    pub bk_mode: u32,
    pub bk_colour: u32,
}

/// A surface of the game: a rectangle of pixels in the memory of the
/// guest.
#[derive(Clone)]
pub struct Surface {
    /// Where the pixels are.
    pub address: u32,
    pub width: u32,
    pub height: u32,
    pub bpp: u32,
    /// The distance between two lines of pixels.
    pub pitch: u32,
    /// True for the surface of the screen.
    pub primary: bool,
    /// Optional source/destination color key ranges `(low, high)` for blits.
    pub src_blt_key: Option<u32>,
    pub dst_blt_key: Option<u32>,
}

/// How far the game can move a word and still be the same word: the
/// game moves the word under the mouse by a couple of pixels.
const WORD_NEAR: i32 = 6;

impl Ddraw {
    pub fn new() -> Ddraw {
        let frame_path = crate::data_dir().map(|folder| folder.join("frame.raw"));
        let frame_shm = std::env::var(crate::frame_shm::ENV_VAR)
            .ok()
            .filter(|name| !name.is_empty())
            .and_then(|name| crate::frame_shm::FrameShm::open(&name));
        Ddraw {
            width: 640,
            height: 480,
            bpp: 16,
            surfaces: Vec::new(),
            frame_path,
            frame_shm,
            last_dump: None,
            primary_object: None,
            dc_surface: None,
            text_color: 0x00FF_FFFF,
            words: BTreeMap::new(),
            overlay_on: false,
            overlay_text: String::new(),
            text_font: None,
            bk_mode: 1,
            bk_colour: 0,
            fonts: BTreeMap::new(),
            launcher_button: None,
            locked: None,
            dibs: BTreeMap::new(),
            memory_dcs: BTreeMap::new(),
            next_memory_dc: 0x8000_4000,
            next_font: 0x9000_0000,
        }
    }

    pub(crate) fn memory_dc(&mut self) -> u32 {
        let handle = self.next_memory_dc;
        self.next_memory_dc = self.next_memory_dc.wrapping_add(1);
        self.memory_dcs.insert(
            handle,
            MemoryDc {
                bitmap: None,
                colour: 0,
                font: None,
                bk_mode: 1,
                bk_colour: 0,
            },
        );
        handle
    }

    pub(crate) fn new_font(&mut self, font: crate::font::Font) -> u32 {
        let handle = self.next_font;
        self.next_font = self.next_font.wrapping_add(1);
        self.fonts.insert(handle, font);
        handle
    }

    pub(crate) fn font_of(&self, handle: Option<u32>) -> crate::font::Font {
        handle
            .and_then(|id| self.fonts.get(&id))
            .cloned()
            .unwrap_or_default()
    }

    /// The surface of the screen, if it is there.
    fn primary(&self) -> Option<&Surface> {
        self.surfaces.iter().find(|surface| surface.primary)
    }
}

/// Creates the object of DirectDraw.
///
/// The game asks for it with the address it found in ddraw.dll.
pub fn direct_draw_create(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let object = new_object(cpu);
    // The address of the object goes where the game asked for it.
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], object);
    }
    finish(cpu, S_OK, continuation)
}

/// Makes the object of DirectDraw, with its table of methods.
pub fn new_object(cpu: &mut Cpu) -> u32 {
    let vtable = build_vtable(cpu, "dd", DIRECTDRAW_METHODS);
    let object = cpu.mem.alloc(4);
    cpu.mem.write_u32(object, vtable);
    object
}

/// Tells the game the devices of DirectDraw: the screen, the only one
/// this machine has.
pub fn direct_draw_enumerate(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[0] != 0 {
        let description = cpu.mem.alloc_string("Primary Display Driver");
        let name = cpu.mem.alloc_string("display");
        // The device of the screen has no identifier of its own.
        call_back(cpu, args[0], &[0, description, name, args[1]]);
    }
    finish(cpu, S_OK, continuation)
}

/// The methods of the object of DirectDraw.
pub fn dd_method(cpu: &mut Cpu, slot: u32) -> u32 {
    if let Some((name, _)) = DIRECTDRAW_METHODS.get(slot as usize) {
        if crate::win32::trace_wanted("surface", name) {
            eprintln!("ddraw IDirectDraw::{name} t{}", cpu.thread_id);
        }
    }
    match slot {
        0 => query_interface(cpu),
        6 => create_surface(cpu),
        8 => enum_display_modes(cpu),
        11 => get_caps(cpu),
        12 => get_display_mode(cpu),
        15 => get_gdi_surface(cpu),
        16 => get_monitor_frequency(cpu),
        17 => get_scan_line(cpu),
        18 => get_vertical_blank_status(cpu),
        19 => restore_display_mode(cpu),
        20 => set_cooperative_level(cpu),
        21 => set_display_mode(cpu),
        22 => wait_for_vertical_blank(cpu),
        23 => get_available_vid_mem(cpu),
        _ => simple_method(cpu, DIRECTDRAW_METHODS, slot),
    }
}

/// The methods of a surface.
pub fn surface_method(cpu: &mut Cpu, slot: u32) -> u32 {
    if let Some((name, _)) = SURFACE_METHODS.get(slot as usize) {
        if crate::win32::trace_wanted("surface", name) {
            let stack = cpu.r(Reg::Esp);
            let caller = if cpu.mem.is_readable(stack, 4) {
                cpu.mem.read_u32(stack)
            } else {
                0
            };
            let mut line = format!(
                "surface {name} could t{} at 0x{stack:08X} from 0x{caller:08X}",
                cpu.thread_id
            );
            for index in 0..6u32 {
                line.push_str(&format!(" [{:X}]", cpu.mem.read_u32(stack + 4 * (index + 1))));
            }
            eprintln!("{line}");
            if *name == "Blt" {
                let flags = cpu.mem.read_u32(stack + 20);
                let fx = cpu.mem.read_u32(stack + 24);
                eprintln!("  blt flags 0x{flags:X} fx 0x{fx:X}");
                if fx != 0 && cpu.mem.is_readable(fx, 96) {
                    let fields: Vec<String> = (0..24u32)
                        .map(|index| format!("{:X}", cpu.mem.read_u32(fx + 4 * index)))
                        .collect();
                    eprintln!("  blt fx: {}", fields.join(" "));
                }
                let what = |object: u32| match surface_of(cpu, object) {
                    Some(surface) => format!(
                        "{}x{} {}",
                        surface.width,
                        surface.height,
                        if surface.primary { "primary" } else { "offscreen" }
                    ),
                    None => "none".to_string(),
                };
                eprintln!(
                    "  blt target {} source {}",
                    what(cpu.mem.read_u32(stack + 4)),
                    what(cpu.mem.read_u32(stack + 12))
                );
                eprintln!(
                    "  blt dest {:?} source {:?}",
                    read_rect(cpu, cpu.mem.read_u32(stack + 8)),
                    read_rect(cpu, cpu.mem.read_u32(stack + 16))
                );
            }
        }
    }
    match slot {
        0 => query_interface(cpu),
        5 => blt(cpu),
        7 => blt_fast(cpu),
        11 => flip(cpu),
        13 => get_blt_status(cpu),
        14 => get_surface_caps(cpu),
        16 => get_color_key(cpu),
        17 => get_dc(cpu),
        18 => get_flip_status(cpu),
        21 => get_pixel_format(cpu),
        22 => get_surface_desc(cpu),
        24 => is_lost(cpu),
        25 => lock(cpu),
        27 => restore(cpu),
        29 => set_color_key(cpu),
        32 => unlock(cpu),
        _ => simple_method(cpu, SURFACE_METHODS, slot),
    }
}

/// A method that only has to answer that it did nothing.
pub(crate) fn simple_method(cpu: &mut Cpu, methods: &[(&str, u32)], slot: u32) -> u32 {
    let count = methods.get(slot as usize).map(|(_, args)| *args).unwrap_or(1);
    let (_, continuation) = pop_frame(cpu, count);
    finish(cpu, S_OK, continuation)
}

/// The game asks if the object is another one: it always is.
pub(crate) fn query_interface(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], args[0]);
    }
    finish(cpu, S_OK, continuation)
}


/// The colours of the buttons of the menu of the game.
const BUTTON_FILL: (u8, u8, u8) = (144, 128, 56);
const BUTTON_DARK: (u8, u8, u8) = (88, 72, 8);
const BUTTON_LIGHT: (u8, u8, u8) = (192, 180, 144);
const BUTTON_TEXT: (u8, u8, u8) = (0, 8, 56);

/// The colour of a pixel, in the format of the surface.
fn pixel_value(bpp: u32, (red, green, blue): (u8, u8, u8)) -> u32 {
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
fn fill_rect(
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

#[path = "ddraw_blit.rs"]
mod ddraw_blit;
#[path = "ddraw_frame.rs"]
mod ddraw_frame;
#[path = "ddraw_surface.rs"]
mod ddraw_surface;
#[path = "ddraw_text.rs"]
mod ddraw_text;
#[path = "ddraw_vtable.rs"]
mod ddraw_vtable;
#[path = "ddraw_wide.rs"]
mod ddraw_wide;
#[path = "ddraw_words.rs"]
mod ddraw_words;

use self::ddraw_blit::*;
use self::ddraw_frame::*;
use self::ddraw_surface::*;
use self::ddraw_text::*;
use self::ddraw_wide::*;
use self::ddraw_words::*;

pub use self::ddraw_frame::primary_picture;
pub use self::ddraw_text::{OverlayText, overlay_text};
pub use self::ddraw_text::draw_text;
pub(crate) use self::ddraw_frame::{dump_picture, dump_picture_if_due, primary_raw_copy, raw_to_rgb24};
pub(crate) use self::ddraw_text::{draw_mono_text, draw_text_surface};
pub(crate) use self::ddraw_vtable::{build_vtable, call_back, finish, pop_frame};

#[cfg(test)]
/// Makes a surface with the caps the game asks for, and gives back
/// the object the game got.
pub(super) fn create_surface_of(cpu: &mut Cpu, caps: u32) -> u32 {
    cpu.sr(Reg::Esp, 0x0050_0000);
    let desc = 0x0041_0000;
    cpu.mem.write_u32(desc, 108);
    cpu.mem.write_u32(desc + 4, 0x1);
    cpu.mem.write_u32(desc + 104, caps);
    let out = 0x0041_1000;
    for value in [0u32, out, desc, 0x0041_0200] {
        cpu.push_u32(value);
    }
    cpu.push_u32(0x0040_0001);
    assert_eq!(create_surface(cpu), 0x0040_0001);
    cpu.mem.read_u32(out)
}



#[cfg(test)]
mod tests {
    use super::*;

    /// The address of the callback the test gives to DirectDraw.
    const CALLBACK: u32 = 0x0050_3000;

    /// What the callback of the test saw: the four arguments.
    static SAW: std::sync::Mutex<Vec<(u32, u32, u32, u32)>> = std::sync::Mutex::new(Vec::new());

    /// Stands for the callback of the game.
    fn fake_callback(cpu: &mut Cpu, start: u32) -> u32 {
        if start != CALLBACK {
            return 0;
        }
        let stack = cpu.r(Reg::Esp);
        SAW.lock().unwrap().push((
            cpu.mem.read_u32(stack + 4),
            cpu.mem.read_u32(stack + 8),
            cpu.mem.read_u32(stack + 12),
            cpu.mem.read_u32(stack + 16),
        ));
        cpu.sr(Reg::Eax, 1);
        0x7FFF_FF00
    }

    #[test]
    fn the_game_is_told_the_device_of_the_screen() {
        // DirectDrawEnumerateA asks the callback for every device, with
        // the identifier, the description, the name and the context of
        // the game.
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_callback);
        SAW.lock().unwrap().clear();
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let context = 0x1234_5678;
        cpu.push_u32(context);
        cpu.push_u32(CALLBACK);
        cpu.push_u32(0x0050_0100);
        let next = direct_draw_enumerate(&mut cpu);
        assert_eq!(next, 0x0050_0100);
        assert_eq!(cpu.r(Reg::Eax), S_OK);
        let saw = SAW.lock().unwrap().clone();
        assert_eq!(saw.len(), 1);
        // The screen is the device that has no identifier of its own.
        assert_eq!(saw[0].0, 0);
        assert_ne!(saw[0].1, 0);
        assert_ne!(saw[0].2, 0);
        assert_eq!(saw[0].3, context);
        assert_eq!(cpu.mem.read_cstr(saw[0].1, 64), "Primary Display Driver");
        assert_eq!(cpu.mem.read_cstr(saw[0].2, 64), "display");
    }

    #[test]
    fn the_button_of_the_launcher_is_drawn_by_the_guest_with_the_font_of_the_game() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 200;
        cpu.ddraw.height = 100;
        let primary = create_surface_of(&mut cpu, 0x200);
        let surface = surface_of(&cpu, primary).unwrap();
        // The launcher says where the button is and what it says: the guest
        // draws it with the colours and the font of the menu of the game.
        cpu.ddraw.launcher_button = Some(LauncherButton {
            rect: [10, 10, 90, 40],
            hovered: false,
            text: "Opzioni".to_string(),
        });
        draw_launcher_button(&mut cpu);
        let at = |cpu: &Cpu, x: u32, y: u32| {
            cpu.mem
                .read_u16(surface.address + y * surface.pitch + x * 2)
        };
        // The button wears the colour of the buttons of the menu.
        assert_eq!(at(&cpu, 20, 20), pixel_value(surface.bpp, BUTTON_FILL) as u16);
        // The dark line is on the top and on the left of the button.
        assert_eq!(at(&cpu, 20, 10), pixel_value(surface.bpp, BUTTON_DARK) as u16);
        assert_eq!(at(&cpu, 10, 20), pixel_value(surface.bpp, BUTTON_DARK) as u16);
        // The light line is inside it.
        assert_eq!(at(&cpu, 20, 11), pixel_value(surface.bpp, BUTTON_LIGHT) as u16);
        // The word of the button is there: it is darker than the button.
        let fill = pixel_value(surface.bpp, BUTTON_FILL);
        let words = (10..40u32)
            .flat_map(|y| (10..90u32).map(move |x| (x, y)))
            .filter(|(x, y)| (at(&cpu, *x, *y) as u32) < fill / 2)
            .count();
        assert!(words > 0, "the word of the button is not on it");
    }

    #[test]
    fn the_word_of_the_button_of_the_launcher_is_on_the_screen() {
        // The launcher paints the words of the game at the size of the
        // window: the word of the button of the launcher is one of them,
        // on the surface of the screen.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 200;
        cpu.ddraw.height = 100;
        let primary = create_surface_of(&mut cpu, 0x200);
        cpu.ddraw.overlay_on = true;
        cpu.ddraw.launcher_button = Some(LauncherButton {
            rect: [10, 10, 90, 40],
            hovered: false,
            text: "Opzioni".to_string(),
        });
        draw_launcher_button(&mut cpu);
        let words = cpu.ddraw.screen_words();
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].text, "Opzioni");
        assert!(overlay_text(&cpu).contains("Opzioni"));
        let _ = primary;
    }

}
