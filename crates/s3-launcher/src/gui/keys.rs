use super::*;

/// The code of a key of Windows, so the game understands it.
fn virtual_key(key: egui::Key) -> Option<u32> {
    use egui::Key::*;
    Some(match key {
        ArrowLeft => 0x25,
        ArrowUp => 0x26,
        ArrowRight => 0x27,
        ArrowDown => 0x28,
        Enter => 0x0D,
        Escape => 0x1B,
        Tab => 0x09,
        Backspace => 0x08,
        Space => 0x20,
        Delete => 0x2E,
        Home => 0x24,
        End => 0x23,
        PageUp => 0x21,
        PageDown => 0x22,
        A => 0x41,
        B => 0x42,
        C => 0x43,
        D => 0x44,
        E => 0x45,
        F => 0x46,
        G => 0x47,
        H => 0x48,
        I => 0x49,
        J => 0x4A,
        K => 0x4B,
        L => 0x4C,
        M => 0x4D,
        N => 0x4E,
        O => 0x4F,
        P => 0x50,
        Q => 0x51,
        R => 0x52,
        S => 0x53,
        T => 0x54,
        U => 0x55,
        V => 0x56,
        W => 0x57,
        X => 0x58,
        Y => 0x59,
        Z => 0x5A,
        Num0 => 0x30,
        Num1 => 0x31,
        Num2 => 0x32,
        Num3 => 0x33,
        Num4 => 0x34,
        Num5 => 0x35,
        Num6 => 0x36,
        Num7 => 0x37,
        Num8 => 0x38,
        Num9 => 0x39,
        Minus => 0xBD,
        Equals => 0xBB,
        Plus => 0xBB,
        Comma => 0xBC,
        Period => 0xBE,
        Slash => 0xBF,
        Questionmark => 0xBF,
        Backslash => 0xDC,
        Pipe => 0xDC,
        Semicolon => 0xBA,
        Colon => 0xBA,
        Quote => 0xDE,
        OpenBracket => 0xDB,
        OpenCurlyBracket => 0xDB,
        CloseBracket => 0xDD,
        CloseCurlyBracket => 0xDD,
        Backtick => 0xC0,
        Exclamationmark => 0x31,
        F1 => 0x70,
        F2 => 0x71,
        F3 => 0x72,
        F4 => 0x73,
        F5 => 0x74,
        F6 => 0x75,
        F7 => 0x76,
        F8 => 0x77,
        F9 => 0x78,
        F10 => 0x79,
        F11 => 0x7A,
        F12 => 0x7B,
        _ => return None,
    })
}

pub(super) fn key_name(key: egui::Key) -> Option<&'static str> {
    use egui::Key::*;
    Some(match key {
        ArrowLeft => "ArrowLeft",
        ArrowUp => "ArrowUp",
        ArrowRight => "ArrowRight",
        ArrowDown => "ArrowDown",
        Enter => "Enter",
        Escape => "Escape",
        Tab => "Tab",
        Backspace => "Backspace",
        Space => "Space",
        Delete => "Delete",
        Home => "Home",
        End => "End",
        PageUp => "PageUp",
        PageDown => "PageDown",
        A => "A", B => "B", C => "C", D => "D", E => "E", F => "F", G => "G",
        H => "H", I => "I", J => "J", K => "K", L => "L", M => "M", N => "N",
        O => "O", P => "P", Q => "Q", R => "R", S => "S", T => "T", U => "U",
        V => "V", W => "W", X => "X", Y => "Y", Z => "Z",
        Num0 => "Num0", Num1 => "Num1", Num2 => "Num2", Num3 => "Num3", Num4 => "Num4",
        Num5 => "Num5", Num6 => "Num6", Num7 => "Num7", Num8 => "Num8", Num9 => "Num9",
        F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6",
        F7 => "F7", F8 => "F8", F9 => "F9", F10 => "F10", F11 => "F11", F12 => "F12",
        _ => return None,
    })
}

fn name_to_vk(name: &str) -> Option<u32> {
    Some(match name {
        "ArrowLeft" => 0x25,
        "ArrowUp" => 0x26,
        "ArrowRight" => 0x27,
        "ArrowDown" => 0x28,
        "Enter" => 0x0D,
        "Escape" => 0x1B,
        "Tab" => 0x09,
        "Backspace" => 0x08,
        "Space" => 0x20,
        "Delete" => 0x2E,
        "Home" => 0x24,
        "End" => 0x23,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "A" => 0x41, "B" => 0x42, "C" => 0x43, "D" => 0x44, "E" => 0x45, "F" => 0x46, "G" => 0x47,
        "H" => 0x48, "I" => 0x49, "J" => 0x4A, "K" => 0x4B, "L" => 0x4C, "M" => 0x4D, "N" => 0x4E,
        "O" => 0x4F, "P" => 0x50, "Q" => 0x51, "R" => 0x52, "S" => 0x53, "T" => 0x54, "U" => 0x55,
        "V" => 0x56, "W" => 0x57, "X" => 0x58, "Y" => 0x59, "Z" => 0x5A,
        "Num0" => 0x30, "Num1" => 0x31, "Num2" => 0x32, "Num3" => 0x33, "Num4" => 0x34,
        "Num5" => 0x35, "Num6" => 0x36, "Num7" => 0x37, "Num8" => 0x38, "Num9" => 0x39,
        "F1" => 0x70, "F2" => 0x71, "F3" => 0x72, "F4" => 0x73, "F5" => 0x74, "F6" => 0x75,
        "F7" => 0x76, "F8" => 0x77, "F9" => 0x78, "F10" => 0x79, "F11" => 0x7A, "F12" => 0x7B,
        "Pause" => 0x13,
        _ => return None,
    })
}

pub(super) fn remap_key(key: egui::Key, controls: &std::collections::BTreeMap<String, String>) -> Option<u32> {
    if let Some(name) = key_name(key) {
        if let Some(mapped) = controls.get(name) {
            return name_to_vk(mapped);
        }
    }
    virtual_key(key)
}

pub(super) const BINDABLE_TARGETS: &[(&str, &str)] = &[
    ("bind_cam_up", "ArrowUp"),
    ("bind_cam_down", "ArrowDown"),
    ("bind_cam_left", "ArrowLeft"),
    ("bind_cam_right", "ArrowRight"),
    ("bind_pause", "Pause"),
    ("bind_menu", "Escape"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::frame::game_rect;

    #[test]
    fn stretch_fills_widescreen_and_remap_key_applies_custom_bindings() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        // The picture of the game of 1999 has no 16:9 of its own: the
        // stretched picture bends its frame, so it keeps its shape and the
        // sides of the window take the colour of the frame of the game.
        let (stretched, scale) = game_rect(screen, (640, 480), "stretch", true);
        assert!((stretched.width() - 1920.0).abs() < 0.01);
        assert!((stretched.height() - 1080.0).abs() < 0.01);
        assert!((scale - 2.25).abs() < 0.01);

        let mut controls = std::collections::BTreeMap::new();
        assert_eq!(remap_key(egui::Key::W, &controls), Some(0x57));
        controls.insert("W".into(), "ArrowUp".into());
        assert_eq!(remap_key(egui::Key::W, &controls), Some(0x26));
        assert_eq!(remap_key(egui::Key::A, &controls), Some(0x41));
    }
}
