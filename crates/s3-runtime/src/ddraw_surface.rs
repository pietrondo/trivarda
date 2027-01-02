//! The surfaces of DirectDraw: the ones the game makes and the ones it
//! draws on.

use super::*;
/// Creates a surface: the screen itself or a place to draw in.
pub(super) fn create_surface(cpu: &mut Cpu) -> u32 {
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
            "surface create desc {desc:#x} flags {flags:#x} asked {asked_width}x{asked_height} got {width}x{height} bpp {bpp} pitch {pitch} bytes {bytes} caps {caps:#x} primary {primary}"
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
pub(super) fn enum_display_modes(cpu: &mut Cpu) -> u32 {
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
pub(super) fn modes() -> Vec<(u32, u32, u32, u32)> {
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
pub(super) fn write_desc(cpu: &mut Cpu, desc: u32, width: u32, height: u32, bpp: u32, pitch: u32, caps: u32) {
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
pub(super) fn masks(bpp: u32) -> (u32, u32, u32) {
    match bpp {
        16 => (0xF800, 0x07E0, 0x001F),
        32 => (0x00FF_0000, 0x0000_FF00, 0x0000_00FF),
        _ => (0, 0, 0),
    }
}

/// The caps of a surface: the screen has its own.
pub(super) fn caps_of(surface: &Surface) -> u32 {
    if surface.primary {
        // DDSCAPS_PRIMARYSURFACE.
        0x200
    } else {
        0
    }
}

/// The capabilities of the screen.
pub(super) fn get_caps(cpu: &mut Cpu) -> u32 {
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
pub(super) fn get_display_mode(cpu: &mut Cpu) -> u32 {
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

fn native_wide_enabled() -> bool {
    crate::env_flag("TRIVARDA_NATIVE_WIDE")
}

/// Optional switchable 1280x720 layout layered on Mode 3 (1024x768) so
/// all 453 reads of DAT_00730F08 keep valid table indices.
fn apply_native_wide(cpu: &mut Cpu, width: u32, height: u32) -> (u32, u32) {
    apply_native_wide_with(cpu, width, height, native_wide_enabled())
}

/// The wide layout of a mode 3 request, when the switch is on.
fn apply_native_wide_with(
    cpu: &mut Cpu,
    width: u32,
    height: u32,
    enabled: bool,
) -> (u32, u32) {
    if !enabled || width != 1024 || height != 768 {
        return (width, height);
    }
    const MODE_INDEX: u32 = 0x0073_0F08;
    const SCREEN_W: u32 = 0x0073_0F0C;
    const SCREEN_H: u32 = 0x0073_0F10;
    const WORLD_W: u32 = 0x0073_0F18;
    const WORLD_H: u32 = 0x0073_0F1C;
    const WORLD_BOTTOM: u32 = 0x0073_0F20;
    const PANEL_W: u32 = 0x0073_0F24;
    if cpu.mem.is_readable(MODE_INDEX, 28)
        && cpu.mem.read_u32(MODE_INDEX) == 3
        && cpu.mem.read_u32(SCREEN_W) == 1024
    {
        cpu.mem.write_u32(SCREEN_W, 1280);
        cpu.mem.write_u32(SCREEN_H, 720);
        // The tile cache of the game is 130 columns by 130 rows and the
        // visible rows are ((WORLD_W + 23) >> 4) + 10; a world wider than
        // 1048 writes row 130 into the next heap block (the sound buffer
        // object) and crashes the tutorial at 0x005C1FCF. A 1048 world
        // width is the largest safe one; widen the side panel to 232 so
        // the world still fills 1280 (232 + 1048).
        cpu.mem.write_u32(PANEL_W, 232);
        cpu.mem.write_u32(WORLD_W, 1048);
        cpu.mem.write_u32(WORLD_H, 720);
        // The right edge of the centred box of the game (mode 3 keeps a
        // box 370 pixels wide: 2 * 697 - 1024): keep it centred on 1280.
        cpu.mem.write_u32(WORLD_BOTTOM, (1280 + 370) / 2);
        return (1280, 720);
    }
    (width, height)
}

/// The mode the game asks for.
pub(super) fn set_display_mode(cpu: &mut Cpu) -> u32 {
    // The game pushes six words before the call (the object, the width,
    // the height, the depth of the pixels and two more) and reads the
    // width, the height and the depth from the second, the third and the
    // fourth word.
    let (args, continuation) = pop_frame(cpu, 6);
    if crate::win32::trace_wanted("surface", "displaymode") {
        eprintln!(
            "display mode {}x{} bpp {}",
            args[1], args[2], args[3]
        );
    }
    let (width, height) = apply_native_wide(cpu, args[1], args[2]);
    cpu.ddraw.width = width;
    cpu.ddraw.height = height;
    cpu.ddraw.bpp = args[3];
    // The surface of the screen is made again, with the new mode.
    cpu.ddraw.surfaces.retain(|surface| !surface.primary);
    cpu.ddraw.primary_object = None;
    finish(cpu, S_OK, continuation)
}

pub(super) fn get_gdi_surface(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem
            .write_u32(args[1], cpu.ddraw.primary_object.unwrap_or(0));
    }
    finish(cpu, S_OK, continuation)
}

pub(super) fn get_monitor_frequency(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 60);
    }
    finish(cpu, S_OK, continuation)
}

pub(super) fn get_scan_line(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 0);
    }
    finish(cpu, S_OK, continuation)
}

pub(super) fn get_vertical_blank_status(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], 1);
    }
    finish(cpu, S_OK, continuation)
}

