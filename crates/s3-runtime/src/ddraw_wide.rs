//! The wide screen: the size of the screen when the player asks for it.

/// The size of the screen when the player asks for the wide screen.
///
/// The game of 1998 knows three modes and asks for the widest one
/// (1024x768) when the player wants a big screen. The runtime gives it a
/// screen of 16:9 (1280x720) instead: the world of the game is wider and
/// the layout of the game is the one of the wide screen.
pub(super) fn wide_size(asked: &str, width: u32, height: u32) -> (u32, u32) {
    match asked.trim().to_lowercase().as_str() {
        "16:9" | "1280x720" if (width, height) == (1024, 768) => (1280, 720),
        _ => (width, height),
    }
}

/// The size of the screen with the choice of the launcher.
pub(super) fn wide_screen(width: u32, height: u32) -> (u32, u32) {
    wide_size(
        &std::env::var("TRIVARDA_GAME_RESOLUTION").unwrap_or_default(),
        width,
        height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wide_screen_takes_the_place_of_the_widest_mode_of_the_game() {
        assert_eq!(wide_size("16:9", 1024, 768), (1280, 720));
        assert_eq!(wide_size("1280x720", 1024, 768), (1280, 720));
        // The other modes of the game keep their size.
        assert_eq!(wide_size("16:9", 800, 600), (800, 600));
        assert_eq!(wide_size("auto", 1024, 768), (1024, 768));
    }
}
