//! The windows of the game and the messages that come to them.

use super::*;

#[path = "window_keys.rs"]
mod window_keys;


/// The letters of the game, one byte for each.
pub(super) fn menu_label(text: &str) -> &str {
    static LANGUAGE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let language = LANGUAGE.get_or_init(|| std::env::var("TRIVARDA_GAME_LANGUAGE").unwrap_or_default());
    crate::font::menu_label(text, language)
}

pub(super) fn text_of(bytes: Vec<u8>) -> String {
    crate::font::decode_ansi(&bytes)
}

/// The font selected into a memory device context, or the surface one.
pub(super) fn font_for_dc(cpu: &Cpu, dc: u32) -> crate::font::Font {
    if let Some(memory) = cpu.ddraw.memory_dcs.get(&dc) {
        cpu.ddraw.font_of(memory.font)
    } else {
        cpu.ddraw.font_of(cpu.ddraw.text_font)
    }
}

/// The bytes of a string of the game up to its terminator.
pub(super) fn cstr_bytes(cpu: &Cpu, pointer: u32, max: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    for index in 0..max {
        let byte = cpu.mem.read_u8(pointer + index as u32);
        if byte == 0 {
            break;
        }
        bytes.push(byte);
    }
    bytes
}

/// Writes a rectangle: left, top, right and bottom.
pub(super) fn write_rect(cpu: &mut Cpu, pointer: u32, left: u32, top: u32, right: u32, bottom: u32) {
    if pointer == 0 {
        return;
    }
    cpu.mem.write_u32(pointer, left);
    cpu.mem.write_u32(pointer + 4, top);
    cpu.mem.write_u32(pointer + 8, right);
    cpu.mem.write_u32(pointer + 12, bottom);
}

/// Remembers the procedure of a class of window.
pub(super) fn register_class(cpu: &mut Cpu, pointer: u32, extended: bool) -> u32 {
    if pointer == 0 {
        return 0;
    }
    // The two classes of window have their fields in another place.
    let (procedure, name) = if extended {
        (cpu.mem.read_u32(pointer + 8), cpu.mem.read_u32(pointer + 40))
    } else {
        (cpu.mem.read_u32(pointer + 4), cpu.mem.read_u32(pointer + 36))
    };
    // The name of the class is a pointer: the class of a window is found
    // by it when the game opens one.
    if name == 0 {
        return 0;
    }
    let name = cpu.mem.read_cstr(name, 64);
    cpu.window.register_class(name, procedure);
    1
}

/// Opens the window of the game.
pub(super) fn create_window(cpu: &mut Cpu, args: &[u32]) -> u32 {
    let name = if args[1] > 0x100 {
        cpu.mem.read_cstr(args[1], 64)
    } else {
        String::new()
    };
    let handle = cpu.window.create_window(&name);
    // Windows tells the procedure of the window that the window was made,
    // before the game gets its number back: the procedure of this game
    // keeps its object with the window in those messages.
    let wndproc = cpu.window.wndproc(handle).unwrap_or(0);
    if wndproc != 0 {
        // Windows gives the procedure the description of the window being
        // made: the procedure of CDAUDIO reads its object out of it.
        // The description is a structure with its own fields, not the
        // arguments of the call in the order they came.
        let created = cpu.mem.alloc(60);
        let fields = [
            (0, args[11]),    // lpCreateParams
            (4, args[10]),    // hInstance
            (8, args[9]),     // hMenu
            (12, args[8]),    // hwndParent
            (16, args[7]),    // cy
            (20, args[6]),    // cx
            (24, args[5]),    // y
            (28, args[4]),    // x
            (32, args[1]),    // lpszClass
            (36, 0),          // hIcon
            (40, 0),          // hCursor
            (44, 0),          // hbrBackground
            (48, args[2]),    // lpszWindowName
            (52, args[3]),    // dwStyle
            (56, args[0]),    // dwExStyle
        ];
        for (offset, value) in fields {
            cpu.mem.write_u32(created + offset, value);
        }
        for message in [0x0081, 0x0001] {
            window::call_wndproc(cpu, wndproc, handle, message, 0, created);
        }
    }
    handle
}

