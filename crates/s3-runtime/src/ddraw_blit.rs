//! The blits of DirectDraw: the copies of a surface on another one, with
//! or without the colour key.

use super::*;
/// Copies a part of a surface on another one.
///
/// The method takes the rectangle of the destination, the surface of the
/// source and the rectangle of the source.
pub(super) fn blt(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 6);
    let target = surface_of(cpu, args[0]);
    let source = surface_of(cpu, args[2]);
    let flags = args[4];
    let fx = args[5];
    // The game fills the screen from scratch when the screen changes: it
    // has no other surface to copy.
    let fills = source.is_none();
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
            if fills && covers_all(&target, target_rect) {
                // The words of the old screen are gone with it.
                cpu.ddraw.overlay.clear();
            }
            dump_frame(cpu);
        }
    }
    finish(cpu, S_OK, continuation)
}

/// True when the rectangle covers the whole surface.
fn covers_all(target: &Surface, rect: Option<(u32, u32, u32, u32)>) -> bool {
    match rect {
        None => true,
        Some((left, top, right, bottom)) => {
            left == 0 && top == 0 && right >= target.width && bottom >= target.height
        }
    }
}

pub(super) fn resolve_src_key(cpu: &Cpu, source: &Surface, flags: u32, fx: u32) -> Option<u32> {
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
pub(super) fn blt_fast(cpu: &mut Cpu) -> u32 {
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

pub(super) fn get_blt_status(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 2);
    finish(cpu, S_OK, continuation)
}

pub(super) fn get_flip_status(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 2);
    finish(cpu, S_OK, continuation)
}

pub(super) fn is_lost(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, S_OK, continuation)
}

pub(super) fn restore(cpu: &mut Cpu) -> u32 {
    let (_, continuation) = pop_frame(cpu, 1);
    finish(cpu, S_OK, continuation)
}

pub(super) fn get_surface_caps(cpu: &mut Cpu) -> u32 {
    let (args, continuation) = pop_frame(cpu, 2);
    let Some(surface) = surface_of(cpu, args[0]) else {
        return finish(cpu, S_NOT_IMPLEMENTED, continuation);
    };
    if args[1] != 0 {
        cpu.mem.write_u32(args[1], caps_of(&surface));
    }
    finish(cpu, S_OK, continuation)
}

pub(super) fn get_pixel_format(cpu: &mut Cpu) -> u32 {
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

pub(super) fn get_color_key(cpu: &mut Cpu) -> u32 {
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

pub(super) fn set_color_key(cpu: &mut Cpu) -> u32 {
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
pub(super) fn fill_surface(cpu: &mut Cpu, target: &Surface, rect: Option<(u32, u32, u32, u32)>, colour: u32) {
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



#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_screen_drawn_from_scratch_throws_the_words_of_the_old_one_away() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        crate::register_symbol("surface:0", 0x7FFF_0010);
        let object = create_surface_of(&mut cpu, 0x200);
        cpu.ddraw.overlay.push(OverlayText {
            x: 10,
            y: 20,
            height: 12,
            colour: 0x00FF_FFFF,
            text: "Ciao".to_string(),
        });
        let fx = 0x0041_2000;
        cpu.mem.write_u32(fx, 100);
        cpu.mem.write_u32(fx + 80, 0x1234);
        cpu.sr(Reg::Esp, 0x0050_0000);
        for value in [fx, 0x400, 0, 0, 0, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(blt(&mut cpu), 0x0040_0001);
        assert!(
            cpu.ddraw.overlay.is_empty(),
            "the words of the old screen are gone with it"
        );
    }


}
