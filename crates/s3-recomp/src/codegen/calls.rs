//! The calls of the game and the line that stops the thread.

/// The lines of a call of the game.
///
/// The stack of the guest is watched: a function of the game can go
/// on by itself, the way the catch of an exception does, and the
/// frame of the caller is then gone with it: the caller must not go
/// on, and the game goes on where the function it called went.
pub(super) fn call_lines(target: &str, next: u32) -> Vec<String> {
    vec![
        format!("cpu.push_u32(0x{next:08X});"),
        format!("let __back = s3_core::run_from(cpu, {target});"),
        // The function that was called can go on by itself, the way the
        // catch of an exception does: the frame of the caller is then
        // gone with it, and the game goes on where the function it
        // called went.
        format!("if !s3_runtime::call_back(cpu, 0x{next:08X}, __back) {{ return Flow::Redirect; }}"),
    ]
}

/// The line that stops the game where it is, when an exception has been
/// taken and the game goes on somewhere else.
pub(super) const REDIRECT: &str = "if cpu.redirect.is_some() { return Flow::Redirect; }";