/// Shows a window of the game: the messages of Windows, the ones a
/// window gets when it comes on the screen and takes the focus.
pub(super) fn show_window(cpu: &mut Cpu, handle: u32, command: u32) -> u32 {
    if command == 0 {
        // SW_HIDE: the window goes away.
        return 0;
    }
    let wndproc = cpu.window.wndproc(handle).unwrap_or(0);
    if wndproc != 0 {
        for (message, wparam, lparam) in [
            (0x0018, 1, 0),           // WM_SHOWWINDOW
            (0x001C, 1, 0),           // WM_ACTIVATEAPP, the application is active
            (0x0086, 1, 0xFFFF_FFFF), // WM_NCACTIVATE, without repainting
            (0x0006, 1, 0),           // WM_ACTIVATE, the window is active
            (0x0007, 0, 0),           // WM_SETFOCUS
        ] {
            window::call_wndproc(cpu, wndproc, handle, message, wparam, lparam);
        }
    }
    0
}

/// Takes the message at the head of the queue, if there is one.
pub(super) fn peek_message(cpu: &mut Cpu, args: &[u32]) -> u32 {
    window::pump(cpu);
    let Some(message) = cpu.window.peek() else {
        return 0;
    };
    write_message(cpu, args[0], message);
    if args[4] == 1 {
        // The game takes the message away.
        cpu.window.take();
    }
    1
}

/// Waits for a message of the game.
pub(super) fn get_message(cpu: &mut Cpu, args: &[u32]) -> u32 {
    window::pump(cpu);
    if let Some(message) = cpu.window.take() {
        write_message(cpu, args[0], message);
        return if message.message == 0x0012 { 0 } else { 1 };
    }
    // No message is waiting: the thread stops here, and the next one goes
    // on until a message arrives.
    cpu.yielded = true;
    cpu.waiting = Some(crate::threads::Wait::Message { pointer: args[0] });
    0
}

/// Waits for one handle of the game: an event or the end of a thread.
pub(super) fn wait_for_single(cpu: &mut Cpu, handle: u32, ms: u32) -> u32 {
    if cpu.threads.is_event(handle) {
        if cpu.threads.take(handle, cpu.thread_id) {
            return 0;
        }
        if ms == 0 {
            return 0x0000_0102;
        }
        let deadline =
            (ms != 0xffff_ffff).then(|| Instant::now() + Duration::from_millis(ms as u64));
        cpu.yielded = true;
        cpu.waiting = Some(crate::threads::Wait::Event { handle, deadline });
        0
    } else if cpu.threads.is_thread(handle) {
        if cpu.threads.thread_finished(handle) {
            return 0;
        }
        if ms == 0 {
            return 0x0000_0102;
        }
        // shortcut: the wait for the end of a thread has no time limit;
        // a thread that never ends keeps this one waiting for good.
        cpu.yielded = true;
        cpu.waiting = Some(crate::threads::Wait::Thread { handle });
        0
    } else {
        // A handle of Windows the game has not made through the runtime.
        0x0000_0102
    }
}

/// Waits for some handles of the game.
pub(super) fn wait_for_multiple(cpu: &mut Cpu, args: &[u32]) -> u32 {
    wait_for_multiple_or_message(cpu, args, None)
}

/// The USER32 variant treats matching input as an extra waitable object.
/// It does not dequeue the message: the game retrieves it separately.
pub(super) fn wait_for_multiple_or_message(cpu: &mut Cpu, args: &[u32], wake_mask: Option<u32>) -> u32 {
    let count = args[0] as usize;
    let all = args[2] != 0;
    let ms = args[3];
    let invalid = if wake_mask.is_some() { u32::MAX } else { 0x0000_0102 };
    let max = if wake_mask.is_some() { 63 } else { 64 };
    if count > max || (count == 0 && wake_mask.is_none()) {
        return invalid;
    }
    let mut handles = Vec::with_capacity(count);
    for index in 0..count {
        let handle = cpu.mem.read_u32(args[1] + 4 * index as u32);
        if !cpu.threads.is_event(handle) && !cpu.threads.is_thread(handle) {
            if wake_mask.is_some() {
                cpu.last_error = 6; // ERROR_INVALID_HANDLE.
            }
            return invalid;
        }
        handles.push(handle);
    }
    let thread = cpu.thread_id;
    if let Some(value) = crate::threads::ready_multiple(cpu, &handles, all, wake_mask, thread) {
        return value;
    }
    if ms == 0 {
        return 0x0000_0102;
    }
    let deadline = (ms != u32::MAX).then(|| Instant::now() + Duration::from_millis(ms as u64));
    cpu.yielded = true;
    cpu.waiting = Some(crate::threads::Wait::Multiple {
        handles,
        all,
        deadline,
        wake_mask,
    });
    0
}

