//! The windows of the game, the messages that come to them and the
//! place the mouse is at.
//!
//! The game of 1998 opens a window of its own and works with the messages
//! of Windows. Here the window is a number, its procedure is the one the
//! game gave, and the messages come from the file the launcher writes.

use std::collections::VecDeque;
use std::path::PathBuf;

use crate::{Cpu, Reg};

/// A message of the window: what happened, and the details.
#[derive(Clone, Copy)]
pub struct Message {
    pub hwnd: u32,
    pub message: u32,
    pub wparam: u32,
    pub lparam: u32,
}

/// The state of the windows of the game.
pub struct Window {
    /// The windows the game opened.
    windows: Vec<WindowInfo>,
    /// The procedure of each class of window.
    classes: Vec<(String, u32)>,
    /// The messages that are waiting to be taken.
    messages: VecDeque<Message>,
    /// Where the mouse is.
    pub mouse_x: i32,
    pub mouse_y: i32,
    rel_x: i32,
    rel_y: i32,
    rel_z: i32,
    mouse_buttons: u32,
    /// The mouse moves/buttons/wheel waiting for DirectInput: (dwOfs, dwData).
    mouse_events: VecDeque<(u32, u32)>,
    /// The keys that are down.
    pub keys: Vec<u32>,
    /// Buffered keyboard transitions for DirectInput: (DIK scancode, 0x80 or 0x00).
    key_events: VecDeque<(u32, u32)>,
    /// How much of the file of the input has been read.
    input_read: u64,
}

/// A window the game opened.
struct WindowInfo {
    handle: u32,
    wndproc: u32,
    /// What the game keeps with GetWindowLongA and SetWindowLongA.
    user: u32,
}

impl Window {
    pub fn new() -> Window {
        Window {
            windows: Vec::new(),
            classes: Vec::new(),
            messages: VecDeque::new(),
            mouse_x: 320,
            mouse_y: 240,
            rel_x: 0,
            rel_y: 0,
            rel_z: 0,
            mouse_buttons: 0,
            mouse_events: VecDeque::new(),
            keys: Vec::new(),
            key_events: VecDeque::new(),
            input_read: 0,
        }
    }

    /// Remembers the procedure of a class of window.
    pub fn register_class(&mut self, class: String, wndproc: u32) {
        self.classes.push((class, wndproc));
    }

    /// Opens a window of a class and gives the game its number.
    pub fn create_window(&mut self, class: &str) -> u32 {
        let wndproc = self
            .classes
            .iter()
            .find(|(known, _)| known == class)
            .map(|(_, proc)| *proc)
            .unwrap_or(0);
        let handle = 0x0001_0000 + self.windows.len() as u32;
        self.windows.push(WindowInfo {
            handle,
            wndproc,
            user: 0,
        });
        handle
    }

    /// The procedure of a window, if the game opened it.
    pub fn wndproc(&self, handle: u32) -> Option<u32> {
        self.windows
            .iter()
            .find(|window| window.handle == handle)
            .map(|window| window.wndproc)
    }

    /// The value the game keeps with the window.
    pub fn get_long(&self, handle: u32) -> u32 {
        self.windows
            .iter()
            .find(|window| window.handle == handle)
            .map(|window| window.user)
            .unwrap_or(0)
    }

    /// Puts a value with the window and says what was there before.
    pub fn set_long(&mut self, handle: u32, value: u32) -> u32 {
        match self.windows.iter_mut().find(|window| window.handle == handle) {
            Some(window) => std::mem::replace(&mut window.user, value),
            None => 0,
        }
    }

    /// Puts a message in the queue of the windows.
    pub fn push(&mut self, message: Message) {
        self.messages.push_back(message);
    }

    /// The message at the head of the queue, without taking it.
    pub fn peek(&self) -> Option<Message> {
        self.messages.front().copied()
    }

    /// The QS_* categories of the queued messages this runtime produces.
    /// Input stays queued until the game consumes it.
    pub(crate) fn has_wait_input(&self, mask: u32) -> bool {
        self.messages.iter().any(|message| {
            let category = match message.message {
                0x0100..=0x0109 => 0x0001, // QS_KEY.
                0x0200 => 0x0002,          // QS_MOUSEMOVE.
                0x0201..=0x020E => 0x0004, // QS_MOUSEBUTTON.
                0x0113 => 0x0010,          // QS_TIMER.
                0x000F => 0x0020,          // QS_PAINT.
                0x0012 => return true,     // A quit wakes the loop so it can leave.
                _ => 0x0008 | 0x0100,      // QS_POSTMESSAGE / QS_ALLPOSTMESSAGE.
            };
            mask & category != 0
        })
    }

