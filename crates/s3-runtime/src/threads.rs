//! The threads of the game: each one has its own stack and its own turn.
//!
//! The game of 1998 starts two threads beside the main one and waits for
//! messages and for events. The runtime runs the guest code one thread at
//! a time: when a thread waits for something, the next thread that can go
//! on gets the processor. The threads are kept here; the state of the
//! thread that runs right now is the one of the `Cpu`.

use std::time::{Duration, Instant};

use crate::fpu::Fpu;
use crate::{Cpu, Flags, Reg};

/// The address the game goes on at when a thread stops and another one
/// takes its turn.
pub const YIELD: u32 = 0x7FFF_FF01;

/// The address a thread comes back to when its procedure ends.
pub const THREAD_BACK: u32 = 0x7FFF_FE00;

/// The first handle of a thread.
const THREAD_BASE: u32 = 0x0000_9200;

/// The first handle of an event.
const EVENT_BASE: u32 = 0x0000_9100;

/// The room the stack of a thread takes.
const STACK_SIZE: u32 = 0x0010_0000;

/// What a thread is waiting for.
#[derive(Clone)]
pub enum Wait {
    /// A message of the window, in the place of the structure.
    Message { pointer: u32 },
    /// The time of the sleep is over.
    SleepUntil(Instant),
    /// An event of the game.
    Event { handle: u32, deadline: Option<Instant> },
    /// One or all of some handles, with optional window queue input.
    Multiple {
        handles: Vec<u32>,
        all: bool,
        deadline: Option<Instant>,
        wake_mask: Option<u32>,
    },
    /// The end of another thread.
    Thread { handle: u32 },
    /// The thread leaves for good.
    Exit,
}

/// Where a thread is in its life.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Runnable,
    Suspended(u32),
    Waiting,
    Finished,
}

/// A thread of the game.
struct GuestThread {
    handle: u32,
    id: u32,
    state: State,
    /// Where the thread goes on.
    ip: u32,
    regs: [u32; 8],
    flags: Flags,
    tls: Vec<u32>,
    fpu: Fpu,
    tib: u32,
    stack_top: u32,
    stack_bottom: u32,
    wait: Option<Wait>,
    /// What keeps the thread its turn: its critical sections and the
    /// procedures the runtime called for it.
    held: u32,
}

/// What an object of the game the threads wait for is.
enum Sync {
    /// An event: manual or automatic, signaled or not.
    Event { manual: bool, signaled: bool },
    /// A semaphore: the places it still has, and the most it can have.
    Semaphore { count: u32, max: u32 },
    /// A mutex: the thread that has it and how many times it took it.
    Mutex { owner: u32, depth: u32 },
}

/// An object of the game the threads wait for, with its handle.
struct Event {
    handle: u32,
    sync: Sync,
}

/// The threads of the game and the events they wait for.
pub struct Threads {
    list: Vec<GuestThread>,
    events: Vec<Event>,
    /// The thread that has the processor right now.
    current: usize,
    next_id: u32,
}

impl Threads {
    pub fn new() -> Threads {
        Threads {
            list: Vec::new(),
            events: Vec::new(),
            current: 0,
            next_id: 2,
        }
    }

    /// Makes an event of the game.
    pub fn new_event(&mut self, manual: bool, initial: bool) -> u32 {
        self.add(Sync::Event {
            manual,
            signaled: initial,
        })
    }

    /// Makes a semaphore of the game with the places it starts with.
    pub fn new_semaphore(&mut self, initial: u32, max: u32) -> u32 {
        self.add(Sync::Semaphore {
            count: initial.min(max),
            max,
        })
    }

    /// Makes a mutex of the game: it is the thread's from the start, or
    /// of nobody when the thread is zero.
    pub fn new_mutex(&mut self, owner: u32) -> u32 {
        self.add(Sync::Mutex {
            owner,
            depth: u32::from(owner != 0),
        })
    }

    /// Puts an object the threads wait for in the list and gives it its
    /// handle.
    fn add(&mut self, sync: Sync) -> u32 {
        let handle = EVENT_BASE + self.events.len() as u32;
        self.events.push(Event { handle, sync });
        handle
    }

