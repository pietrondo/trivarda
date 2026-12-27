//! The functions the game can ask for at run time, and the way the
//! runtime calls into the translated program.

use super::*;
use std::sync::Mutex;
/// The functions the game can ask for at run time, by name.
///
/// The translated program registers them when it starts: the game asks
/// for them with GetProcAddress, and the answer is the address of a
/// function of the guest.
static SYMBOLS: Mutex<Vec<(String, u32)>> = Mutex::new(Vec::new());

/// Says that a function of the guest stands for a name.
pub fn register_symbol(name: &str, address: u32) {
    SYMBOLS.lock().unwrap().push((name.to_string(), address));
}

/// The address of the function that stands for a name.
pub fn symbol(name: &str) -> Option<u32> {
    SYMBOLS
        .lock()
        .unwrap()
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, address)| *address)
}

/// Runs the code of the game from an address.
///
/// The translated program says where its dispatcher is, when it starts.
type GuestRun = fn(&mut Cpu, u32) -> u32;
static GUEST_RUN: Mutex<Option<GuestRun>> = Mutex::new(None);

/// The dispatcher of the game is one for the whole program: the tests
/// that give it one go one at a time.
#[cfg(test)]
pub(crate) static GUEST_RUN_LOCK: Mutex<()> = Mutex::new(());

/// Says where the dispatcher of the translated program is.
pub fn set_guest_run(dispatcher: GuestRun) {
    *GUEST_RUN.lock().unwrap() = Some(dispatcher);
}

/// Calls a procedure of the game for the runtime: the thread keeps its
/// turn until the procedure comes back. The runtime waits for the answer
/// with its own frames open, so no other thread may take the processor.
pub fn call_guest(cpu: &mut Cpu, start: u32) -> u32 {
    cpu.held += 1;
    let back = run_guest(cpu, start);
    cpu.held -= 1;
    back
}

/// Runs the code of the game from an address, until it returns.
pub fn run_guest(cpu: &mut Cpu, start: u32) -> u32 {
    // The lock is let go before the game runs: a handler of the game
    // runs while another one is running, and the game can call itself
    // again from there.
    let dispatcher = match *GUEST_RUN.lock().unwrap() {
        Some(dispatcher) => dispatcher,
        None => return 0,
    };
    dispatcher(cpu, start)
}

/// Says if the caller can go on after the function it called.
///
/// A function of the game can go on by itself, the way the catch of
/// an exception does: the frame of the caller is then gone with it,
/// and the game goes on where the function it called went.
///
/// The place the game goes on is often the place where the call comes
/// back to: then the caller goes on with its own code, and the game is
/// already there.
pub fn call_back(cpu: &mut Cpu, next: u32, back: u32) -> bool {
    match cpu.redirect {
        Some(place) => {
            if place != next {
                // The game is somewhere else: the frame of the caller
                // is gone with it.
                return false;
            }
            // The game is where this call comes back to: the caller
            // goes on with its own code.
            cpu.redirect = None;
            true
        }
        None => {
            if back != next {
                // The function that was called did not come back through
                // the address that was pushed on the stack: it went on
                // by itself. The game goes on where it went.
                cpu.redirect = Some(back);
                return false;
            }
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu() -> Cpu {
        Cpu::new(0x0040_0000, 0x0100_0000)
    }

    #[test]
    fn the_caller_goes_on_when_the_function_came_back() {
        // The function that was called came back through the address
        // that was pushed on the stack: nothing happened.
        let mut cpu = cpu();
        assert!(call_back(&mut cpu, 0x0040_1000, 0x0040_1000));
        assert_eq!(cpu.redirect, None);
    }

    #[test]
    fn the_caller_stops_when_the_function_went_on_by_itself() {
        // The function that was called went on by itself: the frame of
        // the caller is gone with it, and the game goes on where the
        // function it called went.
        let mut cpu = cpu();
        assert!(!call_back(&mut cpu, 0x0040_1000, 0x0040_2000));
        assert_eq!(cpu.redirect, Some(0x0040_2000));
    }

    #[test]
    fn the_caller_goes_on_when_the_game_is_where_the_call_comes_back() {
        // The game has been sent to the place where this call comes
        // back to: the caller goes on with its own code, and the game
        // is already there.
        let mut cpu = cpu();
        cpu.redirect = Some(0x0040_1000);
        assert!(call_back(&mut cpu, 0x0040_1000, 0));
        assert_eq!(cpu.redirect, None);
    }

    #[test]
    fn the_caller_stops_when_the_game_is_elsewhere() {
        // The game has been sent somewhere else: the frame of the
        // caller is gone with it.
        let mut cpu = cpu();
        cpu.redirect = Some(0x0040_3000);
        assert!(!call_back(&mut cpu, 0x0040_1000, 0));
        assert_eq!(cpu.redirect, Some(0x0040_3000));
    }


}
