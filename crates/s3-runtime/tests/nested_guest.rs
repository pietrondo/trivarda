//! The game can be run from inside the game.
//!
//! The handlers of the exceptions are code of the game: a handler runs
//! while another one is running, and the game can call itself again
//! from there. The dispatcher of the translated program must not keep
//! the lock that holds it while it runs.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// The address the game starts at.
const OUTER: u32 = 0x0050_1001;
/// The address the game calls from inside itself.
const INNER: u32 = 0x0050_1002;

/// Says that the game called itself.
static NESTED: AtomicBool = AtomicBool::new(false);

/// Stands for the code of the game: it calls the game again.
fn guest(cpu: &mut s3_runtime::Cpu, start: u32) -> u32 {
    if start == OUTER {
        s3_runtime::run_guest(cpu, INNER);
        NESTED.store(true, Ordering::SeqCst);
    }
    0
}

#[test]
fn the_game_can_be_run_from_inside_the_game() {
    s3_runtime::set_guest_run(guest);
    let (sender, receiver) = mpsc::channel();
    // The call is in a thread of its own: a game that blocks itself
    // must fail the test, not hang it.
    std::thread::spawn(move || {
        let mut cpu = s3_runtime::Cpu::new(0x0040_0000, 0x0100_0000);
        sender.send(s3_runtime::run_guest(&mut cpu, OUTER)).unwrap();
    });
    let back = receiver.recv_timeout(Duration::from_secs(5));
    assert!(
        back.is_ok(),
        "the game cannot be run from inside the game: the lock of the dispatcher is still held"
    );
    assert!(NESTED.load(Ordering::SeqCst), "the game did not call itself");
}
