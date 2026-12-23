//! Optional zero-dependency gamepad polling via Windows XInput.
//!
//! Translates controller 0 into guest input commands (`m`, `d`/`u`, `w`, `k`).
//! On non-Windows hosts (or when no XInput DLL / controller is available) the
//! poller stays cleanly idle.

/// Snapshot of controller 0 state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadState {
    pub buttons: u16,
    pub lx: i16,
    pub ly: i16,
}

/// Guest input action produced from a controller state delta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadAction {
    Move(i32, i32),
    MouseButton(usize, bool),
    Wheel(i32),
    Key(u32, bool),
}

const DEADZONE: i32 = 7_849;
const MAX_STICK: f32 = 32_767.0;
const MAX_CURSOR_STEP: f32 = 10.0;

const XINPUT_GAMEPAD_DPAD_UP: u16 = 0x0001;
const XINPUT_GAMEPAD_DPAD_DOWN: u16 = 0x0002;
const XINPUT_GAMEPAD_DPAD_LEFT: u16 = 0x0004;
const XINPUT_GAMEPAD_DPAD_RIGHT: u16 = 0x0008;
const XINPUT_GAMEPAD_START: u16 = 0x0010;
const XINPUT_GAMEPAD_LEFT_SHOULDER: u16 = 0x0100;
const XINPUT_GAMEPAD_RIGHT_SHOULDER: u16 = 0x0200;
const XINPUT_GAMEPAD_A: u16 = 0x1000;
const XINPUT_GAMEPAD_B: u16 = 0x2000;

fn stick_delta(raw: i16) -> f32 {
    let val = raw as i32;
    if val.abs() <= DEADZONE {
        return 0.0;
    }
    let sign = if val < 0 { -1.0 } else { 1.0 };
    let norm = ((val.abs() - DEADZONE) as f32 / (MAX_STICK - DEADZONE as f32)).clamp(0.0, 1.0);
    sign * norm * MAX_CURSOR_STEP
}

/// Translates consecutive controller snapshots into guest mouse/key actions.
pub fn translate_pad(
    prev: PadState,
    curr: PadState,
    cursor: &mut (f32, f32),
    bounds: (usize, usize),
) -> Vec<PadAction> {
    let mut actions = Vec::new();
    if bounds.0 > 0 && bounds.1 > 0 {
        let old_x = cursor.0.round() as i32;
        let old_y = cursor.1.round() as i32;
        let dx = stick_delta(curr.lx);
        let dy = -stick_delta(curr.ly);
        if dx != 0.0 || dy != 0.0 {
            cursor.0 = (cursor.0 + dx).clamp(0.0, (bounds.0 - 1) as f32);
            cursor.1 = (cursor.1 + dy).clamp(0.0, (bounds.1 - 1) as f32);
            let new_x = cursor.0.round() as i32;
            let new_y = cursor.1.round() as i32;
            if new_x != old_x || new_y != old_y {
                actions.push(PadAction::Move(new_x, new_y));
            }
        }
    }

    let changed = prev.buttons ^ curr.buttons;
    for (mask, vk) in [
        (XINPUT_GAMEPAD_DPAD_UP, 0x26u32),
        (XINPUT_GAMEPAD_DPAD_DOWN, 0x28),
        (XINPUT_GAMEPAD_DPAD_LEFT, 0x25),
        (XINPUT_GAMEPAD_DPAD_RIGHT, 0x27),
        (XINPUT_GAMEPAD_START, 0x1B),
    ] {
        if changed & mask != 0 {
            actions.push(PadAction::Key(vk, curr.buttons & mask != 0));
        }
    }
    if changed & XINPUT_GAMEPAD_A != 0 {
        actions.push(PadAction::MouseButton(1, curr.buttons & XINPUT_GAMEPAD_A != 0));
    }
    if changed & XINPUT_GAMEPAD_B != 0 {
        actions.push(PadAction::MouseButton(2, curr.buttons & XINPUT_GAMEPAD_B != 0));
    }
    if (changed & XINPUT_GAMEPAD_LEFT_SHOULDER != 0) && (curr.buttons & XINPUT_GAMEPAD_LEFT_SHOULDER != 0) {
        actions.push(PadAction::Wheel(-120));
    }
    if (changed & XINPUT_GAMEPAD_RIGHT_SHOULDER != 0) && (curr.buttons & XINPUT_GAMEPAD_RIGHT_SHOULDER != 0) {
        actions.push(PadAction::Wheel(120));
    }
    actions
}

