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
const SRCCOPY: u32 = 0x00CC_0020;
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
    /// The font selected in the surface device context.
    pub text_font: Option<u32>,
    /// The background mode and colour of the surface device context.
    pub bk_mode: u32,
    pub bk_colour: u32,
    /// The fonts the game created, by their handle.
    pub fonts: BTreeMap<u32, crate::font::Font>,
    // Known DIB handles; None denotes a bitmap outside our text-mask scope.
    pub(crate) dibs: BTreeMap<u32, Option<MonoDib>>,
    pub(crate) memory_dcs: BTreeMap<u32, MemoryDc>,
    next_memory_dc: u32,
    next_font: u32,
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
            text_font: None,
            bk_mode: 1,
            bk_colour: 0,
            fonts: BTreeMap::new(),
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

/// Creates a surface: the screen itself or a place to draw in.
fn create_surface(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    let desc = args[1];
    let flags = cpu.mem.read_u32(desc + 4);
    // The game asks for the width and the height only when the flags of
    // the structure say so: the other fields can hold what an earlier use
    // of the place left there, and the surface takes the mode of the
    // screen, as on Windows.
    let asked_width = if flags & DDSD_WIDTH != 0 {
        cpu.mem.read_u32(desc + 12)
    } else {
        0
    };
    let asked_height = if flags & DDSD_HEIGHT != 0 {
        cpu.mem.read_u32(desc + 8)
    } else {
        0
    };
    let width = if asked_width == 0 {
        cpu.ddraw.width
    } else {
        asked_width
    };
    let height = if asked_height == 0 {
        cpu.ddraw.height
    } else {
        asked_height
    };
    let caps = cpu.mem.read_u32(desc + 104);
    // The caps of the primary surface say that it is the screen.
    let primary = caps & 0x200 != 0;
    // The depth of the surface: the game asks for it in the pixel
    // format of the structure, when it asks for one.
    let asked = if flags & DDSD_PIXELFORMAT != 0 {
        cpu.mem.read_u32(desc + 84)
    } else {
        0
    };
    let bpp = if asked == 0 { cpu.ddraw.bpp } else { asked };
    let pitch = width * (bpp / 8);
    let bytes = pitch.checked_mul(height).unwrap_or(u32::MAX);
    if bytes.saturating_add(16) > cpu.mem.room() {
        // Windows gives NULL and the game takes another road.
        if args[2] != 0 {
            cpu.mem.write_u32(args[2], 0);
        }
        return finish(cpu, E_OUTOFMEMORY, continuation);
    }
    if crate::win32::trace_wanted("surface", "create") {
        eprintln!(
            "surface create desc {desc:#x} flags {flags:#x} {width}x{height} bpp {bpp} pitch {pitch} bytes {bytes} caps {caps:#x} primary {primary}"
        );
    }
    let address = cpu.mem.alloc(bytes);
    let vtable = build_vtable(cpu, "surface", SURFACE_METHODS);
    let object = cpu.mem.alloc(8);
    cpu.mem.write_u32(object, vtable);
    let number = cpu.ddraw.surfaces.len() as u32;
    cpu.mem.write_u32(object + 4, number);
    cpu.ddraw.surfaces.push(Surface {
        address,
        width,
        height,
        bpp,
        pitch,
        primary,
        src_blt_key: None,
        dst_blt_key: None,
    });
    if primary {
        cpu.ddraw.primary_object = Some(object);
    }
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], object);
    }
    finish(cpu, S_OK, continuation)
}

/// Tells the game the modes of the screen.
fn enum_display_modes(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    for mode in &modes() {
        let desc = cpu.mem.alloc(108);
        write_desc(cpu, desc, mode.0, mode.1, mode.2, mode.3, 0);
        if !call_back(cpu, args[4], &[desc, args[3]]) {
            break;
        }
    }
    finish(cpu, S_OK, continuation)
}

/// The modes of the screen: the ones the game of 1998 knows, with the
/// distance between two lines of pixels.
fn modes() -> Vec<(u32, u32, u32, u32)> {
    let mut modes = Vec::new();
    for height in [480u32, 600, 768] {
        let width = match height {
            480 => 640,
            600 => 800,
            _ => 1024,
        };
        for bpp in [8u32, 16, 32] {
            modes.push((width, height, bpp, width * (bpp / 8)));
        }
    }
    modes
}

/// Writes what the game wants to know about a surface.
///
/// The game was written against DirectDraw 1.0: the structure of a
/// surface is the one of that version, 108 bytes, with the depth of
/// the pixels in its pixel format.
fn write_desc(cpu: &mut Cpu, desc: u32, width: u32, height: u32, bpp: u32, pitch: u32, caps: u32) {
    // DDSD_CAPS, DDSD_HEIGHT, DDSD_WIDTH, DDSD_PITCH, DDSD_PIXELFORMAT.
    const FLAGS: u32 = 0x1 | 0x2 | 0x4 | 0x8 | 0x1000;
    cpu.mem.write_u32(desc, 108);
    cpu.mem.write_u32(desc + 4, FLAGS);
    cpu.mem.write_u32(desc + 8, height);
    cpu.mem.write_u32(desc + 12, width);
    cpu.mem.write_u32(desc + 16, pitch);
    // The pixel format: 32 bytes at the end of the structure.
    cpu.mem.write_u32(desc + 72, 32);
    cpu.mem.write_u32(desc + 76, 0x40);
    cpu.mem.write_u32(desc + 84, bpp);
    let (red, green, blue) = masks(bpp);
    cpu.mem.write_u32(desc + 88, red);
    cpu.mem.write_u32(desc + 92, green);
    cpu.mem.write_u32(desc + 96, blue);
    cpu.mem.write_u32(desc + 104, caps);
}

/// The masks of the three colours of a depth.
fn masks(bpp: u32) -> (u32, u32, u32) {
    match bpp {
        16 => (0xF800, 0x07E0, 0x001F),
        32 => (0x00FF_0000, 0x0000_FF00, 0x0000_00FF),
        _ => (0, 0, 0),
    }
}

/// The caps of a surface: the screen has its own.
fn caps_of(surface: &Surface) -> u32 {
    if surface.primary {
        // DDSCAPS_PRIMARYSURFACE.
        0x200
    } else {
        0
    }
}

/// The capabilities of the screen.
fn get_caps(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    for pointer in [args[1], args[2]] {
        if pointer == 0 {
            continue;
        }
        cpu.mem.write_u32(pointer, 124);
        cpu.mem.write_u32(pointer + 4, 0x0000_0081);
        cpu.mem.write_u32(pointer + 8, 0x0000_2000);
        cpu.mem.write_u32(pointer + 76, 16 * 1024 * 1024);
        cpu.mem.write_u32(pointer + 80, 12);
    }
    finish(cpu, S_OK, continuation)
}

/// The mode the screen is in.
fn get_display_mode(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        write_desc(
            cpu,
            args[1],
            cpu.ddraw.width,
            cpu.ddraw.height,
            cpu.ddraw.bpp,
            cpu.ddraw.width * (cpu.ddraw.bpp / 8),
            0x200,
        );
    }
    finish(cpu, S_OK, continuation)
}