    /// Gives or takes away the signal of an event.
    pub fn set_event(&mut self, handle: u32, signaled: bool) {
        if let Some(event) = self.events.iter_mut().find(|event| event.handle == handle) {
            if let Sync::Event { signaled: current, .. } = &mut event.sync {
                *current = signaled;
            }
        }
    }

    /// Gives the places of a semaphore back: the answer is how many it
    /// had before, or nothing when the handle is not a semaphore.
    pub fn release_semaphore(&mut self, handle: u32, count: u32) -> Option<u32> {
        let event = self.events.iter_mut().find(|event| event.handle == handle)?;
        match &mut event.sync {
            Sync::Semaphore { count: places, max } => {
                let previous = *places;
                *places = places.saturating_add(count).min(*max);
                Some(previous)
            }
            _ => None,
        }
    }

    /// Lets a mutex go: the answer says if the thread had it.
    pub fn release_mutex(&mut self, handle: u32, thread: u32) -> bool {
        match self.events.iter_mut().find(|event| event.handle == handle) {
            Some(event) => match &mut event.sync {
                Sync::Mutex { owner, depth } if *owner == thread => {
                    *depth -= 1;
                    if *depth == 0 {
                        *owner = 0;
                    }
                    true
                }
                _ => false,
            },
            None => false,
        }
    }

    /// Says if a handle is an event, a semaphore or a mutex of the game.
    pub fn is_event(&self, handle: u32) -> bool {
        self.events.iter().any(|event| event.handle == handle)
    }

    /// Says if a handle is a thread of the game.
    pub fn is_thread(&self, handle: u32) -> bool {
        self.list.iter().any(|thread| thread.handle == handle)
    }

    /// Takes what a handle stands for, when it is ready: an automatic
    /// event loses its signal, a semaphore loses a place, a mutex goes to
    /// the thread that waits for it.
    pub fn take(&mut self, handle: u32, thread: u32) -> bool {
        match self.events.iter_mut().find(|event| event.handle == handle) {
            Some(event) => match &mut event.sync {
                Sync::Event { manual, signaled } => {
                    if !*signaled {
                        return false;
                    }
                    if !*manual {
                        *signaled = false;
                    }
                    true
                }
                Sync::Semaphore { count, .. } => {
                    if *count == 0 {
                        return false;
                    }
                    *count -= 1;
                    true
                }
                Sync::Mutex { owner, depth } => {
                    if *owner == thread {
                        *depth += 1;
                        return true;
                    }
                    if *owner != 0 {
                        return false;
                    }
                    *owner = thread;
                    *depth = 1;
                    true
                }
            },
            None => false,
        }
    }

    /// Says if what a handle stands for is ready for a wait.
    pub fn ready(&self, handle: u32, thread: u32) -> bool {
        match self.events.iter().find(|event| event.handle == handle) {
            Some(event) => match &event.sync {
                Sync::Event { signaled, .. } => *signaled,
                Sync::Semaphore { count, .. } => *count > 0,
                Sync::Mutex { owner, .. } => *owner == 0 || *owner == thread,
            },
            None => self.thread_finished(handle),
        }
    }

    /// Says if a thread has finished.
    pub fn thread_finished(&self, handle: u32) -> bool {
        self.list
            .iter()
            .any(|thread| thread.handle == handle && thread.state == State::Finished)
    }

    /// Lets a suspended thread go on: the answer is how many times it was
    /// suspended before.
    pub fn resume(&mut self, handle: u32) -> u32 {
        let Some(thread) = self.list.iter_mut().find(|thread| thread.handle == handle) else {
            return 1;
        };
        match thread.state {
            State::Suspended(count) if count > 1 => {
                thread.state = State::Suspended(count - 1);
                count
            }
            State::Suspended(count) => {
                thread.state = State::Runnable;
                count
            }
            _ => 0,
        }
    }

    /// The next thread that can go on, after the one that had its turn.
    fn pick(&self) -> Option<usize> {
        let count = self.list.len();
        for step in 1..=count {
            let index = (self.current + step) % count;
            if self.list[index].state == State::Runnable {
                return Some(index);
            }
        }
        None
    }
}


#[path = "threads_run.rs"]
mod threads_run;

pub use self::threads_run::{create, run, run_with, VIEW};
pub(crate) use self::threads_run::ready_multiple;
