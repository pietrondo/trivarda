//! The drawing of the game: the fonts, the pens and the bitmaps.

use super::*;

pub(super) fn dispatch_gdi32(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], _stack: u32) -> u32 {
    match (dll, name) {
        // The drawing of the window.
        ("gdi32.dll", "CreateCompatibleDC") => cpu.ddraw.memory_dc(),
        ("gdi32.dll", "CreateFontIndirectA") => {
            let spec = if args[0] != 0 && cpu.mem.is_readable(args[0], 60) {
                crate::font::Font::from_logfont(&cpu.mem.read_bytes(args[0], 60))
            } else {
                None
            }
            .unwrap_or_default();
            if trace_wanted("gdi32.dll", "CreateFontIndirectA") {
                eprintln!("font indirect {spec:?}");
            }
            cpu.ddraw.new_font(spec)
        }
        ("gdi32.dll", "CreateFontA") => {
            let face = if args[13] != 0 {
                let bytes = cstr_bytes(cpu, args[13], 32);
                crate::font::decode_ansi(&bytes)
            } else {
                String::new()
            };
            let spec = crate::font::Font {
                height: args[0] as i32,
                width: args[1] as i32,
                weight: args[4],
                italic: args[5] != 0,
                underline: args[6] != 0,
                strike_out: args[7] != 0,
                charset: args[8] as u8,
                quality: args[11] as u8,
                face: if face.trim().is_empty() {
                    "Arial".to_string()
                } else {
                    face
                },
            };
            if trace_wanted("gdi32.dll", "CreateFontA") {
                eprintln!("font create {spec:?}");
            }
            cpu.ddraw.new_font(spec)
        }
        ("gdi32.dll", "SelectObject") => {
            if let Some(dc) = cpu.ddraw.memory_dcs.get_mut(&args[0]) {
                if cpu.ddraw.dibs.contains_key(&args[1]) {
                    return dc.bitmap.replace(args[1]).unwrap_or(0x0000_4000);
                }
                if cpu.ddraw.fonts.contains_key(&args[1]) || args[1] == 0x0000_4000 {
                    let selected = if args[1] == 0x0000_4000 {
                        None
                    } else {
                        Some(args[1])
                    };
                    let previous = dc.font;
                    dc.font = selected;
                    return previous.unwrap_or(0x0000_4000);
                }
                return 0x0000_4000;
            }
            // A font selected into a surface or window device context.
            if cpu.ddraw.fonts.contains_key(&args[1]) || args[1] == 0x0000_4000 {
                let selected = if args[1] == 0x0000_4000 {
                    None
                } else {
                    Some(args[1])
                };
                let previous = cpu.ddraw.text_font;
                cpu.ddraw.text_font = selected;
                return previous.unwrap_or(0x0000_4000);
            }
            0x0000_4000
        }
        ("gdi32.dll", "DeleteDC") => {
            cpu.ddraw.memory_dcs.remove(&args[0]);
            1
        }
        ("gdi32.dll", "DeleteObject") => {
            cpu.ddraw.dibs.remove(&args[0]);
            cpu.ddraw.fonts.remove(&args[0]);
            1
        }
        ("gdi32.dll", "GetStockObject")
        | ("gdi32.dll", "CreatePen") | ("gdi32.dll", "CreateRectRgn") => 0x0000_4000,
        ("gdi32.dll", "GetCurrentObject") => {
            if args[1] == 6 {
                if let Some(dc) = cpu.ddraw.memory_dcs.get(&args[0]) {
                    dc.font.unwrap_or(0x0000_4000)
                } else {
                    cpu.ddraw.text_font.unwrap_or(0x0000_4000)
                }
            } else {
                0x0000_4000
            }
        }
        ("gdi32.dll", "GetDeviceCaps") => match args[1] {
            0 => cpu.ddraw.width,
            1 => cpu.ddraw.height,
            8 => cpu.ddraw.width,
            10 => cpu.ddraw.width,
            12 => cpu.ddraw.height,
            14 => cpu.ddraw.width,
            16 => cpu.ddraw.height,
            _ => 0,
        },
        ("gdi32.dll", "GetTextMetricsA") => {
            // The metrics of the selected font, the one the game lays out
            // and centres its text with.
            if args[1] != 0 {
                let font = font_for_dc(cpu, args[0]);
                let metrics = crate::font::metrics(&font);
                for byte in 0..56u32 {
                    cpu.mem.write_u8(args[1] + byte, 0);
                }
                let values = [
                    metrics.height,
                    metrics.ascent,
                    metrics.descent,
                    metrics.internal_leading,
                    metrics.external_leading,
                    metrics.ave_char_width,
                    metrics.max_char_width,
                    metrics.weight,
                    0,
                    96,
                    96,
                ];
                for (index, value) in values.into_iter().enumerate() {
                    cpu.mem.write_u32(args[1] + 4 * index as u32, value);
                }
                cpu.mem.write_u8(args[1] + 44, 32);
                cpu.mem.write_u8(args[1] + 45, 255);
                cpu.mem.write_u8(args[1] + 46, b'?');
                cpu.mem.write_u8(args[1] + 47, b' ');
                cpu.mem.write_u8(args[1] + 48, u8::from(metrics.italic));
                cpu.mem.write_u8(args[1] + 49, u8::from(metrics.underline));
                cpu.mem.write_u8(args[1] + 50, u8::from(metrics.strike_out));
                cpu.mem.write_u8(args[1] + 52, metrics.charset);
            }
            1
        }
        ("gdi32.dll", "GetTextExtentPoint32A") => {
            if args[3] != 0 {
                let count = (args[2] as i32).clamp(0, 1024) as usize;
                let text = if count > 0 && args[1] != 0 {
                    text_of(cpu.mem.read_bytes(args[1], count))
                } else {
                    String::new()
                };
                let font = font_for_dc(cpu, args[0]);
                let (width, height) = crate::font::extent(menu_label(&text), &font);
                cpu.mem.write_u32(args[3], width);
                cpu.mem.write_u32(args[3] + 4, height);
            }
            1
        }
        ("gdi32.dll", "GetTextExtentExPointA") => {
            // The HDC is not a string. The application supplies the byte
            // count and separate outputs for the fit, advances and size.
            let [_, text, count, limit, fit, advances, size] =
                [args[0], args[1], args[2], args[3], args[4], args[5], args[6]];
            let count = count as i32;
            if count < 0
                || !cpu.mem.is_readable(size, 8)
                || (count != 0 && !cpu.mem.is_readable(text, count as usize))
                || (fit != 0 && !cpu.mem.is_readable(fit, 4))
                || (advances != 0
                    && !(count as usize)
                        .checked_mul(4)
                        .is_some_and(|len| cpu.mem.is_readable(advances, len)))
            {
                return 0;
            }
            let limit = if fit == 0 {
                u32::MAX
            } else {
                (limit as i32).max(0) as u32
            };
            let font = font_for_dc(cpu, args[0]);
            let mut prefix = String::new();
            let mut width = 0u32;
            let mut fitted = 0;
            if count > 0 {
                for (index, byte) in cpu.mem.read_bytes(text, count as usize).into_iter().enumerate()
                {
                    prefix.push_str(&crate::font::decode_ansi(&[byte]));
                    width = crate::font::text_width(&prefix, &font);
                    if width <= limit {
                        fitted += 1;
                        if advances != 0 {
                            cpu.mem.write_u32(advances + 4 * index as u32, width);
                        }
                    }
                }
            }
            if fit != 0 {
                cpu.mem.write_u32(fit, fitted);
            }
            cpu.mem.write_u32(size, width);
            cpu.mem.write_u32(size + 4, crate::font::metrics(&font).height);
            1
        }
        ("gdi32.dll", "SetBkMode") => {
            if let Some(dc) = cpu.ddraw.memory_dcs.get_mut(&args[0]) {
                return std::mem::replace(&mut dc.bk_mode, args[1]);
            }
            std::mem::replace(&mut cpu.ddraw.bk_mode, args[1])
        }
        ("gdi32.dll", "SetBkColor") => {
            if let Some(dc) = cpu.ddraw.memory_dcs.get_mut(&args[0]) {
                return std::mem::replace(&mut dc.bk_colour, args[1]);
            }
            std::mem::replace(&mut cpu.ddraw.bk_colour, args[1])
        }
        ("gdi32.dll", "SetTextColor") => {
            if let Some(dc) = cpu.ddraw.memory_dcs.get_mut(&args[0]) {
                return std::mem::replace(&mut dc.colour, args[1]);
            }
            let previous = cpu.ddraw.text_color;
            cpu.ddraw.text_color = args[1];
            previous
        }
        ("gdi32.dll", "TextOutA") => {
            // The text of the game, with the length it gives.
            let length = args[4].min(1024) as usize;
            if args[3] != 0 && length > 0 {
                let text = text_of(cpu.mem.read_bytes(args[3], length));
                crate::ddraw::draw_text(cpu, args[1] as i32, args[2] as i32, menu_label(&text));
            }
            1
        }
        ("gdi32.dll", "CreateDIBSection") => {
            let info = args[1];
            let out = args[3]; // ppvBits; args[4] is the optional mapping handle.
            if out == 0 || !cpu.mem.is_readable(out, 4) {
                cpu.last_error = 87;
                return 0;
            }
            if info == 0 || !cpu.mem.is_readable(info, 40) || args[4] != 0 {
                cpu.mem.write_u32(out, 0);
                cpu.last_error = 87;
                return 0;
            }
            let width = cpu.mem.read_u32(info + 4) as i32;
            let height = (cpu.mem.read_u32(info + 8) as i32).unsigned_abs();
            let bpp = u32::from(cpu.mem.read_u16(info + 14));
            let compression = cpu.mem.read_u32(info + 16);
            let size = (width > 0
                && height > 0
                && cpu.mem.read_u32(info) >= 40
                && cpu.mem.read_u16(info + 12) == 1
                && matches!(bpp, 1 | 4 | 8 | 16 | 24 | 32)
                && (compression == 0 || (compression == 3 && matches!(bpp, 16 | 32))))
            .then(|| (width as u32).checked_mul(bpp))
            .flatten()
            .and_then(|row| row.checked_add(31))
            .and_then(|row| ((row / 32) * 4).checked_mul(height));
            let Some(size) = size else {
                cpu.mem.write_u32(out, 0);
                cpu.last_error = 87;
                return 0;
            };
            if size > cpu.mem.room().saturating_sub(15) {
                cpu.mem.write_u32(out, 0);
                cpu.last_error = 8; // ERROR_NOT_ENOUGH_MEMORY
                return 0;
            }
            let bits = allocate(cpu, size, "CreateDIBSection");
            cpu.mem.write_u32(out, bits);
            let mono = (bpp == 1 && compression == 0 && args[2] == 0 && height != 0)
                .then(|| crate::ddraw::MonoDib {
                    width: width as u32,
                    height,
                    pitch: size / height,
                    top_down: (cpu.mem.read_u32(info + 8) as i32) < 0,
                });
            cpu.ddraw.dibs.insert(bits, mono);
            bits // The runtime uses the allocation address as its synthetic handle.
        }
        _ => win32_ole32::dispatch_ole32(cpu, dll, name, args, _stack),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_metrics_of_a_font_are_written_where_the_game_asked() {
        // GetTextMetricsA(HDC, LPTEXTMETRICA): the first argument is the
        // device, the second is where the game reads the metrics.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let metrics = 0x0050_2000;
        let expected = crate::font::metrics(&crate::font::Font::default());
        assert_eq!(
            dispatch(
                &mut cpu,
                "gdi32.dll",
                "GetTextMetricsA",
                &[0x0001_0001, metrics],
                0x0050_0000
            ),
            1
        );
        assert_eq!(cpu.mem.read_u32(metrics), expected.height);
        assert_eq!(cpu.mem.read_u32(metrics + 4), expected.ascent);
        assert_eq!(cpu.mem.read_u32(metrics + 8), expected.descent);

        // A larger font the game asks for gives larger metrics.
        let logfont = cpu.mem.alloc(60);
        cpu.mem.write_u32(logfont, (-28_i32) as u32);
        cpu.mem.write_u32(logfont + 16, 700);
        let bytes = b"Arial\0";
        for (index, byte) in bytes.iter().enumerate() {
            cpu.mem.write_u8(logfont + 28 + index as u32, *byte);
        }
        let font = dispatch(&mut cpu, "gdi32.dll", "CreateFontIndirectA", &[logfont], 0);
        assert_ne!(font, 0);
        dispatch(&mut cpu, "gdi32.dll", "SelectObject", &[0x0001_0001, font], 0);
        dispatch(&mut cpu, "gdi32.dll", "GetTextMetricsA", &[0x0001_0001, metrics], 0);
        assert!(cpu.mem.read_u32(metrics) > expected.height);
    }


    #[test]
    fn the_extent_of_a_text_is_measured_on_the_text() {
        // GetTextExtentPoint32A(HDC, LPCSTR, int, LPSIZE): the text is the
        // second argument and the size the fourth.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let text = cpu.mem.alloc_string("Hello");
        let size = 0x0050_2100;
        assert_eq!(
            dispatch(
                &mut cpu,
                "gdi32.dll",
                "GetTextExtentPoint32A",
                &[0x0001_0001, text, 5, size],
                0x0050_0000
            ),
            1
        );
        let (width, height) = crate::font::extent("Hello", &crate::font::Font::default());
        assert_eq!(cpu.mem.read_u32(size), width);
        assert_eq!(cpu.mem.read_u32(size + 4), height);
    }


    #[test]
    fn text_extent_ex_uses_the_string_and_separate_output_buffers() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let text = cpu.mem.alloc_string("Wiide");
        let fit = 0x0050_2200;
        let dx = 0x0050_2300;
        let size = 0x0050_2400;
        let font = crate::font::Font::default();
        let limit = crate::font::text_width("Wi", &font);
        cpu.mem.write_u32(dx + 8, 999);
        assert_eq!(
            dispatch(
                &mut cpu,
                "gdi32.dll",
                "GetTextExtentExPointA",
                &[0x0001_0001, text, 3, limit, fit, dx, size],
                0x0050_0000,
            ),
            1
        );
        assert_eq!(cpu.mem.read_u32(fit), 2);
        assert_eq!(cpu.mem.read_u32(dx), crate::font::text_width("W", &font));
        assert_eq!(cpu.mem.read_u32(dx + 4), limit);
        assert_eq!(cpu.mem.read_u32(dx + 8), 999);
        assert_eq!(cpu.mem.read_u32(size), crate::font::text_width("Wii", &font));
        assert_eq!(cpu.mem.read_u32(size + 4), crate::font::metrics(&font).height);

        assert_eq!(
            dispatch(
                &mut cpu,
                "gdi32.dll",
                "GetTextExtentExPointA",
                &[0x0001_0001, text, 2, 0, 0, dx, size],
                0x0050_0000,
            ),
            1
        );
        assert_eq!(cpu.mem.read_u32(dx + 4), limit);
        assert_eq!(cpu.mem.read_u32(size), limit);
    }


    #[test]
    fn drawing_text_takes_the_five_arguments_of_windows() {
        // DrawTextA(HDC, LPCSTR, int, LPRECT, UINT): the game pushes five
        // words, and a sixth would leave its stack shifted.
        assert_eq!(arg_count("user32.dll", "DrawTextA"), Some(5));
    }


    #[test]
    fn the_calls_of_gdi_take_the_arguments_of_windows() {
        // The prototypes of wingdi.h: the game pushes its arguments and
        // the runtime takes them off the stack, so a count of one more
        // moves the stack of the game by four bytes and the return of
        // the function of the game goes to a place that is not code.
        assert_eq!(arg_count("gdi32.dll", "CreatePen"), Some(3));
        assert_eq!(arg_count("gdi32.dll", "LineTo"), Some(3));
        assert_eq!(arg_count("gdi32.dll", "MoveToEx"), Some(4));
        assert_eq!(arg_count("gdi32.dll", "GetTextMetricsA"), Some(2));
        assert_eq!(arg_count("gdi32.dll", "GetTextExtentExPointA"), Some(7));
        assert_eq!(arg_count("gdi32.dll", "TextOutA"), Some(5));
        assert_eq!(arg_count("gdi32.dll", "CreateDIBSection"), Some(6));
    }


    #[test]
    fn dib_section_writes_the_bitmap_pointer_to_the_fourth_argument() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let info = cpu.mem.alloc(48);
        let out = cpu.mem.alloc(4);
        cpu.mem.write_u32(info, 40);
        cpu.mem.write_u32(info + 4, 33);
        cpu.mem.write_u32(info + 8, (-3_i32) as u32);
        cpu.mem.write_u16(info + 12, 1);
        cpu.mem.write_u16(info + 14, 1);
        let original = cpu.mem.read_bytes(info, 48);
        let bitmap = dispatch(&mut cpu, "gdi32.dll", "CreateDIBSection", &[0, info, 0, out, 0, 0], 0);
        let bits = cpu.mem.read_u32(out);
        assert_ne!(bits, 0, "ppvBits must receive writable memory");
        assert_ne!(bitmap, 0);
        assert_eq!(cpu.mem.read_bytes(info, 48), original, "BITMAPINFO is read-only");
        // A 33-pixel monochrome row occupies 8 bytes after DWORD padding.
        assert_eq!(cpu.mem.size_of(bits), Some(24));
        cpu.mem.write_u8(bits + 23, 0x5a);
        assert_eq!(cpu.mem.read_u8(bits + 23), 0x5a);
    }


    #[test]
    fn tutorial_drawtext_writes_selected_top_down_monochrome_dib_and_reports_height() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let info = cpu.mem.alloc(48);
        let out = cpu.mem.alloc(4);
        let rect = cpu.mem.alloc(16);
        let text = cpu.mem.alloc_string("A A");
        cpu.mem.write_u32(info,40);
        cpu.mem.write_u32(info+4,33);
        cpu.mem.write_u32(info+8,(-40_i32) as u32);
        cpu.mem.write_u16(info+12,1);
        cpu.mem.write_u16(info+14,1);
        cpu.mem.write_u32(info+44,0x00ff_ffff);
        for (i,v) in [0,0,8,40].into_iter().enumerate() {
            cpu.mem.write_u32(rect+i as u32*4,v);
        }
        let bitmap=dispatch(&mut cpu,"gdi32.dll","CreateDIBSection",&[0,info,0,out,0,0],0);
        let bits=cpu.mem.read_u32(out);
        let dc=dispatch(&mut cpu,"gdi32.dll","CreateCompatibleDC",&[0],0);
        assert_ne!(bitmap,0);
        assert_ne!(dc,0);
        assert_ne!(dispatch(&mut cpu,"gdi32.dll","SelectObject",&[dc,bitmap],0),0);
        dispatch(&mut cpu,"gdi32.dll","SetTextColor",&[dc,0x00ff_ffff],0);
        let font = crate::font::Font::default();
        let layout = crate::font::layout_in_rect(
            "A A",
            &font,
            [0, 0, 8, 40],
            crate::font::DT_WORDBREAK,
        );
        assert_eq!(layout.lines.len(), 2);
        let height = dispatch(&mut cpu, "user32.dll", "DrawTextA", &[dc, text, 3, rect, 0x10], 0);
        assert_eq!(height, layout.lines_height, "height includes both wrapped lines");
        let mask = cpu.mem.read_bytes(bits, 320);
        let step = (crate::font::metrics(&font).height
            + crate::font::metrics(&font).external_leading)
            .max(1);
        let has_ink = |mut rows: std::ops::Range<u32>| {
            rows.any(|row| {
                let start = (row * 8) as usize;
                mask.get(start..start + 8)
                    .is_some_and(|line| line.iter().any(|b| *b != 0))
            })
        };
        assert!(has_ink(0..step));
        assert!(has_ink(step..step * 2));
        assert!(mask.chunks_exact(8).all(|line| line[1..].iter().all(|b| *b == 0)),
            "RECT clipping and row padding");
        assert!(mask.chunks_exact(8).all(|line| line[5..].iter().all(|b| *b == 0)),
            "DWORD row padding is untouched");
        assert_eq!(dispatch(&mut cpu, "gdi32.dll", "DeleteDC", &[dc], 0), 1);
        assert_eq!(cpu.mem.read_bytes(bits, 320), mask, "deleting DC must not delete selected bitmap");
    }


    #[test]
    fn memory_dc_does_not_redirect_directdraw_textout() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let frame = cpu.mem.alloc(512);
        cpu.ddraw.surfaces.push(crate::ddraw::Surface {
            address: frame, width: 16, height: 16, bpp: 16, pitch: 32, primary: true,
            src_blt_key: None, dst_blt_key: None,
        });
        cpu.ddraw.dc_surface = Some(0);
        let memory_dc = dispatch(&mut cpu, "gdi32.dll", "CreateCompatibleDC", &[0], 0);
        assert_ne!(memory_dc, 0x10001);
        dispatch(&mut cpu, "gdi32.dll", "SetTextColor", &[memory_dc, 0], 0);
        let text = cpu.mem.alloc_string("A");
        assert_eq!(dispatch(&mut cpu, "gdi32.dll", "TextOutA", &[0x10001, 0, 0, text, 1], 0), 1);
        assert!(cpu.mem.read_bytes(frame, 512).into_iter().any(|b| b != 0));
    }


    #[test]
    fn unresolved_or_unsupported_memory_dc_preserves_directdraw_text_fallback() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let frame = cpu.mem.alloc(512);
        cpu.ddraw.surfaces.push(crate::ddraw::Surface {
            address: frame, width: 16, height: 16, bpp: 16, pitch: 32, primary: true,
            src_blt_key: None, dst_blt_key: None,
        });
        cpu.ddraw.dc_surface = Some(0);
        let dc = dispatch(&mut cpu, "gdi32.dll", "CreateCompatibleDC", &[0], 0);
        let text = cpu.mem.alloc_string("A");
        let rect = cpu.mem.alloc(16);
        cpu.mem.write_u32(rect + 8, 16);
        cpu.mem.write_u32(rect + 12, 16);
        let draw = |cpu: &mut Cpu| {
            dispatch(cpu, "user32.dll", "DrawTextA", &[dc, text, 1, rect, 32], 0)
        };
        let new_dib = |cpu: &mut Cpu, bpp: u16| {
            let info = cpu.mem.alloc(48);
            let out = cpu.mem.alloc(4);
            cpu.mem.write_u32(info, 40);
            cpu.mem.write_u32(info + 4, 16);
            cpu.mem.write_u32(info + 8, (-16_i32) as u32);
            cpu.mem.write_u16(info + 12, 1);
            cpu.mem.write_u16(info + 14, bpp);
            dispatch(cpu, "gdi32.dll", "CreateDIBSection", &[0, info, 0, out, 0, 0], 0)
        };
        let reset = |cpu: &mut Cpu| {
            for i in 0..512 { cpu.mem.write_u8(frame + i, 0); }
        };
        assert_eq!(draw(&mut cpu), 0);
        assert!(cpu.mem.read_bytes(frame, 512).into_iter().any(|b| b != 0),
            "memory DC with no bitmap retains old fallback");
        reset(&mut cpu);

        let mono = new_dib(&mut cpu, 1);
        let unsupported = new_dib(&mut cpu, 16);
        dispatch(&mut cpu, "gdi32.dll", "SelectObject", &[dc, mono], 0);
        assert_ne!(draw(&mut cpu), 0);
        let previous_mask = cpu.mem.read_bytes(mono, 64);
        dispatch(&mut cpu, "gdi32.dll", "SelectObject", &[dc, unsupported], 0);
        assert_eq!(draw(&mut cpu), 0);
        assert!(cpu.mem.read_bytes(frame, 512).into_iter().any(|b| b != 0),
            "another DIB must not leave the old mask selected");
        assert_eq!(cpu.mem.read_bytes(mono, 64), previous_mask);
        reset(&mut cpu);

        dispatch(&mut cpu, "gdi32.dll", "SelectObject", &[dc, mono], 0);
        let font = dispatch(&mut cpu, "gdi32.dll", "CreateFontIndirectA", &[0], 0);
        dispatch(&mut cpu, "gdi32.dll", "SelectObject", &[dc, font], 0);
        assert_ne!(draw(&mut cpu), 0, "font selection leaves selected bitmap intact");
        assert_eq!(dispatch(&mut cpu, "gdi32.dll", "DeleteObject", &[mono], 0), 1);
        assert_eq!(draw(&mut cpu), 0);
        assert!(cpu.mem.read_bytes(frame, 512).into_iter().any(|b| b != 0),
            "deleted bitmap must not route writes to old storage");
    }


    #[test]
    fn gdi_flush_reports_success_for_synchronous_drawing() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.last_error = 123;
        let stack = cpu.mem.stack_top() - 0x80;
        cpu.sr(Reg::Esp, stack);
        cpu.push_u32(0x0040_1000);
        assert_eq!(call_import(&mut cpu, "gdi32.dll", "GdiFlush"), 0x0040_1000);
        assert_eq!(cpu.r(Reg::Eax), 1, "synchronous GDI flush must succeed");
        assert_eq!(cpu.r(Reg::Esp), stack);
        assert_eq!(cpu.last_error, 123);
    }


}