/// The mode the game asks for.
fn set_display_mode(cpu: &mut Cpu) -> u32 {
    // The game pushes six words before the call (the object, the width,
    // the height, the depth of the pixels and two more) and reads the
    // width, the height and the depth from the second, the third and the
    // fourth word.
    let (args, continuation) = pop_frame(cpu, 6);
    cpu.ddraw.width = args[1];
    cpu.ddraw.height = args[2];
    cpu.ddraw.bpp = args[3];
    // The surface of the screen is made again, with the new mode.
    cpu.ddraw.surfaces.retain(|surface| !surface.primary);
    cpu.ddraw.primary_object = None;
    finish(cpu, S_OK, continuation)
}

fn get_gdi_surface(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem
            .write_u32(args[1], cpu.ddraw.primary_object.unwrap_or(0));
    }
    finish(cpu, S_OK, continuation)
}

fn get_monitor_frequency(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 60);
    }
    finish(cpu, S_OK, continuation)
}

fn get_scan_line(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 0);
    }
    finish(cpu, S_OK, continuation)
}

fn get_vertical_blank_status(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 1);
    }
    finish(cpu, S_OK, continuation)
}

fn wait_for_vertical_blank(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 3);
    finish(cpu, S_OK, continuation)
}

fn get_available_vid_mem(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 4);
    if args[2] != 0 {
        cpu.mem.write_u32(args[2], VIDEO_MEMORY_BYTES);
    }
    if args[3] != 0 {
        cpu.mem.write_u32(args[3], VIDEO_MEMORY_BYTES);
    }
    finish(cpu, S_OK, continuation)
}

/// The window of the game.
fn set_cooperative_level(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 3);
    finish(cpu, S_OK, continuation)
}

/// The screen goes back to the mode of the desktop.
fn restore_display_mode(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, S_OK, continuation)
}

/// Gives the game the place to draw.
///
/// The method fills the structure of the surface the game passes as its
/// third argument, and puts the place of the pixels in it.
fn lock(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    let surface = match surface_of(cpu, args[0]) {
        Some(surface) => surface,
        None => return finish(cpu, S_NOT_IMPLEMENTED, continuation),
    };
    let rect = read_rect(cpu, args[1]);
    let mut address = surface.address;
    let mut width = surface.width;
    let mut height = surface.height;
    if let Some((left, top, right, bottom)) = rect {
        let clamped_left = left.min(surface.width);
        let clamped_top = top.min(surface.height);
        let clamped_right = right.min(surface.width).max(clamped_left);
        let clamped_bottom = bottom.min(surface.height).max(clamped_top);
        let bytes = surface.bpp / 8;
        address = surface.address + clamped_top * surface.pitch + clamped_left * bytes;
        width = clamped_right - clamped_left;
        height = clamped_bottom - clamped_top;
    }
    let desc = args[2];
    if desc != 0 {
        write_desc(
            cpu,
            desc,
            width,
            height,
            surface.bpp,
            surface.pitch,
            caps_of(&surface),
        );
        // DDSD_LPSURFACE says that the place of the pixels is there.
        cpu.mem.write_u32(desc + 4, 0x1 | 0x2 | 0x4 | 0x8 | 0x800 | 0x1000);
        cpu.mem.write_u32(desc + 36, address);
    }
    finish(cpu, S_OK, continuation)
}

/// The game is done with the place to draw.
fn unlock(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 2);
    finish(cpu, S_OK, continuation)
}

/// Puts the picture of one surface on the screen.
///
/// Without another surface to flip to, the picture goes to the screen
/// itself.
fn flip(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let source = surface_of(cpu, args[0]);
    let target = match args[1] {
        0 => cpu.ddraw.surfaces.iter().find(|s| s.primary).cloned(),
        other => surface_of(cpu, other),
    };
    if let (Some(source), Some(target)) = (source, target) {
        if source.address != target.address {
            copy_surface(cpu, &source, &target, None, None);
        }
        if target.primary {
            dump_picture(cpu);
        }
    }
    finish(cpu, S_OK, continuation)
}

/// Copies a part of a surface on another one.
///
/// The method takes the rectangle of the destination, the surface of the
/// source and the rectangle of the source.
fn blt(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 6);
    let target = surface_of(cpu, args[0]);
    let source = surface_of(cpu, args[2]);
    let flags = args[4];
    let fx = args[5];
    if let Some(target) = target {
        let target_rect = read_rect(cpu, args[1]);
        let mut drawn = false;
        if flags & DDBLT_ROP != 0 && fx != 0 && cpu.mem.is_readable(fx, 12) {
            let rop = cpu.mem.read_u32(fx + 8);
            match rop {
                BLACKNESS => {
                    fill_surface(cpu, &target, target_rect, 0);
                    drawn = true;
                }
                WHITENESS => {
                    fill_surface(cpu, &target, target_rect, 0xFFFF_FFFF);
                    drawn = true;
                }
                SRCCOPY => {
                    if let Some(source) = source.as_ref() {
                        let source_rect = read_rect(cpu, args[3]);
                        let src_key = resolve_src_key(cpu, source, flags, fx);
                        blit_surface(cpu, source, &target, source_rect, target_rect, src_key);
                        drawn = true;
                    }
                }
                _ => {
                    if let Some(source) = source.as_ref() {
                        let source_rect = read_rect(cpu, args[3]);
                        let src_key = resolve_src_key(cpu, source, flags, fx);
                        blit_surface(cpu, source, &target, source_rect, target_rect, src_key);
                        drawn = true;
                    }
                }
            }
        } else if let Some(source) = source {
            let source_rect = read_rect(cpu, args[3]);
            let src_key = resolve_src_key(cpu, &source, flags, fx);
            blit_surface(cpu, &source, &target, source_rect, target_rect, src_key);
            drawn = true;
        } else if flags & DDBLT_COLORFILL != 0 && fx != 0 {
            let colour = cpu.mem.read_u32(fx + 80);
            fill_surface(cpu, &target, target_rect, colour);
            drawn = true;
        }
        if drawn && target.primary {
            dump_frame(cpu);
        }
    }
    finish(cpu, S_OK, continuation)
}

fn resolve_src_key(cpu: &Cpu, source: &Surface, flags: u32, fx: u32) -> Option<u32> {
    if flags & DDBLT_KEYSRCOVERRIDE != 0 && fx != 0 && cpu.mem.is_readable(fx, 100) {
        // DDBLTFX::ddckSrcColorkey is at offset +92: the key of the colour
        // that is not drawn, one word like every DDCOLORKEY.
        Some(cpu.mem.read_u32(fx + 92))
    } else if flags & DDBLT_KEYSRC != 0 {
        source.src_blt_key
    } else {
        None
    }
}

/// Copies a part of a surface on another one, the way the game
/// presents its picture.
///
/// The first two words after the object pointer are destination x and y.
fn blt_fast(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 6);
    let target = surface_of(cpu, args[0]);
    let source = surface_of(cpu, args[3]);
    let trans = args[5];
    if let (Some(target), Some(source)) = (target, source) {
        let source_rect = read_rect(cpu, args[4]);
        let (left, top, right, bottom) = source_rect.unwrap_or((0, 0, source.width, source.height));
        let (x, y) = (args[1], args[2]);
        let target_rect = Some((
            x,
            y,
            x.saturating_add(right.saturating_sub(left)),
            y.saturating_add(bottom.saturating_sub(top)),
        ));
        let src_key = if trans & DDBLTFAST_SRCCOLORKEY != 0 {
            source.src_blt_key
        } else {
            None
        };
        blit_surface(cpu, &source, &target, source_rect, target_rect, src_key);
        if target.primary {
            dump_frame(cpu);
        }
    }
    finish(cpu, S_OK, continuation)
}