/// Writes a message in the place the game gave.
pub(crate) fn write_message(cpu: &mut Cpu, pointer: u32, message: window::Message) {
    if pointer == 0 {
        return;
    }
    cpu.mem.write_u32(pointer, message.hwnd);
    cpu.mem.write_u32(pointer + 4, message.message);
    cpu.mem.write_u32(pointer + 8, message.wparam);
    cpu.mem.write_u32(pointer + 12, message.lparam);
    cpu.mem.write_u32(pointer + 16, tick_count());
    cpu.mem.write_u32(pointer + 20, cpu.window.mouse_x as u32);
    cpu.mem.write_u32(pointer + 24, cpu.window.mouse_y as u32);
}

/// Turns a key message into the character message Windows posts for it.
pub(super) fn translate_message(cpu: &mut Cpu, pointer: u32) -> u32 {
    if pointer == 0 {
        return 0;
    }
    let hwnd = cpu.mem.read_u32(pointer);
    let message = cpu.mem.read_u32(pointer + 4);
    if message != 0x0100 && message != 0x0104 {
        return 0;
    }
    let code = cpu.mem.read_u32(pointer + 8);
    let Some(ch) = window_keys::key_char(code, cpu.window.shift_down()) else {
        return 0;
    };
    cpu.window.push(window::Message {
        hwnd,
        message: 0x0102,
        wparam: ch,
        lparam: 1,
    });
    1
}