/// Polls controller 0 via dynamically loaded XInput on Windows.
pub struct Gamepad {
    pub prev: PadState,
    pub cursor: (f32, f32),
    #[cfg(windows)]
    loaded: Option<Option<XInputGetStateFn>>,
}

#[cfg(windows)]
type XInputGetStateFn = unsafe extern "system" fn(u32, *mut RawXInputState) -> u32;

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct RawXInputGamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct RawXInputState {
    packet_number: u32,
    gamepad: RawXInputGamepad,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut std::ffi::c_void;
    fn GetProcAddress(module: *mut std::ffi::c_void, name: *const u8) -> *mut std::ffi::c_void;
}

impl Default for Gamepad {
    fn default() -> Self {
        Self::new()
    }
}

impl Gamepad {
    pub fn new() -> Self {
        Self {
            prev: PadState::default(),
            cursor: (320.0, 240.0),
            #[cfg(windows)]
            loaded: None,
        }
    }

    pub fn poll(&mut self) -> Option<PadState> {
        #[cfg(windows)]
        {
            let func = match self.loaded {
                Some(entry) => entry?,
                None => {
                    let resolved = load_xinput();
                    self.loaded = Some(resolved);
                    resolved?
                }
            };
            let mut raw = RawXInputState::default();
            if unsafe { func(0, &mut raw) } != 0 {
                return None;
            }
            return Some(PadState {
                buttons: raw.gamepad.buttons,
                lx: raw.gamepad.thumb_lx,
                ly: raw.gamepad.thumb_ly,
            });
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}

#[cfg(windows)]
fn load_xinput() -> Option<XInputGetStateFn> {
    for dll in [b"xinput1_4.dll\0".as_slice(), b"xinput9_1_0.dll\0".as_slice()] {
        let module = unsafe { LoadLibraryA(dll.as_ptr()) };
        if module.is_null() {
            continue;
        }
        let sym = unsafe { GetProcAddress(module, b"XInputGetState\0".as_ptr()) };
        if !sym.is_null() {
            let func: XInputGetStateFn = unsafe { std::mem::transmute(sym) };
            return Some(func);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadzone_ignores_small_stick_drift() {
        let mut cursor = (100.0, 100.0);
        let actions = translate_pad(
            PadState::default(),
            PadState { buttons: 0, lx: 5000, ly: -5000 },
            &mut cursor,
            (640, 480),
        );
        assert!(actions.is_empty());
        assert_eq!(cursor, (100.0, 100.0));
    }

    #[test]
    fn stick_moves_and_clamps_cursor_and_buttons_fire_on_edges() {
        let mut cursor = (636.0, 4.0);
        let curr = PadState {
            buttons: XINPUT_GAMEPAD_A
                | XINPUT_GAMEPAD_B
                | XINPUT_GAMEPAD_DPAD_UP
                | XINPUT_GAMEPAD_START
                | XINPUT_GAMEPAD_LEFT_SHOULDER
                | XINPUT_GAMEPAD_RIGHT_SHOULDER,
            lx: 32_767,
            ly: 32_767,
        };
        let actions = translate_pad(PadState::default(), curr, &mut cursor, (640, 480));
        assert!(actions.contains(&PadAction::Move(639, 0)));
        assert!(actions.contains(&PadAction::MouseButton(1, true)));
        assert!(actions.contains(&PadAction::MouseButton(2, true)));
        assert!(actions.contains(&PadAction::Key(0x26, true)));
        assert!(actions.contains(&PadAction::Key(0x1B, true)));
        assert!(actions.contains(&PadAction::Wheel(-120)));
        assert!(actions.contains(&PadAction::Wheel(120)));

        // Releasing A/B emits up edges without repeating wheel notches.
        let next = translate_pad(curr, PadState::default(), &mut cursor, (640, 480));
        assert!(next.contains(&PadAction::MouseButton(1, false)));
        assert!(next.contains(&PadAction::MouseButton(2, false)));
        assert!(!next.contains(&PadAction::Wheel(-120)));
        assert!(!next.contains(&PadAction::Wheel(120)));
    }
}
