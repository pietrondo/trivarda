//! The timers of the multimedia system: the callbacks the game asks for
//! with timeSetEvent, called when their time has come.
//!
//! The game wants to be woken at a fixed pace and asks the system for a
//! callback every half a second. The callback runs when the game calls
//! the system, the way a timer thread of Windows does while the game
//! works around it.

use std::time::{Duration, Instant};

use crate::Cpu;

/// The address the game comes back to when the callback ends.
const BACK: u32 = 0x7FFF_FF00;

/// A timer the game has set.
struct Timer {
    id: u32,
    every: Duration,
    due: Instant,
    periodic: bool,
    callback: u32,
    user: u32,
}

/// The timers the game has set and when each one rings next.
pub struct Timers {
    list: Vec<Timer>,
    next_id: u32,
}

impl Timers {
    pub fn new() -> Timers {
        Timers {
            list: Vec::new(),
            next_id: 1,
        }
    }

    /// Sets a timer, the way timeSetEvent does: the answer is its
    /// number, or zero when it cannot ring.
    pub fn set(&mut self, delay: u32, callback: u32, user: u32, flags: u32) -> u32 {
        if delay == 0 || callback == 0 {
            return 0;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.list.push(Timer {
            id,
            every: Duration::from_millis(delay as u64),
            due: Instant::now() + Duration::from_millis(delay as u64),
            periodic: flags & 1 != 0,
            callback,
            user,
        });
        id
    }

    /// Stops a timer, the way timeKillEvent does: the answer is zero
    /// when the timer was there.
    pub fn kill(&mut self, id: u32) -> u32 {
        let before = self.list.len();
        self.list.retain(|timer| timer.id != id);
        u32::from(self.list.len() == before)
    }
}

/// Calls the callbacks of the timers whose time has come, one after the
/// other, with the five arguments of Windows.
pub fn ring(cpu: &mut Cpu) {
    if cpu.timers.list.is_empty() {
        return;
    }
    let now = Instant::now();
    if !cpu.timers.list.iter().any(|timer| now >= timer.due) {
        return;
    }
    let timers = std::mem::take(&mut cpu.timers.list);
    let mut left = Vec::new();
    let mut due = Vec::new();
    for mut timer in timers {
        if now < timer.due {
            left.push(timer);
            continue;
        }
        due.push((timer.callback, timer.id, timer.user));
        if timer.periodic {
            timer.due = now + timer.every;
            left.push(timer);
        }
    }
    cpu.timers.list = left;
    for (callback, id, user) in due {
        // TimeProc(uID, uMsg, dwUser, dw1, dw2), as the game declared it.
        cpu.push_u32(0);
        cpu.push_u32(0);
        cpu.push_u32(user);
        cpu.push_u32(0);
        cpu.push_u32(id);
        cpu.push_u32(BACK);
        crate::call_guest(cpu, callback);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Reg;
    use std::sync::Mutex;

    /// The address of the callback the test gives to the timer.
    const CALLBACK: u32 = 0x0050_3000;

    /// What the callback of the test saw: the identifier, the user
    /// value and the message.
    static SAW: Mutex<Vec<(u32, u32, u32)>> = Mutex::new(Vec::new());

    /// Stands for the callback of the game.
    fn fake_callback(cpu: &mut Cpu, start: u32) -> u32 {
        if start != CALLBACK {
            return 0;
        }
        let stack = cpu.r(Reg::Esp);
        SAW.lock().unwrap().push((
            cpu.mem.read_u32(stack + 4),
            cpu.mem.read_u32(stack + 12),
            cpu.mem.read_u32(stack + 8),
        ));
        cpu.sr(Reg::Eax, 0);
        BACK
    }

    #[test]
    fn the_timer_rings_when_its_time_has_come() {
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_callback);
        SAW.lock().unwrap().clear();
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let id = cpu.timers.set(500, CALLBACK, 0x1234_5678, 1);
        assert_ne!(id, 0);
        // Half a second has not passed yet: the callback is not called.
        ring(&mut cpu);
        assert!(SAW.lock().unwrap().is_empty());
        // The time has come: the callback gets the arguments of Windows.
        cpu.timers.list[0].due = Instant::now();
        ring(&mut cpu);
        let saw = SAW.lock().unwrap().clone();
        assert_eq!(saw.len(), 1);
        assert_eq!(saw[0].0, id);
        assert_eq!(saw[0].1, 0x1234_5678);
        assert_eq!(saw[0].2, 0);
        // A timer he killed does not ring any more.
        assert_eq!(cpu.timers.kill(id), 0);
        cpu.timers.list.iter_mut().for_each(|timer| timer.due = Instant::now());
        ring(&mut cpu);
        assert_eq!(SAW.lock().unwrap().len(), 1);
        assert_eq!(cpu.timers.kill(id), 1);
    }

    #[test]
    fn ring_fast_paths_when_empty_or_not_due() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        ring(&mut cpu);
        let id = cpu.timers.set(60_000, CALLBACK, 0, 0);
        assert_ne!(id, 0);
        ring(&mut cpu);
        assert_eq!(cpu.timers.list.len(), 1);
    }
}
