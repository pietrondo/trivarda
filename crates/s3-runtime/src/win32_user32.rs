//! The windows of the game and the messages that come to them.

use super::*;

pub(super) fn dispatch_user32(cpu: &mut Cpu, dll: &str, name: &str, args: &[u32], stack: u32) -> u32 {
    match (dll, name) {
        // The window of the game.
        ("user32.dll", "RegisterClassA") => register_class(cpu, args[0], false),
        ("user32.dll", "RegisterClassExA") => register_class(cpu, args[0], true),
        ("user32.dll", "CreateWindowExA") => create_window(cpu, args),
        ("user32.dll", "ShowWindow") => show_window(cpu, args[0], args[1]),
        ("user32.dll", "GetDC") => 0x0000_2000,
        ("user32.dll", "BeginPaint") => {
            // The place the game paints in.
            if args[1] != 0 {
                cpu.mem.write_u32(args[1], 0x0000_2000);
                cpu.mem.write_u32(args[1] + 4, 1);
                write_rect(cpu, args[1] + 8, 0, 0, 640, 480);
            }
            0x0000_2000
        }
        ("user32.dll", "PeekMessageA") => peek_message(cpu, args),
        ("user32.dll", "GetMessageA") => get_message(cpu, args),
        ("user32.dll", "TranslateMessage") => translate_message(cpu, args[0]),
        ("user32.dll", "DispatchMessageA") => dispatch_message(cpu, args[0]),
        ("user32.dll", "PostMessageA") => {
            cpu.window.push(window::Message {
                hwnd: args[0],
                message: args[1],
                wparam: args[2],
                lparam: args[3],
            });
            1
        }
        ("user32.dll", "PostThreadMessageA") => {
            // The first argument is the thread the message goes to, then
            // the message and its two details, as in PostMessageA.
            // shortcut: the message goes in the one queue of the game, the
            // one the main thread takes: it is the only thread that reads
            // messages so far, add a queue for every thread when one does.
            cpu.window.push(window::Message {
                hwnd: 0,
                message: args[1],
                wparam: args[2],
                lparam: args[3],
            });
            1
        }
        ("user32.dll", "PostQuitMessage") => {
            for hwnd in cpu.window.window_handles() {
                cpu.window.push(window::Message {
                    hwnd,
                    message: 0x0012,
                    wparam: args[0],
                    lparam: 0,
                });
            }
            0
        }
        ("user32.dll", "SendMessageA") => {
            let wndproc = cpu.window.wndproc(args[0]).unwrap_or(0);
            window::call_wndproc(cpu, wndproc, args[0], args[1], args[2], args[3])
        }
        ("user32.dll", "SendMessageTimeoutA") => {
            let wndproc = cpu.window.wndproc(args[0]).unwrap_or(0);
            window::call_wndproc(cpu, wndproc, args[0], args[1], args[2], args[3])
        }
        ("user32.dll", "GetWindowLongA") => cpu.window.get_long(args[0]),
        ("user32.dll", "SetWindowLongA") => cpu.window.set_long(args[0], args[2]),
        ("user32.dll", "MsgWaitForMultipleObjects") => {
            window::pump(cpu);
            wait_for_multiple_or_message(cpu, args, Some(args[4]))
        }
        ("user32.dll", "GetClientRect") => {
            if args[1] != 0 {
                write_rect(cpu, args[1], 0, 0, cpu.ddraw.width, cpu.ddraw.height);
            }
            1
        }
        ("user32.dll", "GetCursorPos") => {
            if args[0] != 0 {
                cpu.mem.write_u32(args[0], cpu.window.mouse_x as u32);
                cpu.mem.write_u32(args[0] + 4, cpu.window.mouse_y as u32);
            }
            1
        }
        ("user32.dll", "GetMessagePos") => {
            let x = cpu.window.mouse_x as u32;
            let y = cpu.window.mouse_y as u32;
            (y << 16) | (x & 0xffff)
        }
        ("user32.dll", "ClientToScreen") => {
            // The point is the second argument: the first is the window,
            // and it is not a place to read or write.
            // shortcut: the window sits at the corner of the screen, so
            // the point does not move, move it when a window can be moved
            1
        }
        ("user32.dll", "LoadCursorA") | ("user32.dll", "LoadIconA") => 0x0000_3000,
        ("user32.dll", "SetRect") => {
            if args[0] != 0 {
                write_rect(cpu, args[0], args[1], args[2], args[3], args[4]);
            }
            1
        }
        ("user32.dll", "PtInRect") => {
            let rect = args[0];
            // The point comes by value, the two words after the rectangle.
            let x = args[1] as i32;
            let y = args[2] as i32;
            let left = cpu.mem.read_u32(rect) as i32;
            let top = cpu.mem.read_u32(rect + 4) as i32;
            let right = cpu.mem.read_u32(rect + 8) as i32;
            let bottom = cpu.mem.read_u32(rect + 12) as i32;
            u32::from(x >= left && x < right && y >= top && y < bottom)
        }
        ("user32.dll", "IntersectRect") => {
            let result = args[0];
            let one = args[1];
            let two = args[2];
            let left = cpu.mem.read_u32(one).max(cpu.mem.read_u32(two));
            let top = cpu.mem.read_u32(one + 4).max(cpu.mem.read_u32(two + 4));
            let right = cpu.mem.read_u32(one + 8).min(cpu.mem.read_u32(two + 8));
            let bottom = cpu.mem.read_u32(one + 12).min(cpu.mem.read_u32(two + 12));
            if result != 0 {
                write_rect(cpu, result, left, top, right, bottom);
            }
            u32::from(right > left && bottom > top)
        }
        ("user32.dll", "wsprintfA") => {
            // The format of the text of the game: only the letters and
            // the numbers are used. The arguments of the format are
            // on the stack, one after the other, above the two the
            // function always takes.
            let format = cpu.mem.read_cstr(args[1], 256);
            let text = format_text(cpu, &format, stack + 12);
            write_string(cpu, args[0], 1024, &text)
        }
        ("user32.dll", "GetSystemMetrics") => match args[0] {
            0 => cpu.ddraw.width,
            1 => cpu.ddraw.height,
            2 => cpu.ddraw.width,
            3 => cpu.ddraw.height,
            _ => 0,
        },
        ("user32.dll", "DrawTextA") => {
            // The same picture, put in the rectangle the game gives.
            let length = args[2] as i32;
            if args[1] != 0 && args[3] != 0 && length != 0 {
                let bytes = if length < 0 {
                    cstr_bytes(cpu, args[1], 512)
                } else {
                    cpu.mem.read_bytes(args[1], length.min(1024) as usize)
                };
                let text = text_of(bytes);
                let rect = [
                    cpu.mem.read_u32(args[3]) as i32,
                    cpu.mem.read_u32(args[3] + 4) as i32,
                    cpu.mem.read_u32(args[3] + 8) as i32,
                    cpu.mem.read_u32(args[3] + 12) as i32,
                ];
                let flags = args[4];
                if cpu.ddraw.memory_dcs.contains_key(&args[0]) {
                    if let Some((height, updated)) =
                        crate::ddraw::draw_mono_text(cpu, args[0], rect, &text, flags)
                    {
                        if flags & crate::font::DT_CALCRECT != 0 {
                            write_rect(
                                cpu,
                                args[3],
                                updated[0] as u32,
                                updated[1] as u32,
                                updated[2] as u32,
                                updated[3] as u32,
                            );
                        }
                        return height;
                    }
                    crate::ddraw::draw_text(cpu, rect[0], rect[1], menu_label(&text));
                    return 0;
                }
                let (height, updated) =
                    crate::ddraw::draw_text_surface(cpu, rect, menu_label(&text), flags);
                if flags & crate::font::DT_CALCRECT != 0 {
                    write_rect(
                        cpu,
                        args[3],
                        updated[0] as u32,
                        updated[1] as u32,
                        updated[2] as u32,
                        updated[3] as u32,
                    );
                }
                return height;
            }
            0
        }
        _ => win32_gdi32::dispatch_gdi32(cpu, dll, name, args, stack),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wsprintf_leaves_its_arguments_to_the_caller() {
        // wsprintfA is cdecl: the caller takes its arguments off the stack
        // with its own add esp, so the callee must not pop them.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, cpu.mem.stack_top());
        cpu.push_u32(0x4321_ABCD);
        let guard = cpu.r(Reg::Esp);
        let format = cpu.mem.alloc_string("%d");
        let destination = cpu.mem.alloc(64);
        for value in [7u32, format, destination] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_1000);
        assert_eq!(call_import(&mut cpu, "USER32.dll", "wsprintfA"), 0x0040_1000);
        // Only the return address left the stack: the three arguments of
        // the caller are still there.
        assert_eq!(cpu.r(Reg::Esp), guard.wrapping_sub(12));
        assert_eq!(cpu.mem.read_u32(guard.wrapping_sub(12)), destination);
        assert_eq!(cpu.mem.read_cstr(destination, 8), "7");
    }


    #[test]
    fn a_point_of_the_window_is_already_a_point_of_the_screen() {
        // The call comes with the window first and the point second: the
        // point is the one the game wrote, and the window sits at the
        // corner of the screen, so the point stays where it is.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let point = 0x0050_1000;
        cpu.mem.write_u32(point, 400);
        cpu.mem.write_u32(point + 4, 300);
        let answer = dispatch(
            &mut cpu,
            "user32.dll",
            "ClientToScreen",
            &[0x0001_0000, point],
            0x0050_0000,
        );
        assert_eq!(answer, 1);
        assert_eq!(cpu.mem.read_u32(point), 400);
        assert_eq!(cpu.mem.read_u32(point + 4), 300);
    }


    #[test]
    fn the_point_of_p_in_rect_comes_by_value() {
        // PtInRect takes the rectangle and the two words of the point:
        // a pointer in place of the point would read the coordinate.
        assert_eq!(arg_count("user32.dll", "PtInRect"), Some(3));
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let rect = cpu.mem.alloc(16);
        dispatch(&mut cpu, "user32.dll", "SetRect", &[rect, 10, 20, 100, 200], 0);
        let inside = dispatch(&mut cpu, "user32.dll", "PtInRect", &[rect, 10, 20], 0);
        let outside = dispatch(&mut cpu, "user32.dll", "PtInRect", &[rect, 5, 20], 0);
        assert_eq!((inside, outside), (1, 0));
    }


    #[test]
    fn drawtext_on_the_surface_wraps_and_clips_to_its_rectangle() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let width = 80u32;
        let height = 40u32;
        let frame = cpu.mem.alloc(width * height * 2);
        cpu.ddraw.surfaces.push(crate::ddraw::Surface {
            address: frame,
            width,
            height,
            bpp: 16,
            pitch: width * 2,
            primary: true,
            src_blt_key: None,
            dst_blt_key: None,
        });
        cpu.ddraw.dc_surface = Some(0);
        cpu.ddraw.text_color = 0x00FF_FFFF;
        let message = "one two three four five six seven eight nine ten";
        let text = cpu.mem.alloc_string(message);
        let rect = cpu.mem.alloc(16);
        for (index, value) in [10i32, 5, 60, 35].into_iter().enumerate() {
            cpu.mem.write_u32(rect + index as u32 * 4, value as u32);
        }
        let flags = crate::font::DT_WORDBREAK | crate::font::DT_CENTER;
        let drawn = dispatch(
            &mut cpu,
            "user32.dll",
            "DrawTextA",
            &[0x0001_0001, text, message.len() as u32, rect, flags],
            0,
        );
        assert!(drawn > 0);
        let mut inside = false;
        for y in 0..height {
            for x in 0..width {
                let pixel = cpu.mem.read_u16(frame + (y * width + x) * 2);
                let inside_rect = x >= 10 && x < 60 && y >= 5 && y < 35;
                if pixel != 0 {
                    assert!(inside_rect, "ink outside the rectangle at {x},{y}");
                    inside = true;
                }
            }
        }
        assert!(inside, "the text drew no pixel");
    }


}
