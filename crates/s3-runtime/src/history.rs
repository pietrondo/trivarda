//! The last instructions the guest ran, and the state of the machine
//! that a fault says.

use super::*;
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
/// The stack of the guest, so that a fault says how it got there.
pub static CURRENT_ESP: AtomicU32 = AtomicU32::new(0);

/// The strings the runtime has handed out to the guest.
pub static SCRATCH: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());

/// The registers of the guest, so that a fault says what was in them.
pub static CURRENT_REGS: [AtomicU32; 8] = [
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
];

/// The instruction the guest is running right now.
///
/// The memory of the guest does not know where it is read from, so the
/// address is kept here, to be said when something goes wrong.
pub static CURRENT_EIP: AtomicU32 = AtomicU32::new(0);

/// Says which instruction the guest is running, without keeping
/// the history of the blocks.
pub fn set_ip(ip: u32) {
    CURRENT_EIP.store(ip, Ordering::Relaxed);
}

/// Says which instruction the guest is running.
pub fn set_eip(ip: u32) {
    CURRENT_EIP.store(ip, Ordering::Relaxed);
    bench::on_block();
    let esp = CURRENT_ESP.load(Ordering::Relaxed);
    HISTORY.with(|cell| {
        // SAFETY: thread-local cell accessed only on the owning thread and
        // never re-entrantly inside push/format.
        unsafe {
            (*cell.get()).push(ip, esp);
        }
    });
}

/// How many instructions the history keeps: the last ones the guest ran.
/// RECOMP_HISTORY makes the ring longer, to see the blocks that came
/// before a stop. Rounded up to a power of two for mask indexing.
fn history_len() -> usize {
    static LEN: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *LEN.get_or_init(|| {
        std::env::var("RECOMP_HISTORY")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|len| *len > 0)
            .unwrap_or(32)
            .next_power_of_two()
    })
}

const DEFAULT_HISTORY_LEN: usize = 32;
const DEFAULT_HISTORY_MASK: usize = DEFAULT_HISTORY_LEN - 1;

/// The last instructions the guest ran: a const-initialized power-of-two ring.
///
/// The default 32-entry ring lives inline in thread-local storage with zero
/// heap indirection or RefCell borrow flag checks. A larger RECOMP_HISTORY
/// allocates the extra ring lazily on first push.
struct FastHistory {
    buf: [(u32, u32); DEFAULT_HISTORY_LEN],
    next: usize,
    len: usize,
    extra: Option<Vec<(u32, u32)>>,
    extra_mask: usize,
}

impl FastHistory {
    const fn new() -> FastHistory {
        FastHistory {
            buf: [(0, 0); DEFAULT_HISTORY_LEN],
            next: 0,
            len: 0,
            extra: None,
            extra_mask: 0,
        }
    }

    #[cfg(test)]
    fn with_capacity(size: usize) -> FastHistory {
        let cap = size.max(1).next_power_of_two();
        if cap == DEFAULT_HISTORY_LEN {
            FastHistory::new()
        } else {
            FastHistory {
                buf: [(0, 0); DEFAULT_HISTORY_LEN],
                next: 0,
                len: 0,
                extra: Some(vec![(0, 0); cap]),
                extra_mask: cap - 1,
            }
        }
    }

    #[inline(always)]
    fn push(&mut self, ip: u32, stack: u32) {
        if self.extra.is_none() {
            if self.len == 0 {
                let wanted = history_len();
                if wanted != DEFAULT_HISTORY_LEN {
                    self.extra = Some(vec![(0, 0); wanted]);
                    self.extra_mask = wanted - 1;
                    self.push_extra(ip, stack);
                    return;
                }
            }
            self.buf[self.next] = (ip, stack);
            self.next = (self.next + 1) & DEFAULT_HISTORY_MASK;
            if self.len < DEFAULT_HISTORY_LEN {
                self.len += 1;
            }
        } else {
            self.push_extra(ip, stack);
        }
    }

    #[cold]
    fn push_extra(&mut self, ip: u32, stack: u32) {
        let Some(buf) = self.extra.as_mut() else {
            return;
        };
        let cap = buf.len();
        buf[self.next] = (ip, stack);
        self.next = (self.next + 1) & self.extra_mask;
        if self.len < cap {
            self.len += 1;
        }
    }

    fn format(&self) -> String {
        let (slice, mask): (&[(u32, u32)], usize) = match &self.extra {
            Some(extra) => (extra.as_slice(), self.extra_mask),
            None => (&self.buf, DEFAULT_HISTORY_MASK),
        };
        let cap = slice.len();
        let first = (self.next + cap - self.len) & mask;
        (0..self.len)
            .map(|step| {
                let (ip, stack) = slice[(first + step) & mask];
                format!("0x{ip:08X}/0x{stack:08X}")
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

thread_local! {
    static HISTORY: UnsafeCell<FastHistory> = const { UnsafeCell::new(FastHistory::new()) };
}

/// The last instructions the guest ran, as a line of text.
pub fn history() -> String {
    HISTORY.with(|cell| {
        // SAFETY: thread-local cell accessed only on the owning thread and
        // never re-entrantly inside push/format.
        unsafe { (*cell.get()).format() }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_history_keeps_the_last_blocks_in_order() {
        // The history is the ring of the last instructions the guest ran:
        // the oldest first, the newest last; past HISTORY_LEN the oldest
        // ones go out.
        set_eip(0x0040_1001);
        set_eip(0x0040_1002);
        let text = history();
        assert!(text.find("0x00401001/").unwrap() < text.find("0x00401002/").unwrap());
        for step in 3..=40u32 {
            set_eip(0x0040_1000 + step);
        }
        let text = history();
        assert!(!text.contains("0x00401001/"));
        assert!(!text.contains("0x00401008/"));
        assert_eq!(text.matches('/').count(), history_len());
        assert!(text.find("0x00401009/").unwrap() < text.find("0x00401028/").unwrap());
    }


    #[test]
    fn fast_history_extra_capacity_wraps_in_order() {
        let mut h = FastHistory::with_capacity(48); // rounds to 64
        for step in 0..70u32 {
            h.push(0x0040_0000 + step, 0x0050_0000);
        }
        let text = h.format();
        assert_eq!(text.matches('/').count(), 64);
        assert!(text.starts_with("0x00400006/"));
        assert!(text.ends_with("0x00400045/0x00500000"));
    }


}