pub(super) fn wait_for_vertical_blank(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 3);
    finish(cpu, S_OK, continuation)
}

pub(super) fn get_available_vid_mem(cpu: &mut Cpu) -> u32 {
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
pub(super) fn set_cooperative_level(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 3);
    finish(cpu, S_OK, continuation)
}

/// The screen goes back to the mode of the desktop.
pub(super) fn restore_display_mode(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, S_OK, continuation)
}

/// Gives the game the place to draw.
///
/// The method fills the structure of the surface the game passes as its
/// third argument, and puts the place of the pixels in it.
pub(super) fn lock(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 5);
    let surface = match surface_of(cpu, args[0]) {
        Some(surface) => surface,
        None => return finish(cpu, S_NOT_IMPLEMENTED, continuation),
    };
    let rect = read_rect(cpu, args[1]);
    let mut address = surface.address;
    let mut width = surface.width;
    let mut height = surface.height;
    // The place the guest is given to write in: the whole surface when
    // it does not name one.
    let mut place = (0u32, 0u32, surface.width, surface.height);
    if let Some((left, top, right, bottom)) = rect {
        let clamped_left = left.min(surface.width);
        let clamped_top = top.min(surface.height);
        let clamped_right = right.min(surface.width).max(clamped_left);
        let clamped_bottom = bottom.min(surface.height).max(clamped_top);
        let bytes = surface.bpp / 8;
        address = surface.address + clamped_top * surface.pitch + clamped_left * bytes;
        width = clamped_right - clamped_left;
        height = clamped_bottom - clamped_top;
        place = (clamped_left, clamped_top, clamped_right, clamped_bottom);
    }
    if crate::win32::trace_wanted("surface", "lock") {
        eprintln!(
            "lock surface {} {}x{} place {place:?} primary {}",
            surface.address, surface.width, surface.height, surface.primary
        );
    }
    // The guest writes in the place it locks: the words that were on
    // those pixels are gone with them, when the guest lets the place go.
    cpu.ddraw.locked = Some((surface.address, place.0, place.1, place.2, place.3));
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
///
/// The game has written in the place it locked: the words that were on
/// those pixels are gone with them. Only the words of the screen matter:
/// the launcher paints them, and the words of the other surfaces come
/// back with the copy of their surface on the screen.
pub(super) fn unlock(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 2);
    if let Some((address, left, top, right, bottom)) = cpu.ddraw.locked.take() {
        if let Some(surface) = cpu
            .ddraw
            .surfaces
            .iter()
            .find(|surface| surface.address == address)
            .cloned()
        {
            if surface.primary {
                erase_words(cpu, &surface, Some((left, top, right, bottom)));
            }
        }
    }
    finish(cpu, S_OK, continuation)
}

/// Puts the picture of one surface on the screen.
///
/// Without another surface to flip to, the picture goes to the screen
/// itself.
pub(super) fn flip(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 3);
    let source = surface_of(cpu, args[0]);
    let target = match args[1] {
        0 => cpu.ddraw.surfaces.iter().find(|s| s.primary).cloned(),
        other => surface_of(cpu, other),
    };
    if let (Some(source), Some(target)) = (source, target) {
        if source.address != target.address {
            copy_surface(cpu, &source, &target, None, None);
            carry_words(cpu, &source, &target, None, None);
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

#[cfg(test)]
#[path = "ddraw_surface/tests.rs"]
mod tests;