fn get_blt_status(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 2);
    finish(cpu, S_OK, continuation)
}

fn get_flip_status(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 2);
    finish(cpu, S_OK, continuation)
}

fn is_lost(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, S_OK, continuation)
}

fn restore(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, S_OK, continuation)
}

fn get_surface_caps(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let Some(surface) = surface_of(cpu, args[0]) else {
        return finish(cpu, S_NOT_IMPLEMENTED, continuation);
    };
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], caps_of(&surface));
    }
    finish(cpu, S_OK, continuation)
}

fn get_pixel_format(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let Some(surface) = surface_of(cpu, args[0]) else {
        return finish(cpu, S_NOT_IMPLEMENTED, continuation);
    };
    if args[1] != 0 {
        let pf = args[1];
        let (red, green, blue) = masks(surface.bpp);
        cpu.mem.write_u32(pf, 32);
        cpu.mem.write_u32(pf + 4, 0x40);
        cpu.mem.write_u32(pf + 8, 0);
        cpu.mem.write_u32(pf + 12, surface.bpp);
        cpu.mem.write_u32(pf + 16, red);
        cpu.mem.write_u32(pf + 20, green);
        cpu.mem.write_u32(pf + 24, blue);
        cpu.mem.write_u32(pf + 28, 0);
    }
    finish(cpu, S_OK, continuation)
}

fn get_color_key(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let Some(surface) = surface_of(cpu, args[0]) else {
        return finish(cpu, S_NOT_IMPLEMENTED, continuation);
    };
    let key = match args[1] {
        f if f & DDCKEY_SRCBLT != 0 => surface.src_blt_key,
        f if f & DDCKEY_DESTBLT != 0 => surface.dst_blt_key,
        _ => None,
    };
    match key {
        Some(key) => {
            // DDCOLORKEY is one word: the four bytes after it belong to the
            // game and must not be touched.
            if args[2] != 0 {
                cpu.mem.write_u32(args[2], key);
            }
            finish(cpu, S_OK, continuation)
        }
        None => finish(cpu, DDERR_NOCOLORKEY, continuation),
    }
}

fn set_color_key(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    if args[0] == 0 {
        return finish(cpu, S_NOT_IMPLEMENTED, continuation);
    }
    let number = cpu.mem.read_u32(args[0] + 4) as usize;
    // DDCOLORKEY is one word: the game writes the colour that must not
    // be drawn, and nothing else.
    let key = if args[2] != 0 && cpu.mem.is_readable(args[2], 4) {
        Some(cpu.mem.read_u32(args[2]))
    } else {
        None
    };
    if crate::win32::trace_enabled() {
        eprintln!("surface colour key {:08X}", key.unwrap_or(0));
    }
    if let Some(surface) = cpu.ddraw.surfaces.get_mut(number) {
        if args[1] & DDCKEY_SRCBLT != 0 {
            surface.src_blt_key = key;
        }
        if args[1] & DDCKEY_DESTBLT != 0 {
            surface.dst_blt_key = key;
        }
    }
    finish(cpu, S_OK, continuation)
}

/// Colours a part of a surface: the whole one, or the rectangle the
/// game gives.
fn fill_surface(cpu: &mut Cpu, target: &Surface, rect: Option<(u32, u32, u32, u32)>, colour: u32) {
    let bytes = target.bpp / 8;
    if bytes == 0 {
        return;
    }
    let (left, top, right, bottom) = rect.unwrap_or((0, 0, target.width, target.height));
    let right = right.min(target.width);
    let bottom = bottom.min(target.height);
    let width = right.saturating_sub(left);
    let height = bottom.saturating_sub(top);
    let row_bytes = width as usize * bytes as usize;
    if row_bytes == 0 || height == 0 {
        return;
    }
    if colour == 0 {
        if left == 0 && row_bytes == target.pitch as usize {
            let address = target.address + top * target.pitch;
            cpu.mem
                .bytes_mut(address, row_bytes * height as usize)
                .fill(0);
        } else {
            for row in top..bottom {
                let address = target.address + row * target.pitch + left * bytes;
                cpu.mem.bytes_mut(address, row_bytes).fill(0);
            }
        }
        return;
    }
    let first_row = target.address + top * target.pitch + left * bytes;
    let pixel = colour.to_le_bytes();
    let step = bytes as usize;
    {
        let dest = cpu.mem.bytes_mut(first_row, row_bytes);
        for chunk in dest.chunks_exact_mut(step) {
            chunk.copy_from_slice(&pixel[..step]);
        }
    }
    for row in (top + 1)..bottom {
        let address = target.address + row * target.pitch + left * bytes;
        cpu.mem.copy_bytes(first_row, address, row_bytes);
    }
}

/// Writes a line of text on the surface of the device context of the game:
/// the TextOutA path, with the font selected in the surface device context.
pub fn draw_text(cpu: &mut Cpu, x: i32, y: i32, text: &str) {
    let surface = match cpu
        .ddraw
        .dc_surface
        .and_then(|number| cpu.ddraw.surfaces.get(number as usize))
    {
        Some(surface) => surface.clone(),
        None => return,
    };
    if surface.bpp / 8 == 0 {
        return;
    }
    let font = cpu.ddraw.font_of(cpu.ddraw.text_font);
    let colour = cpu.ddraw.text_color;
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

fn paint_mask_surface(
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
fn get_dc(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    // shortcut: one device context for the whole game, the last surface
    // that asked for one; a table of them when the game draws in two.
    cpu.ddraw.dc_surface = Some(cpu.mem.read_u32(args[0] + 4));
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 0x0001_0001);
    }
    finish(cpu, S_OK, continuation)
}

/// What the surface is.
fn get_surface_desc(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let surface = match surface_of(cpu, args[0]) {
        Some(surface) => surface,
        None => return finish(cpu, S_NOT_IMPLEMENTED, continuation),
    };
    if args[1] != 0 {
        write_desc(
            cpu,
            args[1],
            surface.width,
            surface.height,
            surface.bpp,
            surface.pitch,
            caps_of(&surface),
        );
        cpu.mem.write_u32(args[1] + 36, surface.address);
    }
    finish(cpu, S_OK, continuation)
}

/// The surface a guest address stands for.
fn surface_of(cpu: &Cpu, object: u32) -> Option<Surface> {
    if object == 0 {
        return None;
    }
    let number = cpu.mem.read_u32(object + 4);
    cpu.ddraw.surfaces.get(number as usize).cloned()
}

