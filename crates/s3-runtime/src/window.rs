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
    mouse_buttons: u32,
    /// The mouse moves waiting for DirectInput: (dwOfs, dwData).
    mouse_events: VecDeque<(u32, u32)>,
    /// The keys that are down.
    pub keys: Vec<u32>,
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
            mouse_buttons: 0,
            mouse_events: VecDeque::new(),
            keys: Vec::new(),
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

    /// How many mouse moves wait for DirectInput.
    pub fn mouse_events_waiting(&self) -> usize {
        self.mouse_events.len()
    }

    /// Takes up to `max` mouse moves for DirectInput, or only looks at them.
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

    /// Says a button of the mouse went down or up where the mouse is.
    pub fn button(&mut self, button: u32, down: bool) {
        let (pressed_message, flag) = match button {
            2 => (0x0204, 0x0002), // Right.
            3 => (0x0207, 0x0010), // Middle.
            _ => (0x0201, 0x0001), // Left.
        };
        let message = if down {
            self.mouse_buttons |= flag;
            pressed_message
        } else {
            self.mouse_buttons &= !flag;
            pressed_message + 1
        };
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

/// The file the launcher writes the input of the player into.
fn input_path() -> Option<PathBuf> {
    crate::data_dir().map(|folder| folder.join("input.txt"))
}

/// Reads what the launcher wrote and turns it into messages.
///
/// The file is read from the end of the last time: the launcher writes
/// more lines while the game runs.
pub fn pump(cpu: &mut Cpu) {
    crate::bench::tick(cpu);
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
        let mut parts = line.split_whitespace();
        let Some(kind) = parts.next() else {
            continue;
        };
        let number = |index: usize| -> i32 {
            parts
                .clone()
                .nth(index)
                .and_then(|text| text.parse().ok())
                .unwrap_or(0)
        };
        match kind {
            // The mouse moved.
            "m" => {
                cpu.window.move_mouse(number(0), number(1));
            }
            // A button of the mouse went down or up.
            "d" | "u" => {
                cpu.window.move_mouse(number(1), number(2));
                let button = number(0) as u32;
                cpu.window.button(button, kind == "d");
            }
            // A key went down or up.
            "k" => {
                cpu.window.key_event(number(0) as u32, number(1) != 0);
            }
            // The player wants to leave.
            "q" => {
                cpu.window.close();
            }
            _ => {}
        }
    }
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
