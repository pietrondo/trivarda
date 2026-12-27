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
    cpu.ddraw.width = args[1];
    cpu.ddraw.height = args[2];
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
pub(super) fn unlock(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 2);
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
mod tests {
    use super::*;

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