/// A rectangle of the game: left, top, right, bottom.
fn read_rect(cpu: &Cpu, pointer: u32) -> Option<(u32, u32, u32, u32)> {
    if pointer == 0 {
        return None;
    }
    Some((
        cpu.mem.read_u32(pointer) as i32 as u32,
        cpu.mem.read_u32(pointer + 4) as i32 as u32,
        cpu.mem.read_u32(pointer + 8) as i32 as u32,
        cpu.mem.read_u32(pointer + 12) as i32 as u32,
    ))
}

/// Copies or scales pixels from `source` to `target`, optionally skipping
/// the pixels of the colour `src_key`.
fn blit_surface(
    cpu: &mut Cpu,
    source: &Surface,
    target: &Surface,
    source_rect: Option<(u32, u32, u32, u32)>,
    target_rect: Option<(u32, u32, u32, u32)>,
    src_key: Option<u32>,
) {
    let bytes = source.bpp / 8;
    if bytes == 0 || source.bpp != target.bpp {
        return;
    }
    let (sl, st, sr, sb) = source_rect.unwrap_or((0, 0, source.width, source.height));
    let (tl, tt, tr, tb) = target_rect.unwrap_or((0, 0, target.width, target.height));
    let sl = sl.min(source.width);
    let st = st.min(source.height);
    let sw = sr.min(source.width).saturating_sub(sl);
    let sh = sb.min(source.height).saturating_sub(st);
    let tl = tl.min(target.width);
    let tt = tt.min(target.height);
    let tw = tr.min(target.width).saturating_sub(tl);
    let th = tb.min(target.height).saturating_sub(tt);
    if sw == 0 || sh == 0 || tw == 0 || th == 0 {
        return;
    }
    if src_key.is_none() && sw == tw && sh == th {
        copy_surface(cpu, source, target, source_rect, target_rect);
        return;
    }
    let read_pixel = |cpu: &Cpu, addr: u32| -> u32 {
        match bytes {
            2 => cpu.mem.read_u16(addr) as u32,
            4 => cpu.mem.read_u32(addr),
            _ => cpu.mem.read_u8(addr) as u32,
        }
    };
    for dy in 0..th {
        let sy = st + (dy as u64 * sh as u64 / th as u64) as u32;
        for dx in 0..tw {
            let sx = sl + (dx as u64 * sw as u64 / tw as u64) as u32;
            let from = source.address + sy * source.pitch + sx * bytes;
            let pixel = read_pixel(cpu, from);
            if let Some(key) = src_key {
                if pixel == key {
                    continue;
                }
            }
            let to = target.address + (tt + dy) * target.pitch + (tl + dx) * bytes;
            match bytes {
                2 => cpu.mem.write_u16(to, pixel as u16),
                4 => cpu.mem.write_u32(to, pixel),
                _ => cpu.mem.write_u8(to, pixel as u8),
            }
        }
    }
}

/// Copies the pixels of a surface on another one.
fn copy_surface(
    cpu: &mut Cpu,
    source: &Surface,
    target: &Surface,
    source_rect: Option<(u32, u32, u32, u32)>,
    target_rect: Option<(u32, u32, u32, u32)>,
) {
    let bytes = source.bpp / 8;
    // Do not reinterpret a different pixel format as our row stride.
    if bytes == 0 || source.bpp != target.bpp {
        return;
    }
    let (source_left, source_top, source_right, source_bottom) =
        source_rect.unwrap_or((0, 0, source.width, source.height));
    let (target_left, target_top, target_right, target_bottom) =
        target_rect.unwrap_or((0, 0, target.width, target.height));
    let width = source_right
        .min(source.width)
        .saturating_sub(source_left)
        .min(target_right.min(target.width).saturating_sub(target_left));
    let height = source_bottom
        .min(source.height)
        .saturating_sub(source_top)
        .min(target_bottom.min(target.height).saturating_sub(target_top));
    if width == 0 || height == 0 {
        return;
    }
    let row_bytes = width as usize * bytes as usize;
    if source_left == 0
        && target_left == 0
        && row_bytes == source.pitch as usize
        && source.pitch == target.pitch
    {
        let from = source.address + source_top * source.pitch;
        let to = target.address + target_top * target.pitch;
        cpu.mem.copy_bytes(from, to, row_bytes * height as usize);
        return;
    }
    for row in 0..height {
        let from =
            source.address + (source_top + row) * source.pitch + source_left * bytes;
        let to = target.address + (target_top + row) * target.pitch + target_left * bytes;
        cpu.mem.copy_bytes(from, to, row_bytes);
    }
}

/// Copies the raw packed pixels of the primary surface into `out`, reusing its allocation.
pub(crate) fn primary_raw_copy(cpu: &Cpu, out: &mut Vec<u8>) -> Option<(u32, u32, u32)> {
    let surface = cpu.ddraw.primary()?;
    if surface.width == 0 || surface.height == 0 {
        return None;
    }
    let bytes = surface.bpp / 8;
    if bytes == 0 {
        return None;
    }
    let row_bytes = (surface.width as usize).checked_mul(bytes as usize)?;
    let total = row_bytes.checked_mul(surface.height as usize)?;
    let needed = (surface.pitch as usize).checked_mul(surface.height as usize)?;
    if surface.pitch as usize >= row_bytes && cpu.mem.is_readable(surface.address, needed) {
        let source = cpu.mem.bytes(surface.address, needed);
        out.clear();
        if surface.pitch as usize == row_bytes {
            out.extend_from_slice(&source[..total]);
        } else {
            out.reserve(total);
            for row in 0..surface.height as usize {
                let start = row * surface.pitch as usize;
                out.extend_from_slice(&source[start..start + row_bytes]);
            }
        }
        return Some((surface.width, surface.height, surface.bpp));
    }
    None
}

/// Converts tightly packed raw primary-surface pixels into RGB24 bytes.
pub(crate) fn raw_to_rgb24(width: u32, height: u32, bpp: u32, raw: &[u8]) -> Vec<u8> {
    let bytes = (bpp / 8) as usize;
    let count = width as usize * height as usize;
    if bytes == 0 || raw.len() < count * bytes {
        return Vec::new();
    }
    let mut picture = Vec::with_capacity(count * 3);
    for chunk in raw[..count * bytes].chunks_exact(bytes) {
        let (red, green, blue) = match bytes {
            2 => {
                let colour = u16::from_le_bytes([chunk[0], chunk[1]]) as u32;
                (
                    ((colour >> 11) & 0x1F) << 3,
                    ((colour >> 5) & 0x3F) << 2,
                    (colour & 0x1F) << 3,
                )
            }
            4 => {
                let colour = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                (
                    (colour >> 16) & 0xFF,
                    (colour >> 8) & 0xFF,
                    colour & 0xFF,
                )
            }
            _ => (chunk[0] as u32, chunk[0] as u32, chunk[0] as u32),
        };
        picture.push(red as u8);
        picture.push(green as u8);
        picture.push(blue as u8);
    }
    picture
}