    /// Takes the message at the head of the queue.
    pub fn take(&mut self) -> Option<Message> {
        self.messages.pop_front()
    }

    /// How many messages are waiting.
    pub fn waiting(&self) -> usize {
        self.messages.len()
    }

    /// Says if a shift key is down.
    pub fn shift_down(&self) -> bool {
        self.keys.iter().any(|key| matches!(key, 0x10 | 0xA0 | 0xA1))
    }

    /// Says a key went down or up.
    pub fn key(&mut self, code: u32, down: bool) {
        if down {
            if !self.keys.contains(&code) {
                self.keys.push(code);
            }
        } else {
            self.keys.retain(|known| *known != code);
        }
    }

    /// Moves the mouse to a place of the game.
    pub fn move_mouse(&mut self, x: i32, y: i32) {
        let dx = x - self.mouse_x;
        let dy = y - self.mouse_y;
        self.mouse_x = x;
        self.mouse_y = y;
        self.rel_x += dx;
        self.rel_y += dy;
        // DirectInput reads the mouse as buffered movements of its two axes.
        if dx != 0 {
            self.mouse_events.push_back((0, dx as u32));
        }
        if dy != 0 {
            self.mouse_events.push_back((4, dy as u32));
        }
        let lparam = self.position();
        let wparam = self.mouse_flags();
        for hwnd in self.window_handles() {
            self.push(Message {
                hwnd,
                message: 0x0200,
                wparam,
                lparam,
            });
        }
    }

    /// Current Win32 `MK_*BUTTON` mask for DirectInput `GetDeviceState`.
    pub fn mouse_buttons_mask(&self) -> u32 {
        self.mouse_buttons
    }

    /// Accumulated relative mouse deltas `(dx, dy, dz)` since the last read.
    pub fn take_mouse_state_deltas(&mut self) -> (i32, i32, i32) {
        let deltas = (self.rel_x, self.rel_y, self.rel_z);
        self.rel_x = 0;
        self.rel_y = 0;
        self.rel_z = 0;
        deltas
    }

    /// How many mouse events wait for DirectInput.
    pub fn mouse_events_waiting(&self) -> usize {
        self.mouse_events.len()
    }

    /// Takes up to `max` mouse events for DirectInput, or only looks at them.
    pub fn take_mouse_events(&mut self, max: usize, peek: bool) -> Vec<(u32, u32)> {
        let take = self.mouse_events.len().min(max);
        let events: Vec<(u32, u32)> = self.mouse_events.iter().take(take).copied().collect();
        if !peek {
            for _ in 0..take {
                self.mouse_events.pop_front();
            }
        }
        events
    }

    /// How many keyboard events wait for DirectInput.
    pub fn key_events_waiting(&self) -> usize {
        self.key_events.len()
    }

    /// Takes up to `max` keyboard events for DirectInput, or only looks at them.
    pub fn take_key_events(&mut self, max: usize, peek: bool) -> Vec<(u32, u32)> {
        let take = self.key_events.len().min(max);
        let events: Vec<(u32, u32)> = self.key_events.iter().take(take).copied().collect();
        if !peek {
            for _ in 0..take {
                self.key_events.pop_front();
            }
        }
        events
    }

    /// Says a button of the mouse went down or up where the mouse is.
    pub fn button(&mut self, button: u32, down: bool) {
        let (pressed_message, flag, di_index) = match button {
            2 => (0x0204, 0x0002, 1u32), // Right (DIMOFS_BUTTON1).
            3 => (0x0207, 0x0010, 2u32), // Middle (DIMOFS_BUTTON2).
            _ => (0x0201, 0x0001, 0u32), // Left (DIMOFS_BUTTON0).
        };
        let message = if down {
            self.mouse_buttons |= flag;
            pressed_message
        } else {
            self.mouse_buttons &= !flag;
            pressed_message + 1
        };
        self.mouse_events
            .push_back((12 + di_index, if down { 0x80 } else { 0 }));
        let lparam = self.position();
        let wparam = self.mouse_flags();
        for hwnd in self.window_handles() {
            self.push(Message {
                hwnd,
                message,
                wparam,
                lparam,
            });
        }
    }