/// Gives a message to the procedure of the window.
pub(super) fn dispatch_message(cpu: &mut Cpu, pointer: u32) -> u32 {
    if pointer == 0 {
        return 0;
    }
    let hwnd = cpu.mem.read_u32(pointer);
    let message = cpu.mem.read_u32(pointer + 4);
    let wparam = cpu.mem.read_u32(pointer + 8);
    let lparam = cpu.mem.read_u32(pointer + 12);
    let wndproc = cpu.window.wndproc(hwnd).unwrap_or(0);
    window::call_wndproc(cpu, wndproc, hwnd, message, wparam, lparam)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msg_wait_pops_all_five_arguments_and_prefers_a_ready_event() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, cpu.mem.stack_top());
        cpu.push_u32(0x4321_ABCD);
        let guard = cpu.r(Reg::Esp);
        let handle = cpu.threads.new_event(false, true);
        let handles = cpu.mem.alloc(4);
        cpu.mem.write_u32(handles, handle);
        cpu.window.push(window::Message { hwnd: 0, message: 0x0204, wparam: 2, lparam: 0 });
        for value in [0x0004, u32::MAX, 0, handles, 1, 0x0040_1000] {
            cpu.push_u32(value);
        }

        assert_eq!(call_import(&mut cpu, "user32.dll", "MsgWaitForMultipleObjects"), 0x0040_1000);
        assert_eq!(cpu.r(Reg::Esp), guard);
        assert_eq!(cpu.mem.read_u32(guard), 0x4321_ABCD);
        assert_eq!(cpu.r(Reg::Eax), 0);
        assert!(!cpu.threads.ready(handle, cpu.thread_id));
        assert_eq!(cpu.window.waiting(), 1);
        assert_eq!(dispatch(&mut cpu, "user32.dll", "MsgWaitForMultipleObjects", &[1, handles, 0, u32::MAX, 0x0004], 0), 1);
        assert_eq!(cpu.window.waiting(), 1);
    }


    /// The procedure of the window of the test.
    const WNDPROC: u32 = 0x0050_4000;

    /// What the procedure of the window saw: the window, the message and
    /// the two details.
    static SAW: std::sync::Mutex<Vec<(u32, u32, u32, u32)>> = std::sync::Mutex::new(Vec::new());

    /// Stands for the procedure of the window of the game.
    fn fake_wndproc(cpu: &mut Cpu, start: u32) -> u32 {
        if start != WNDPROC {
            return 0;
        }
        let stack = cpu.r(Reg::Esp);
        let seen = (
            cpu.mem.read_u32(stack + 4),
            cpu.mem.read_u32(stack + 8),
            cpu.mem.read_u32(stack + 12),
            cpu.mem.read_u32(stack + 16),
        );
        SAW.lock().unwrap().push(seen);
        cpu.sr(Reg::Eax, 1);
        0x7FFF_FF00
    }

    #[test]
    fn translate_message_posts_the_typed_character() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let hwnd = cpu.window.create_window("S3");
        let msg = cpu.mem.alloc(32);
        cpu.mem.write_u32(msg, hwnd);
        cpu.mem.write_u32(msg + 4, 0x0100);
        cpu.mem.write_u32(msg + 8, 0x41);
        assert_eq!(
            dispatch(&mut cpu, "user32.dll", "TranslateMessage", &[msg], 0x0050_0000),
            1
        );
        let posted = cpu.window.take().expect("WM_CHAR");
        assert_eq!((posted.hwnd, posted.message, posted.wparam), (hwnd, 0x0102, b'a' as u32));

        cpu.window.key_event(0x10, true);
        while cpu.window.take().is_some() {}
        assert_eq!(
            dispatch(&mut cpu, "user32.dll", "TranslateMessage", &[msg], 0x0050_0000),
            1
        );
        assert_eq!(cpu.window.take().expect("shifted WM_CHAR").wparam, b'A' as u32);

        cpu.window.key_event(0x10, false);
        while cpu.window.take().is_some() {}
        cpu.mem.write_u32(msg + 8, 0x31);
        assert_eq!(
            dispatch(&mut cpu, "user32.dll", "TranslateMessage", &[msg], 0x0050_0000),
            1
        );
        assert_eq!(cpu.window.take().expect("digit WM_CHAR").wparam, b'1' as u32);

        cpu.mem.write_u32(msg + 8, 0x70);
        assert_eq!(
            dispatch(&mut cpu, "user32.dll", "TranslateMessage", &[msg], 0x0050_0000),
            0
        );
    }

    #[test]
    fn the_window_tells_its_procedure_that_it_was_made() {
        // Windows tells the procedure of a window that the window was made,
        // before the game gets its number: the procedure of this game is
        // where it keeps its object with the window.
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_wndproc);
        SAW.lock().unwrap().clear();
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        // The class of the test: its procedure and the pointer to its name.
        let class = cpu.mem.alloc_string("S3");
        let wndclass = cpu.mem.alloc(40);
        cpu.mem.write_u32(wndclass + 4, WNDPROC);
        cpu.mem.write_u32(wndclass + 36, class);
        assert_eq!(
            dispatch(&mut cpu, "user32.dll", "RegisterClassA", &[wndclass], 0x0050_0000),
            1
        );
        // The window of the test, of that class, with its own parameter.
        let name = cpu.mem.alloc_string("S3");
        let args = [0u32, name, 0, 0, 0, 0, 640, 480, 0, 0, 0, 0x0042_0000];
        let handle = dispatch(&mut cpu, "user32.dll", "CreateWindowExA", &args, 0x0050_0000);
        assert_ne!(handle, 0);
        assert_eq!(cpu.window.wndproc(handle), Some(WNDPROC));
        let saw = SAW.lock().unwrap().clone();
        assert_eq!(saw.len(), 2);
        assert_eq!((saw[0].0, saw[0].1), (handle, 0x0081));
        assert_eq!((saw[1].0, saw[1].1), (handle, 0x0001));
        // Both messages carry the description of the window: its parameter
        // is the one CreateWindowExA was given.
        let created = saw[0].3;
        assert_ne!(created, 0);
        assert_eq!(saw[1].3, created);
        assert_eq!(cpu.mem.read_u32(created), 0x0042_0000);
        assert_eq!(cpu.mem.read_u32(created + 20), 640);
    }


    #[test]
    fn the_window_tells_its_procedure_that_it_is_on_the_screen() {
        // Showing a window is not only a flag: Windows tells the procedure
        // that the window is on the screen and that it has the focus.
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_wndproc);
        SAW.lock().unwrap().clear();
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let class = cpu.mem.alloc_string("S3");
        let wndclass = cpu.mem.alloc(40);
        cpu.mem.write_u32(wndclass + 4, WNDPROC);
        cpu.mem.write_u32(wndclass + 36, class);
        assert_eq!(
            dispatch(&mut cpu, "user32.dll", "RegisterClassA", &[wndclass], 0x0050_0000),
            1
        );
        let name = cpu.mem.alloc_string("S3");
        let args = [0u32, name, 0, 0, 0, 0, 640, 480, 0, 0, 0, 0];
        let handle = dispatch(&mut cpu, "user32.dll", "CreateWindowExA", &args, 0x0050_0000);
        SAW.lock().unwrap().clear();
        // SW_SHOW: the window comes on the screen.
        assert_eq!(
            dispatch(&mut cpu, "user32.dll", "ShowWindow", &[handle, 5], 0x0050_0000),
            0
        );
        let saw = SAW.lock().unwrap().clone();
        let seen: Vec<u32> = saw.iter().map(|(_, message, _, _)| *message).collect();
        assert_eq!(seen, vec![0x0018, 0x001C, 0x0086, 0x0006, 0x0007]);
        assert!(saw.iter().all(|(window, _, _, _)| *window == handle));
        // WM_ACTIVATEAPP: the application is active, the game turns its
        // drawing on.
        let active = saw.iter().find(|(_, message, _, _)| *message == 0x001C).unwrap();
        assert_eq!(active.2, 1);
    }


}