/// The pixels of the screen: three bytes of colour for every pixel.
pub fn primary_picture(cpu: &Cpu) -> Option<(u32, u32, Vec<u8>)> {
    let surface = cpu.ddraw.primary()?.clone();
    if surface.width == 0 || surface.height == 0 {
        return None;
    }
    let bytes = surface.bpp / 8;
    if bytes == 0 {
        return None;
    }
    let needed = surface.pitch as u64 * surface.height as u64;
    if needed > usize::MAX as u64 || !cpu.mem.is_readable(surface.address, needed as usize) {
        return None;
    }
    let source = cpu.mem.bytes(surface.address, needed as usize);
    let mut picture = Vec::with_capacity((surface.width * surface.height * 3) as usize);
    for row in 0..surface.height {
        let row_start = (row * surface.pitch) as usize;
        for column in 0..surface.width {
            let at = row_start + (column * bytes) as usize;
            let colour = match bytes {
                2 => u16::from_le_bytes([source[at], source[at + 1]]) as u32,
                4 => u32::from_le_bytes([
                    source[at],
                    source[at + 1],
                    source[at + 2],
                    source[at + 3],
                ]),
                _ => source[at] as u32,
            };
            let (red, green, blue) = match bytes {
                2 => (
                    ((colour >> 11) & 0x1F) << 3,
                    ((colour >> 5) & 0x3F) << 2,
                    (colour & 0x1F) << 3,
                ),
                4 => (
                    (colour >> 16) & 0xFF,
                    (colour >> 8) & 0xFF,
                    colour & 0xFF,
                ),
                _ => (colour, colour, colour),
            };
            picture.push(red as u8);
            picture.push(green as u8);
            picture.push(blue as u8);
        }
    }
    Some((surface.width, surface.height, picture))
}

/// How long the picture of the screen is kept before it is written
/// again.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// Writes the picture of the screen, if the last one is old enough.
///
/// The copy of the whole screen is the most expensive work of the runtime
/// and the game draws the world with many blits: the picture is written
/// once per frame, not at every blit.
fn dump_frame(cpu: &mut Cpu) {
    if crate::bench::active() {
        // The bench counts the frames the game draws.
        crate::bench::frame_presented(cpu);
    }
    if let Some(last) = cpu.ddraw.last_dump {
        if last.elapsed() < FRAME_INTERVAL {
            return;
        }
    }
    dump_picture(cpu);
}

/// Writes the picture of the screen now.
///
/// The game gives control back when it has drawn its frame: that is the
/// moment the picture of the screen is whole.
pub(crate) fn dump_picture(cpu: &mut Cpu) {
    if crate::bench::active() {
        // The bench keeps the picture only for the screenshots.
        if cpu
            .ddraw
            .last_dump
            .map_or(true, |last| last.elapsed() >= FRAME_INTERVAL)
        {
            cpu.ddraw.last_dump = Some(Instant::now());
            crate::bench::keep_picture(cpu);
        }
        return;
    }
    cpu.ddraw.last_dump = Some(Instant::now());
    write_picture(cpu);
}

/// Writes the picture of the screen, if the last one is old enough.
///
/// The guest gives control back many times a second: the picture of the
/// screen is written once per frame, not at every yield.
pub(crate) fn dump_picture_if_due(cpu: &mut Cpu) {
    if cpu
        .ddraw
        .last_dump
        .map_or(false, |last| last.elapsed() < FRAME_INTERVAL)
    {
        return;
    }
    dump_picture(cpu);
}

/// Writes the picture of the screen to the file the launcher shows.
///
/// The live picture is written as the raw pixels of the screen (mode 2:
/// RGB565 rows, mode 3: RGB bytes), so the guest only copies it and the
/// launcher expands it for the GPU texture.
fn write_picture(cpu: &mut Cpu) {
    if cpu.ddraw.frame_shm.is_some() {
        let Some(surface) = cpu.ddraw.primary().cloned() else {
            return;
        };
        let bytes = surface.bpp / 8;
        if bytes == 2 {
            let Some(needed) = (surface.pitch as usize).checked_mul(surface.height as usize) else {
                return;
            };
            if !cpu.mem.is_readable(surface.address, needed) {
                return;
            }
            if let Some(shm) = cpu.ddraw.frame_shm.as_mut() {
                let source = cpu.mem.bytes(surface.address, needed);
                shm.write_rgb565_rows(
                    surface.width,
                    surface.height,
                    surface.pitch as usize,
                    source,
                );
            }
            return;
        }
        let Some((width, height, picture)) = primary_picture(cpu) else {
            return;
        };
        if let Some(shm) = cpu.ddraw.frame_shm.as_mut() {
            shm.write_rgb24(width, height, &picture);
        }
        return;
    }
    let Some(path) = cpu.ddraw.frame_path.clone() else {
        return;
    };
    let Some(surface) = cpu.ddraw.primary().cloned() else {
        return;
    };
    let bytes = surface.bpp / 8;
    if bytes == 2 {
        let Some(needed) = (surface.pitch as usize).checked_mul(surface.height as usize) else {
            return;
        };
        if needed as u64 > usize::MAX as u64 || !cpu.mem.is_readable(surface.address, needed) {
            return;
        }
        let source = cpu.mem.bytes(surface.address, needed);
        let row_bytes = surface.width as usize * 2;
        let mut file = Vec::with_capacity(12 + row_bytes * surface.height as usize);
        file.extend_from_slice(&surface.width.to_le_bytes());
        file.extend_from_slice(&surface.height.to_le_bytes());
        file.extend_from_slice(&2u32.to_le_bytes());
        for row in 0..surface.height as usize {
            let start = row * surface.pitch as usize;
            file.extend_from_slice(&source[start..start + row_bytes]);
        }
        let _ = std::fs::write(path, file);
        return;
    }
    let Some((width, height, picture)) = primary_picture(cpu) else {
        return;
    };
    let mut file = Vec::with_capacity(picture.len() + 12);
    file.extend_from_slice(&width.to_le_bytes());
    file.extend_from_slice(&height.to_le_bytes());
    file.extend_from_slice(&3u32.to_le_bytes());
    file.extend_from_slice(&picture);
    let _ = std::fs::write(path, file);
}

/// Builds the table of an object: it points to the functions of the
/// guest that stand for the methods.
pub(crate) fn build_vtable(cpu: &mut Cpu, kind: &str, methods: &[(&str, u32)]) -> u32 {
    let vtable = cpu.mem.alloc((methods.len() * 4) as u32);
    for (slot, _) in methods.iter().enumerate() {
        let name = format!("{kind}:{slot}");
        let address = match crate::symbol(&name) {
            Some(address) => address,
            None => continue,
        };
        cpu.mem.write_u32(vtable + 4 * slot as u32, address);
    }
    vtable
}

/// Takes the frame of the call off the stack: the arguments and the
/// address the game continues at.
pub(crate) fn pop_frame(cpu: &mut Cpu, count: u32) -> (Vec<u32>, u32) {
    let mut args = vec![0u32; count as usize];
    let stack = cpu.r(Reg::Esp);
    for (index, arg) in args.iter_mut().enumerate() {
        *arg = cpu.mem.read_u32(stack + 4 * (index as u32 + 1));
    }
    let continuation = cpu.pop_u32();
    for _ in 0..count {
        cpu.pop_u32();
    }
    (args, continuation)
}

/// Leaves the result of the call in EAX and gives the address back.
pub(crate) fn finish(cpu: &mut Cpu, result: u32, continuation: u32) -> u32 {
    cpu.sr(Reg::Eax, result);
    continuation
}