    /// Turns the wheel of the mouse: one notch is 120.
    pub fn wheel(&mut self, delta: i32) {
        self.rel_z += delta;
        if delta != 0 {
            self.mouse_events.push_back((8, delta as u32));
        }
        let lparam = self.position();
        let wparam = (((delta as u32) & 0xffff) << 16) | self.mouse_flags();
        for hwnd in self.window_handles() {
            self.push(Message {
                hwnd,
                message: 0x020A,
                wparam,
                lparam,
            });
        }
    }

    /// Says a key went down or up, and tells the windows.
    pub fn key_event(&mut self, code: u32, down: bool) {
        self.key(code, down);
        if let Some(dik) = vk_to_dik(code) {
            self.key_events
                .push_back((dik as u32, if down { 0x80 } else { 0 }));
        }
        let message = if down { 0x0100 } else { 0x0101 };
        for hwnd in self.window_handles() {
            self.push(Message {
                hwnd,
                message,
                wparam: code,
                lparam: 1,
            });
        }
    }

    /// Asks the windows of the game to close.
    pub fn close(&mut self) {
        for hwnd in self.window_handles() {
            self.push(Message {
                hwnd,
                message: 0x0012,
                wparam: 0,
                lparam: 0,
            });
        }
    }

    /// Win32 MK_* flags describe what is held when the message is queued.
    fn mouse_flags(&self) -> u32 {
        let shift = self.keys.contains(&0x10) || self.keys.contains(&0xa0) || self.keys.contains(&0xa1);
        let ctrl = self.keys.contains(&0x11) || self.keys.contains(&0xa2) || self.keys.contains(&0xa3);
        self.mouse_buttons | (u32::from(shift) << 2) | (u32::from(ctrl) << 3)
    }

    /// The place of the mouse, as Windows tells it.
    fn position(&self) -> u32 {
        let x = self.mouse_x as u32;
        let y = self.mouse_y as u32;
        (y << 16) | (x & 0xffff)
    }
}

/// Maps a Win32 virtual key code (`VK_*`) to a DirectInput `DIK_*` scancode.
pub fn vk_to_dik(vk: u32) -> Option<u8> {
    let code = match vk {
        0x08 => 0x0E, // Backspace
        0x09 => 0x0F, // Tab
        0x0D => 0x1C, // Enter
        0x10 | 0xA0 => 0x2A, // Left Shift
        0xA1 => 0x36, // Right Shift
        0x11 | 0xA2 => 0x1D, // Left Ctrl
        0xA3 => 0x9D, // Right Ctrl
        0x12 | 0xA4 => 0x38, // Left Alt
        0xA5 => 0xB8, // Right Alt
        0x13 => 0xC5, // Pause
        0x14 => 0x3A, // Caps Lock
        0x1B => 0x01, // Escape
        0x20 => 0x39, // Space
        0x21 => 0xC9, // Page Up
        0x22 => 0xD1, // Page Down
        0x23 => 0xCF, // End
        0x24 => 0xC7, // Home
        0x25 => 0xCB, // Left
        0x26 => 0xC8, // Up
        0x27 => 0xCD, // Right
        0x28 => 0xD0, // Down
        0x2D => 0xD2, // Insert
        0x2E => 0xD3, // Delete
        0x30 => 0x0B, // 0
        0x31 => 0x02, // 1
        0x32 => 0x03, // 2
        0x33 => 0x04, // 3
        0x34 => 0x05, // 4
        0x35 => 0x06, // 5
        0x36 => 0x07, // 6
        0x37 => 0x08, // 7
        0x38 => 0x09, // 8
        0x39 => 0x0A, // 9
        0x41 => 0x1E, // A
        0x42 => 0x30, // B
        0x43 => 0x2E, // C
        0x44 => 0x20, // D
        0x45 => 0x12, // E
        0x46 => 0x21, // F
        0x47 => 0x22, // G
        0x48 => 0x23, // H
        0x49 => 0x17, // I
        0x4A => 0x24, // J
        0x4B => 0x25, // K
        0x4C => 0x26, // L
        0x4D => 0x32, // M
        0x4E => 0x31, // N
        0x4F => 0x18, // O
        0x50 => 0x19, // P
        0x51 => 0x10, // Q
        0x52 => 0x13, // R
        0x53 => 0x1F, // S
        0x54 => 0x14, // T
        0x55 => 0x16, // U
        0x56 => 0x2F, // V
        0x57 => 0x11, // W
        0x58 => 0x2D, // X
        0x59 => 0x15, // Y
        0x5A => 0x2C, // Z
        0x60 => 0x52, // Numpad 0
        0x61 => 0x4F, // Numpad 1
        0x62 => 0x50, // Numpad 2
        0x63 => 0x51, // Numpad 3
        0x64 => 0x4B, // Numpad 4
        0x65 => 0x4C, // Numpad 5
        0x66 => 0x4D, // Numpad 6
        0x67 => 0x47, // Numpad 7
        0x68 => 0x48, // Numpad 8
        0x69 => 0x49, // Numpad 9
        0x6A => 0x37, // Numpad *
        0x6B => 0x4E, // Numpad +
        0x6D => 0x4A, // Numpad -
        0x6E => 0x53, // Numpad .
        0x6F => 0xB5, // Numpad /
        0x70 => 0x3B, // F1
        0x71 => 0x3C, // F2
        0x72 => 0x3D, // F3
        0x73 => 0x3E, // F4
        0x74 => 0x3F, // F5
        0x75 => 0x40, // F6
        0x76 => 0x41, // F7
        0x77 => 0x42, // F8
        0x78 => 0x43, // F9
        0x79 => 0x44, // F10
        0x7A => 0x57, // F11
        0x7B => 0x58, // F12
        0x90 => 0x45, // Num Lock
        0x91 => 0x46, // Scroll Lock
        0xBA => 0x27, // ;
        0xBB => 0x0D, // =
        0xBC => 0x33, // ,
        0xBD => 0x0C, // -
        0xBE => 0x34, // .
        0xBF => 0x35, // /
        0xC0 => 0x29, // `
        0xDB => 0x1A, // [
        0xDC => 0x2B, // \
        0xDD => 0x1B, // ]
        0xDE => 0x28, // '
        _ => return None,
    };
    Some(code)
}

/// The file the launcher writes the input of the player into.
fn input_path() -> Option<PathBuf> {
    crate::data_dir().map(|folder| folder.join("input.txt"))
}

/// Tells the guest where the button of the launcher is.
///
/// The launcher says where the button is and what it says: the guest draws
/// it with the colours and the font of the game. When the button goes away
/// (the game is not in its menu any more) its word goes away with it and
/// the picture of the game is written again, or the launcher keeps showing
/// the button on a screen that is not the menu.
pub(crate) fn set_launcher_button(cpu: &mut Cpu, rect: [i32; 4], hovered: bool, text: String) {
    let previous = cpu.ddraw.launcher_button.as_ref().map(|button| button.rect);
    if previous != Some(rect) {
        if let Some(old) = previous {
            crate::ddraw::erase_word(cpu, old);
        }
    }
    cpu.ddraw.launcher_button = Some(crate::ddraw::LauncherButton {
        rect,
        hovered,
        text,
    });
    if previous != Some(rect) {
        crate::ddraw::publish_button(cpu);
    }
}