/// Calls a function of the game, like the ones that list the modes.
pub(crate) fn call_back(cpu: &mut Cpu, function: u32, args: &[u32]) -> bool {
    if function == 0 {
        return true;
    }
    // The address the game comes back to: the runtime knows it.
    const BACK: u32 = 0x7FFF_FF00;
    for arg in args.iter().rev() {
        cpu.push_u32(*arg);
    }
    cpu.push_u32(BACK);
    let back = crate::call_guest(cpu, function);
    back == BACK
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

    /// Makes a surface with the caps the game asks for, and gives back
    /// the object the game got.
    fn create_surface_of(cpu: &mut Cpu, caps: u32) -> u32 {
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

    #[test]
    fn the_change_of_the_mode_leaves_the_stack_of_the_game_where_it_was() {
        // The game pushes six words before the call to SetDisplayMode (the
        // width 800, the height 600, the depth of the pixels 16 and three
        // more) and the address of the return. The runtime has to take
        // exactly those six words: one too many and the game reads
        // rubbish from its stack after the change of the mode.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let stack = 0x0050_0000;
        cpu.sr(Reg::Esp, stack);
        cpu.push_u32(0);
        cpu.push_u32(0);
        cpu.push_u32(16);
        cpu.push_u32(600);
        cpu.push_u32(800);
        cpu.push_u32(0x0040_0000);
        cpu.push_u32(0x0050_1000);
        assert_eq!(set_display_mode(&mut cpu), 0x0050_1000);
        // The stack of the guest is the one it had before the call.
        assert_eq!(cpu.r(Reg::Esp), stack);
        assert_eq!(cpu.ddraw.width, 800);
        assert_eq!(cpu.ddraw.height, 600);
        assert_eq!(cpu.ddraw.bpp, 16);
    }

    #[test]
    fn the_surface_takes_the_mode_of_the_screen_when_the_game_does_not_ask_for_a_size() {
        // The game asks only for the caps of the surface of the screen and
        // leaves the width and the height of the description with what an
        // earlier use left there: the surface takes the mode of the screen,
        // as on Windows, and not the rubbish of the place.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 800;
        cpu.ddraw.height = 600;
        cpu.ddraw.bpp = 16;
        let desc = 0x0041_0000;
        cpu.mem.write_u32(desc, 108);
        cpu.mem.write_u32(desc + 4, 0x1);
        cpu.mem.write_u32(desc + 8, 85000);
        cpu.mem.write_u32(desc + 12, 90000);
        cpu.mem.write_u32(desc + 104, 0x200);
        let out = 0x0041_1000;
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0u32, out, desc, 0x0040_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(create_surface(&mut cpu), 0x0040_0001);
        let surface = surface_of(&cpu, cpu.mem.read_u32(out)).unwrap();
        assert_eq!((surface.width, surface.height), (800, 600));
    }

    #[test]
    fn the_surface_keeps_the_size_the_game_asks_for() {
        // When the flags of the description ask for the width and the
        // height, the surface takes them and not the mode of the screen.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 800;
        cpu.ddraw.height = 600;
        cpu.ddraw.bpp = 16;
        let desc = 0x0041_0000;
        cpu.mem.write_u32(desc, 108);
        cpu.mem.write_u32(desc + 4, 0x1 | 0x2 | 0x4);
        cpu.mem.write_u32(desc + 8, 870);
        cpu.mem.write_u32(desc + 12, 840);
        cpu.mem.write_u32(desc + 104, 0x200);
        let out = 0x0041_1000;
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0u32, out, desc, 0x0040_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(create_surface(&mut cpu), 0x0040_0001);
        let surface = surface_of(&cpu, cpu.mem.read_u32(out)).unwrap();
        assert_eq!((surface.width, surface.height), (840, 870));
    }

    #[test]
    fn the_game_finds_its_methods_in_the_table_of_the_surface() {
        // The game calls the surface by the place of its method in the
        // table: these are the ones it was seen calling.
        assert_eq!(SURFACE_METHODS.len(), 36);
        assert_eq!(SURFACE_METHODS[5], ("Blt", 6));
        assert_eq!(SURFACE_METHODS[7], ("BltFast", 6));
        assert_eq!(SURFACE_METHODS[11], ("Flip", 3));
        assert_eq!(SURFACE_METHODS[12], ("GetAttachedSurface", 3));
        assert_eq!(SURFACE_METHODS[22], ("GetSurfaceDesc", 2));
        assert_eq!(SURFACE_METHODS[24], ("IsLost", 1));
        assert_eq!(SURFACE_METHODS[25], ("Lock", 5));
        assert_eq!(SURFACE_METHODS[27], ("Restore", 1));
        assert_eq!(SURFACE_METHODS[32], ("Unlock", 2));
    }

    #[test]
    fn the_screen_is_the_surface_the_game_asks_with_the_caps_of_the_screen() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        assert_ne!(create_surface_of(&mut cpu, 0x200), 0);
        let surface = cpu.ddraw.surfaces.first().unwrap();
        assert!(surface.primary);
        // The screen has the mode of DirectDraw when the game does not
        // ask for another one.
        assert_eq!((surface.width, surface.height), (640, 480));
    }

    #[test]
    fn the_frame_file_keeps_the_sixteen_bit_pixels() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 2;
        cpu.ddraw.height = 2;
        let primary = create_surface_of(&mut cpu, 0x200);
        let surface = surface_of(&cpu, primary).unwrap();
        cpu.mem.write_u16(surface.address, 0xF800);
        cpu.mem.write_u16(surface.address + 2, 0x07E0);
        cpu.mem.write_u16(surface.address + surface.pitch, 0x001F);
        let path = std::env::temp_dir().join(format!("trivarda-frame-{}.raw", std::process::id()));
        cpu.ddraw.frame_path = Some(path.clone());
        dump_frame(&mut cpu);
        let data = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(&data[0..4], &2u32.to_le_bytes());
        assert_eq!(&data[4..8], &2u32.to_le_bytes());
        assert_eq!(&data[8..12], &2u32.to_le_bytes());
        assert_eq!(&data[12..14], &0xF800u16.to_le_bytes());
        assert_eq!(&data[14..16], &0x07E0u16.to_le_bytes());
        assert_eq!(&data[16..18], &0x001Fu16.to_le_bytes());
        assert_eq!(data.len(), 12 + 8);
    }

    #[test]
    fn the_screen_takes_the_colour_the_game_asks_with_a_blt() {
        // The game clears the screen with a Blt that has no source: the
        // colour is the one in the structure it passes.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        let object = create_surface_of(&mut cpu, 0x200);
        let surface = cpu.ddraw.surfaces.first().unwrap().clone();
        assert!(surface.primary);
        let fx = 0x0041_2000;
        cpu.mem.write_u32(fx, 100);
        cpu.mem.write_u32(fx + 80, 0x1234);
        cpu.sr(Reg::Esp, 0x0050_0000);
        // The six arguments of Blt: the surface, the two rectangles, the
        // source that is not there, the flags and the colour.
        for value in [fx, 0x400, 0, 0, 0, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(blt(&mut cpu), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), S_OK);
        let last = surface.address
            + (surface.height - 1) * surface.pitch
            + (surface.width - 1) * 2;
        assert_eq!(cpu.mem.read_u16(surface.address), 0x1234);
        assert_eq!(cpu.mem.read_u16(last), 0x1234);
    }

    #[test]
    fn the_game_presents_its_picture_with_the_fast_copy() {
        // BltFast puts the part of the source that the rectangle names on
        // the target: the source is the fourth word of the call and the
        // rectangle the fifth, the two before it are zero.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        crate::register_symbol("surface:1", 0x7FFF_0020);
        let screen = create_surface_of(&mut cpu, 0x200);
        let picture = create_surface_of(&mut cpu, 0);
        let drawn = cpu.ddraw.surfaces.last().unwrap().clone();
        cpu.mem.write_u16(drawn.address, 0x1234);
        let rect = 0x0041_5000;
        cpu.mem.write_u32(rect + 8, 4);
        cpu.mem.write_u32(rect + 12, 2);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0x10u32, rect, picture, 0, 0, screen] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 7), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), S_OK);
        let shown = cpu.ddraw.surfaces.first().unwrap().clone();
        assert_eq!(cpu.mem.read_u16(shown.address), 0x1234);
        assert_eq!(cpu.mem.read_u16(shown.address + shown.pitch * 2), 0);
    }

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
    fn the_surface_answers_where_the_object_is_when_the_game_asks_for_its_interface() {
        // The game asks the surface for another interface and reads the
        // answer where it asked for it: with an empty answer it took the
        // object of someone else.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        let object = create_surface_of(&mut cpu, 0x200);
        let out = 0x0041_2000;
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [out, 0x0041_3000, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0005);
        assert_eq!(surface_method(&mut cpu, 0), 0x0040_0005);
        assert_eq!(cpu.r(Reg::Eax), S_OK);
        assert_eq!(cpu.mem.read_u32(out), object);
    }

    #[test]
    fn the_surface_says_where_its_pixels_are() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        let object = create_surface_of(&mut cpu, 0x200);
        let desc = 0x0041_0000;
        cpu.mem.write_u32(desc, 108);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [desc, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0007);
        assert_eq!(surface_method(&mut cpu, 22), 0x0040_0007);
        assert_eq!(cpu.r(Reg::Eax), S_OK);
        let surface = cpu.ddraw.surfaces.first().unwrap();
        assert_eq!(cpu.mem.read_u32(desc), 108);
        assert_eq!(cpu.mem.read_u32(desc + 8), 480);
        assert_eq!(cpu.mem.read_u32(desc + 12), 640);
        assert_eq!(cpu.mem.read_u32(desc + 84), 16);
        assert_eq!(cpu.mem.read_u32(desc + 104), 0x200);
        assert_eq!(cpu.mem.read_u32(desc + 36), surface.address);
    }

    #[test]
    fn fast_copy_honours_the_destination_without_wrapping_scanlines() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 4;
        cpu.ddraw.height = 3;
        let target = create_surface_of(&mut cpu, 0);
        let picture = create_surface_of(&mut cpu, 0);
        let surface = surface_of(&cpu, target).unwrap();
        let drawn = surface_of(&cpu, picture).unwrap();
        cpu.mem.write_u16(drawn.address, 0x2468);
        cpu.mem.write_u16(drawn.address + 2, 0x5555);
        let rect = 0x0041_5000;
        cpu.mem.write_u32(rect + 8, 2);
        cpu.mem.write_u32(rect + 12, 1);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0, rect, picture, 1, 3, target] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(blt_fast(&mut cpu), 0x0040_0001);
        assert_eq!(cpu.mem.read_u16(surface.address), 0);
        assert_eq!(
            cpu.mem.read_u16(surface.address + surface.pitch + 6),
            0x2468
        );
        assert_eq!(cpu.mem.read_u16(surface.address + surface.pitch * 2), 0);
    }

    #[test]
    fn dump_frame_prefers_shared_memory_over_file() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 2;
        cpu.ddraw.height = 2;
        let primary = create_surface_of(&mut cpu, 0x200);
        let surface = surface_of(&cpu, primary).unwrap();
        cpu.mem.write_u16(surface.address, 0xF800);
        cpu.mem.write_u16(surface.address + 2, 0x07E0);
        cpu.mem.write_u16(surface.address + surface.pitch, 0x001F);
        cpu.mem.write_u16(surface.address + surface.pitch + 2, 0xFFFF);
        let name = format!("trivarda-ddraw-shm-{}", std::process::id());
        let reader = crate::frame_shm::FrameShm::create(&name).expect("create shm");
        cpu.ddraw.frame_shm = Some(crate::frame_shm::FrameShm::open(&name).expect("open shm"));
        let path = std::env::temp_dir().join(format!(
            "trivarda-unused-frame-{}.raw",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        cpu.ddraw.frame_path = Some(path.clone());
        dump_frame(&mut cpu);
        assert!(!path.exists(), "shared memory path must skip frame.raw");
        let mut buf = Vec::new();
        let (seq, w, h, mode) = reader.read_copy(0, &mut buf).expect("read shm frame");
        assert!(seq > 0);
        assert_eq!((w, h, mode), (2, 2, crate::frame_shm::MODE_RGB565));
        assert_eq!(&buf[0..2], &0xF800u16.to_le_bytes());
        assert_eq!(&buf[2..4], &0x07E0u16.to_le_bytes());
        assert_eq!(&buf[4..6], &0x001Fu16.to_le_bytes());
        assert_eq!(&buf[6..8], &0xFFFFu16.to_le_bytes());
    }

    #[test]
    fn fill_surface_clears_and_fills_without_overflow() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 4;
        cpu.ddraw.height = 4;
        let object = create_surface_of(&mut cpu, 0x200);
        let surface = surface_of(&cpu, object).unwrap();
        fill_surface(&mut cpu, &surface, None, 0x1234);
        assert_eq!(cpu.mem.read_u16(surface.address), 0x1234);
        assert_eq!(
            cpu.mem.read_u16(surface.address + 3 * surface.pitch + 6),
            0x1234
        );
        fill_surface(&mut cpu, &surface, Some((1, 1, 3, 3)), 0);
        assert_eq!(cpu.mem.read_u16(surface.address), 0x1234);
        assert_eq!(cpu.mem.read_u16(surface.address + surface.pitch + 2), 0);
        assert_eq!(cpu.mem.read_u16(surface.address + 2 * surface.pitch + 4), 0);
        assert_eq!(cpu.mem.read_u16(surface.address + 2 * surface.pitch + 6), 0x1234);
        fill_surface(&mut cpu, &surface, None, 0);
        assert_eq!(cpu.mem.read_u16(surface.address), 0);
        assert_eq!(
            cpu.mem.read_u16(surface.address + 3 * surface.pitch + 6),
            0
        );
    }

    #[test]
    fn color_key_set_get_and_transparent_blt_and_blt_fast() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 4;
        cpu.ddraw.height = 2;
        let dst = create_surface_of(&mut cpu, 0);
        let src = create_surface_of(&mut cpu, 0);
        let dst_s = surface_of(&cpu, dst).unwrap();
        let src_s = surface_of(&cpu, src).unwrap();

        fill_surface(&mut cpu, &dst_s, None, 0x1111);
        cpu.mem.write_u16(src_s.address, 0xF81F);
        cpu.mem.write_u16(src_s.address + 2, 0x2222);

        let key = cpu.mem.alloc(8);
        cpu.mem.write_u32(key, 0xF81F);
        cpu.mem.write_u32(key + 4, 0xF81F);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [key, DDCKEY_SRCBLT, src] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 29), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), S_OK);

        let out_key = cpu.mem.alloc(8);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [out_key, DDCKEY_SRCBLT, src] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 16), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), S_OK);
        assert_eq!(cpu.mem.read_u32(out_key), 0xF81F);

        // Unset dest key returns DDERR_NOCOLORKEY.
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [out_key, DDCKEY_DESTBLT, src] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 16), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), DDERR_NOCOLORKEY);

        // BltFast with DDBLTFAST_SRCCOLORKEY preserves destination where key matches.
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [DDBLTFAST_SRCCOLORKEY, 0, src, 0, 0, dst] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 7), 0x0040_0001);
        assert_eq!(cpu.mem.read_u16(dst_s.address), 0x1111);
        assert_eq!(cpu.mem.read_u16(dst_s.address + 2), 0x2222);

        // Blt with DDBLT_KEYSRCOVERRIDE skips 0x2222 instead of 0xF81F.
        fill_surface(&mut cpu, &dst_s, None, 0x3333);
        let fx = cpu.mem.alloc(100);
        cpu.mem.write_u32(fx, 100);
        cpu.mem.write_u32(fx + 92, 0x2222);
        cpu.mem.write_u32(fx + 96, 0x2222);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [fx, DDBLT_KEYSRCOVERRIDE, 0, src, 0, dst] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 5), 0x0040_0001);
        assert_eq!(cpu.mem.read_u16(dst_s.address), 0xF81F);
        assert_eq!(cpu.mem.read_u16(dst_s.address + 2), 0x3333);
    }


    #[test]
    fn the_colour_key_is_one_word_and_skips_only_that_colour() {
        // The game writes the key of the colour that must not be drawn in
        // four bytes: the word after it belongs to the game. The pixels of
        // that colour are the only ones that are skipped.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 4;
        cpu.ddraw.height = 2;
        let dst = create_surface_of(&mut cpu, 0);
        let src = create_surface_of(&mut cpu, 0);
        let dst_s = surface_of(&cpu, dst).unwrap();
        let src_s = surface_of(&cpu, src).unwrap();

        fill_surface(&mut cpu, &dst_s, None, 0x1111);
        cpu.mem.write_u16(src_s.address, 0xF81F);
        cpu.mem.write_u16(src_s.address + 2, 0x2222);

        let key = cpu.mem.alloc(8);
        cpu.mem.write_u32(key, 0xF81F);
        cpu.mem.write_u32(key + 4, 0x9999);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [key, DDCKEY_SRCBLT, src] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 29), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), S_OK);

        // The key comes back in four bytes, and the four bytes after it
        // are the ones of the game.
        let out_key = cpu.mem.alloc(8);
        cpu.mem.write_u32(out_key + 4, 0xA5A5_A5A5);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [out_key, DDCKEY_SRCBLT, src] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 16), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(out_key), 0xF81F);
        assert_eq!(cpu.mem.read_u32(out_key + 4), 0xA5A5_A5A5);

        // Only the pixels of the key colour are skipped.
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [DDBLTFAST_SRCCOLORKEY, 0, src, 0, 0, dst] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 7), 0x0040_0001);
        assert_eq!(cpu.mem.read_u16(dst_s.address), 0x1111);
        assert_eq!(cpu.mem.read_u16(dst_s.address + 2), 0x2222);
    }

    #[test]
    fn scaled_blt_stretches_source_rect_to_target_rect() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.ddraw.width = 4;
        cpu.ddraw.height = 4;
        let dst = create_surface_of(&mut cpu, 0);
        let src = create_surface_of(&mut cpu, 0);
        let dst_s = surface_of(&cpu, dst).unwrap();
        let src_s = surface_of(&cpu, src).unwrap();
        cpu.mem.write_u16(src_s.address, 0xAAAA);
        cpu.mem.write_u16(src_s.address + 2, 0xBBBB);
        let srect = cpu.mem.alloc(16);
        cpu.mem.write_u32(srect + 8, 2);
        cpu.mem.write_u32(srect + 12, 1);
        let drect = cpu.mem.alloc(16);
        cpu.mem.write_u32(drect + 8, 4);
        cpu.mem.write_u32(drect + 12, 2);

        let fx = cpu.mem.alloc(100);
        cpu.mem.write_u32(fx, 100);
        cpu.mem.write_u32(fx + 8, SRCCOPY);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [fx, DDBLT_ROP, srect, src, drect, dst] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 5), 0x0040_0001);
        assert_eq!(cpu.mem.read_u16(dst_s.address), 0xAAAA);
        assert_eq!(cpu.mem.read_u16(dst_s.address + 2), 0xAAAA);
        assert_eq!(cpu.mem.read_u16(dst_s.address + 4), 0xBBBB);
        assert_eq!(cpu.mem.read_u16(dst_s.address + 6), 0xBBBB);
        assert_eq!(cpu.mem.read_u16(dst_s.address + dst_s.pitch + 4), 0xBBBB);
    }

    #[test]
    fn surface_caps_pixel_format_and_lock_subrect() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let dd = new_object(&mut cpu);
        let primary = create_surface_of(&mut cpu, 0x200);
        let surface = surface_of(&cpu, primary).unwrap();

        let caps = cpu.mem.alloc(4);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [caps, primary] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 14), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(caps), 0x200);

        let pf = cpu.mem.alloc(32);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [pf, primary] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 21), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(pf), 32);
        assert_eq!(cpu.mem.read_u32(pf + 12), 16);
        assert_eq!(cpu.mem.read_u32(pf + 16), 0xF800);

        let rect = cpu.mem.alloc(16);
        cpu.mem.write_u32(rect, 3);
        cpu.mem.write_u32(rect + 4, 2);
        cpu.mem.write_u32(rect + 8, 10);
        cpu.mem.write_u32(rect + 12, 8);
        let desc = cpu.mem.alloc(108);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [0, 0, desc, rect, primary] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(surface_method(&mut cpu, 25), 0x0040_0001);
        assert_eq!(
            cpu.mem.read_u32(desc + 36),
            surface.address + 2 * surface.pitch + 6
        );
        assert_eq!(cpu.mem.read_u32(desc + 12), 7);
        assert_eq!(cpu.mem.read_u32(desc + 8), 6);

        let gdi_out = cpu.mem.alloc(4);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [gdi_out, dd] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dd_method(&mut cpu, 15), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(gdi_out), primary);

        let freq = cpu.mem.alloc(4);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [freq, dd] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dd_method(&mut cpu, 16), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(freq), 60);

        let total = cpu.mem.alloc(4);
        let free = cpu.mem.alloc(4);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [free, total, 0, dd] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dd_method(&mut cpu, 23), 0x0040_0001);
        assert_eq!(cpu.mem.read_u32(total), VIDEO_MEMORY_BYTES);
        assert_eq!(cpu.mem.read_u32(free), VIDEO_MEMORY_BYTES);
    }

}