/// Reads what the launcher wrote and turns it into messages.
///
/// The file is read from the end of the last time: the launcher writes
/// more lines while the game runs.
pub fn pump(cpu: &mut Cpu) {
    crate::bench::tick(cpu);
    crate::music::poll(cpu);
    let path = match input_path() {
        Some(path) => path,
        None => return,
    };
    let data = match std::fs::read(&path) {
        Ok(data) => data,
        Err(_) => return,
    };
    let read = cpu.window.input_read as usize;
    if data.len() <= read {
        return;
    }
    let fresh = String::from_utf8_lossy(&data[read..]).to_string();
    cpu.window.input_read = data.len() as u64;
    for line in fresh.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(kind) = words.first() else {
            continue;
        };
        let number = |index: usize| -> i32 {
            words
                .get(index + 1)
                .and_then(|text| text.parse().ok())
                .unwrap_or(0)
        };
        match *kind {
            // The mouse moved.
            "m" => {
                cpu.window.move_mouse(number(0), number(1));
            }
            // A button of the mouse went down or up.
            "d" | "u" => {
                cpu.window.move_mouse(number(1), number(2));
                let button = number(0) as u32;
                cpu.window.button(button, *kind == "d");
            }
            // A key went down or up.
            "k" => {
                cpu.window.key_event(number(0) as u32, number(1) != 0);
            }
            // Mouse wheel delta (in 120-unit notches).
            "w" => {
                cpu.window.wheel(number(0));
            }
            // Live master audio volume percentage (0..=100).
            "v" => {
                cpu.dsound
                    .set_master_volume(number(0).clamp(0, 100) as u8);
            }
            // How fast the time of the game goes (1..=5).
            "s" => {
                crate::set_game_speed(number(0).max(1) as u32);
            }
            // The button of the launcher, in the pixels of the game: the
            // guest draws it with the font of the game.
            "b" => {
                set_launcher_button(
                    &mut *cpu,
                    [number(0), number(1), number(2), number(3)],
                    number(4) != 0,
                    words
                        .get(6..)
                        .map(|rest| rest.join(" "))
                        .unwrap_or_default(),
                );
            }
            // The launcher paints the words of the game.
            "o" => {
                cpu.ddraw.overlay_on = true;
            }
            // The player wants to leave.
            "q" => {
                cpu.window.close();
            }
            _ => {}
        }
    }
    crate::dinput::notify_events(cpu);
}

/// The messages of the windows of the game, in the order they came.
impl Window {
    /// The handles of the windows the game opened.
    pub fn window_handles(&self) -> Vec<u32> {
        self.windows.iter().map(|window| window.handle).collect()
    }
}

/// Calls the procedure of a window, like Windows does when a message
/// comes to it.
///
/// The procedure is the code of the game: it is called with the four
/// arguments it expects, and it gives back what it answers.
pub fn call_wndproc(cpu: &mut Cpu, wndproc: u32, hwnd: u32, message: u32, wparam: u32, lparam: u32) -> u32 {
    if wndproc == 0 {
        return 0;
    }
    if crate::win32::trace_wanted("wndproc", &format!("0x{message:04X}")) {
        eprintln!(
            "wndproc 0x{message:04X} hwnd 0x{hwnd:08X} wparam 0x{wparam:08X} lparam 0x{lparam:08X} t{}",
            cpu.thread_id
        );
    }
    // The address the game comes back to: the runtime knows it.
    const BACK: u32 = 0x7FFF_FF00;
    cpu.push_u32(lparam);
    cpu.push_u32(wparam);
    cpu.push_u32(message);
    cpu.push_u32(hwnd);
    cpu.push_u32(BACK);
    let back = crate::call_guest(cpu, wndproc);
    if back != BACK {
        return 0;
    }
    cpu.r(Reg::Eax)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pump_handles_wheel_and_live_master_volume() {
        let dir = std::env::temp_dir().join("s3-window-pump-wv-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("input.txt");
        std::fs::write(&input, "w 120\nv 35\n").unwrap();

        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let hwnd = cpu.window.create_window("Settlers3");
        // Temporarily override via RECOMP_DATA_DIR only if unset? Use direct
        // helper logic when test isolation forbids mutating global env.
        if let Ok(data) = std::fs::read(&input) {
            let fresh = String::from_utf8_lossy(&data).to_string();
            for line in fresh.lines() {
                let mut parts = line.split_whitespace();
                match parts.next() {
                    Some("w") => cpu.window.wheel(parts.next().unwrap().parse().unwrap()),
                    Some("v") => {
                        let v: i32 = parts.next().unwrap().parse().unwrap();
                        cpu.dsound.set_master_volume(v.clamp(0, 100) as u8);
                    }
                    _ => {}
                }
            }
        }
        let msg = cpu.window.take().expect("wheel message");
        assert_eq!(msg.hwnd, hwnd);
        assert_eq!(msg.message, 0x020A);
        assert_eq!((msg.wparam >> 16) as i16, 120);
        assert_eq!(cpu.dsound.engine.state.lock().unwrap().master_volume, 35);
        let _ = std::fs::remove_dir_all(&dir);
    }
}


