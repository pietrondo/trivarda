//! The running of the threads: the switch between them and the wait of
//! the one that runs.

use super::*;
/// Runs the threads of the game from the entry of the main one.
pub fn run(cpu: &mut Cpu, entry: u32) -> u32 {
    run_with(cpu, entry, crate::run_guest)
}

/// Runs the threads, with the dispatcher of the guest code in hand.
pub fn run_with(cpu: &mut Cpu, entry: u32, run_guest: fn(&mut Cpu, u32) -> u32) -> u32 {
    let main = GuestThread {
        handle: THREAD_BASE,
        id: cpu.thread_id.max(1),
        state: State::Runnable,
        ip: entry,
        regs: cpu.regs,
        flags: cpu.flags,
        tls: std::mem::take(&mut cpu.tls),
        fpu: std::mem::replace(&mut cpu.fpu, Fpu::new()),
        tib: cpu.tib,
        stack_top: cpu.stack_top,
        stack_bottom: cpu.stack_bottom,
        wait: None,
        held: cpu.held,
    };
    cpu.threads.list.push(main);
    loop {
        wake(cpu);
        keep_view(cpu);
        let Some(index) = cpu.threads.pick() else {
            // Nobody can go on: the time passes for the messages and the
            // script of the test bench.
            crate::window::pump(cpu);
            std::thread::sleep(Duration::from_millis(1));
            continue;
        };
        cpu.threads.current = index;
        enter(cpu, index);
        let ip = cpu.threads.list[index].ip;
        let back = run_guest(cpu, ip);
        leave(cpu, index);
        // The main thread is the game: when it ends, the game is over.
        if index == 0 && cpu.threads.list[0].state == State::Finished {
            return back;
        }
    }
}

/// The state of the threads of the game, as lines of text, for the
/// summary when the trace is on.
pub static VIEW: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Writes the state of every thread in VIEW, when the trace is on.
pub(super) fn keep_view(cpu: &Cpu) {
    if !crate::win32::trace_enabled() {
        return;
    }
    let mut text = String::new();
    for thread in &cpu.threads.list {
        let state = match thread.state {
            State::Runnable => "runnable".to_string(),
            State::Suspended(count) => format!("suspended {count}"),
            State::Waiting => "waiting".to_string(),
            State::Finished => "finished".to_string(),
        };
        let wait = match &thread.wait {
            None => String::new(),
            Some(Wait::Message { pointer }) => format!(" message 0x{pointer:08X}"),
            Some(Wait::SleepUntil(_)) => " sleep".to_string(),
            Some(Wait::Event { handle, .. }) => format!(" event 0x{handle:04X}"),
            Some(Wait::Multiple { handles, all, .. }) => {
                let names: Vec<String> = handles.iter().map(|h| format!("0x{h:04X}")).collect();
                format!(" multiple all={all} [{}]", names.join(","))
            }
            Some(Wait::Thread { handle }) => format!(" thread 0x{handle:04X}"),
            Some(Wait::Exit) => " exit".to_string(),
        };
        text.push_str(&format!(
            "  t{} {state} ip 0x{:08X} esp 0x{:08X}{wait}\n",
            thread.id,
            thread.ip,
            thread.regs[Reg::Esp.index()]
        ));
    }
    if let Ok(mut view) = VIEW.lock() {
        *view = text;
    }
}

/// Puts the state of a thread in the processor.
pub(super) fn enter(cpu: &mut Cpu, index: usize) {
    let thread = &mut cpu.threads.list[index];
    cpu.regs = thread.regs;
    cpu.flags = thread.flags;
    cpu.tls = std::mem::take(&mut thread.tls);
    cpu.fpu = std::mem::replace(&mut thread.fpu, Fpu::new());
    cpu.tib = thread.tib;
    cpu.stack_top = thread.stack_top;
    cpu.stack_bottom = thread.stack_bottom;
    cpu.thread_id = thread.id;
    cpu.held = thread.held;
    cpu.slice = 0;
    cpu.yielded = false;
    cpu.waiting = None;
    cpu.redirect = None;
    cpu.resume_ip = 0;
    cpu.depth = 0;
    for (index, value) in cpu.regs.iter().enumerate() {
        crate::CURRENT_REGS[index].store(*value, std::sync::atomic::Ordering::Relaxed);
    }
    crate::CURRENT_ESP.store(
        cpu.regs[Reg::Esp.index()],
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// Takes the state of the processor back to its thread.
pub(super) fn leave(cpu: &mut Cpu, index: usize) {
    let thread = &mut cpu.threads.list[index];
    thread.regs = cpu.regs;
    thread.flags = cpu.flags;
    thread.tls = std::mem::take(&mut cpu.tls);
    thread.fpu = std::mem::replace(&mut cpu.fpu, Fpu::new());
    thread.held = cpu.held;
    if cpu.yielded {
        thread.ip = cpu.resume_ip;
        thread.wait = cpu.waiting.take();
        thread.state = State::Waiting;
        cpu.yielded = false;
        cpu.redirect = None;
    } else {
        thread.state = State::Finished;
        thread.wait = None;
    }
}

/// Lets the threads that were waiting and are ready go on.
pub(super) fn wake(cpu: &mut Cpu) {
    wake_with(cpu, crate::window::pump);
}

pub(super) fn wake_with(cpu: &mut Cpu, pump: impl FnOnce(&mut Cpu)) {
    if cpu.threads.list.iter().any(|thread| {
        thread.state == State::Waiting
            && matches!(
                &thread.wait,
                Some(Wait::Message { .. } | Wait::Multiple { wake_mask: Some(_), .. })
            )
    }) {
        pump(cpu);
    }
    let now = Instant::now();
    for index in 0..cpu.threads.list.len() {
        if cpu.threads.list[index].state != State::Waiting {
            continue;
        }
        let Some(wait) = cpu.threads.list[index].wait.clone() else {
            cpu.threads.list[index].state = State::Runnable;
            continue;
        };
        let id = cpu.threads.list[index].id;
        let Some(value) = ready(cpu, &wait, now, id) else {
            continue;
        };
        let thread = &mut cpu.threads.list[index];
        thread.regs[Reg::Eax.index()] = value;
        thread.wait = None;
        thread.state = if matches!(wait, Wait::Exit) {
            State::Finished
        } else {
            State::Runnable
        };
    }
}

/// Says if what a thread waits for is there, and what the call answers.
pub(super) fn ready(cpu: &mut Cpu, wait: &Wait, now: Instant, thread: u32) -> Option<u32> {
    match wait {
        Wait::Message { pointer } => {
            let message = cpu.window.take()?;
            crate::win32::write_message(cpu, *pointer, message);
            // A message of closing ends the loop of the messages.
            Some(if message.message == 0x0012 { 0 } else { 1 })
        }
        Wait::SleepUntil(at) => (now >= *at).then_some(0),
        Wait::Event { handle, deadline } => {
            if cpu.threads.take(*handle, thread) {
                Some(0)
            } else {
                deadline.filter(|at| now >= *at).map(|_| 0x0000_0102)
            }
        }
        Wait::Multiple { handles, all, deadline, wake_mask } => {
            ready_multiple(cpu, handles, *all, *wake_mask, thread)
                .or_else(|| deadline.filter(|at| now >= *at).map(|_| 0x0000_0102))
        }
        Wait::Thread { handle } => cpu.threads.thread_finished(*handle).then_some(0),
        // The thread leaves: it is not waiting any more.
        Wait::Exit => Some(0),
    }
}

/// The same wait ordering is used both on entry and after a blocked thread wakes.
pub(crate) fn ready_multiple(
    cpu: &mut Cpu,
    handles: &[u32],
    all: bool,
    wake_mask: Option<u32>,
    thread: u32,
) -> Option<u32> {
    let input = wake_mask.is_some_and(|mask| cpu.window.has_wait_input(mask));
    if all {
        if (wake_mask.is_none() || input)
            && handles.iter().all(|handle| cpu.threads.ready(*handle, thread))
        {
            for handle in handles {
                cpu.threads.take(*handle, thread);
            }
            return Some(0);
        }
    } else {
        if let Some(at) = handles.iter().position(|handle| cpu.threads.ready(*handle, thread)) {
            cpu.threads.take(handles[at], thread);
            return Some(at as u32);
        }
        if input {
            return Some(handles.len() as u32);
        }
    }
    None
}

/// Makes a thread, with its own stack and its own block of the thread.
pub fn create(cpu: &mut Cpu, start: u32, param: u32, flags: u32, id_pointer: u32) -> u32 {
    let (bottom, top) = cpu.mem.alloc_stack(STACK_SIZE);
    let tib = cpu.mem.alloc(0x1000);
    // The block of the thread: the end of the chain of the exceptions,
    // the stack, the block itself and the process of the game.
    let peb = cpu.mem.read_u32(cpu.tib + 0x30);
    cpu.mem.write_u32(tib, 0xffff_ffff);
    cpu.mem.write_u32(tib + 4, bottom);
    cpu.mem.write_u32(tib + 8, top);
    cpu.mem.write_u32(tib + 0x18, tib);
    cpu.mem.write_u32(tib + 0x30, peb);
    let id = cpu.threads.next_id;
    cpu.threads.next_id += 1;
    cpu.mem.write_u32(tib + 0x24, id);
    // The procedure of the thread starts like every function: the address
    // it returns to on the top of its stack, the argument after it.
    let esp = top - 8;
    cpu.mem.write_u32(esp, THREAD_BACK);
    cpu.mem.write_u32(esp + 4, param);
    let mut regs = [0u32; 8];
    regs[Reg::Esp.index()] = esp;
    let handle = THREAD_BASE + cpu.threads.list.len() as u32;
    let state = if flags & 0x0000_0004 != 0 {
        State::Suspended(1)
    } else {
        State::Runnable
    };
    cpu.threads.list.push(GuestThread {
        handle,
        id,
        state,
        ip: start,
        regs,
        flags: Flags::default(),
        tls: vec![0; cpu.tls_slots as usize],
        fpu: Fpu::new(),
        tib,
        stack_top: top,
        stack_bottom: bottom,
        wait: None,
        held: 0,
    });
    if id_pointer != 0 {
        cpu.mem.write_u32(id_pointer, id);
    }
    handle
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn cpu() -> Cpu {
        let mut cpu = Cpu::new(0x0040_0000, 0x0400_0000);
        cpu.sr(Reg::Esp, cpu.mem.stack_top());
        cpu
    }

    const MAIN: u32 = 0x0040_1000;
    const MAIN_AFTER: u32 = 0x0040_1100;
    const WORKER: u32 = 0x0040_2000;

    fn message_wait_guest(cpu: &mut Cpu, start: u32) -> u32 {
        match start {
            MAIN => {
                let event = cpu.threads.new_event(false, false);
                let handles = cpu.mem.alloc(4);
                cpu.mem.write_u32(handles, event);
                // A keyboard message cannot satisfy QS_MOUSEBUTTON.
                cpu.window.push(crate::window::Message {
                    hwnd: 0, message: 0x0100, wparam: 0x41, lparam: 0,
                });
                create(cpu, WORKER, 0, 0, 0);
                for value in [0x0004, u32::MAX, 0, handles, 1, MAIN_AFTER] {
                    cpu.push_u32(value);
                }
                crate::win32::call_import(cpu, "user32.dll", "MsgWaitForMultipleObjects");
                assert!(cpu.yielded);
                assert!(cpu.waiting.is_some());
                YIELD
            }
            WORKER => {
                cpu.window.push(crate::window::Message {
                    hwnd: 0, message: 0x0204, wparam: 2, lparam: 0,
                });
                THREAD_BACK
            }
            MAIN_AFTER => {
                assert_eq!(cpu.r(Reg::Eax), 1);
                assert_eq!(cpu.window.waiting(), 2);
                assert_eq!(cpu.window.take().unwrap().message, 0x0100);
                assert_eq!(cpu.window.take().unwrap().message, 0x0204);
                MAIN_AFTER
            }
            _ => panic!("unexpected guest continuation {start:#x}"),
        }
    }

    #[test]
    fn launcher_input_wakes_get_message_while_a_worker_can_run() {
        let mut cpu = cpu();
        let pointer = cpu.mem.alloc(32);
        create(&mut cpu, 0x0040_1000, 0, 0, 0);
        create(&mut cpu, 0x0040_2000, 0, 0, 0);
        cpu.threads.list[0].state = State::Waiting;
        cpu.threads.list[0].wait = Some(Wait::Message { pointer });
        assert_eq!(cpu.threads.list[1].state, State::Runnable);

        wake_with(&mut cpu, |cpu| {
            cpu.window.push(crate::window::Message {
                hwnd: 0x0001_0001,
                message: 0x0100,
                wparam: 0x70,
                lparam: 1,
            });
        });

        assert_eq!(cpu.threads.list[0].state, State::Runnable);
        assert_eq!(cpu.threads.list[0].regs[Reg::Eax.index()], 1);
        assert_eq!(cpu.mem.read_u32(pointer + 4), 0x0100);
        assert_eq!(cpu.mem.read_u32(pointer + 8), 0x70);
        assert_eq!(cpu.threads.list[1].state, State::Runnable);
    }

    #[test]
    fn msg_wait_infinite_yields_and_resumes_for_matching_input() {
        assert_eq!(run_with(&mut cpu(), MAIN, message_wait_guest), MAIN_AFTER);
    }

    /// The order the threads of the first test did their work in.
    static TURN_LOG: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

    fn turn_guest(cpu: &mut Cpu, start: u32) -> u32 {
        match start {
            MAIN => {
                TURN_LOG.lock().unwrap().push("main starts");
                let handle = crate::win32::dispatch(
                    cpu,
                    "kernel32.dll",
                    "CreateThread",
                    &[0, 0, WORKER, 0, 4, 0],
                    0,
                );
                crate::win32::dispatch(cpu, "kernel32.dll", "ResumeThread", &[handle], 0);
                TURN_LOG.lock().unwrap().push("main waits");
                // The main thread waits for the worker, the way GetMessageA does.
                cpu.yielded = true;
                cpu.waiting = Some(Wait::Thread { handle });
                cpu.resume_ip = MAIN_AFTER;
                0
            }
            WORKER => {
                TURN_LOG.lock().unwrap().push("worker works");
                THREAD_BACK
            }
            MAIN_AFTER => {
                TURN_LOG.lock().unwrap().push("main goes on");
                0
            }
            _ => 0,
        }
    }

    #[test]
    fn the_threads_take_their_turn_when_one_waits() {
        // The main thread makes a thread and waits for it: the worker
        // gets the processor, does its work and ends; the main thread
        // then goes on where it had stopped.
        TURN_LOG.lock().unwrap().clear();
        let mut cpu = cpu();
        run_with(&mut cpu, MAIN, turn_guest);
        assert_eq!(
            *TURN_LOG.lock().unwrap(),
            vec!["main starts", "main waits", "worker works", "main goes on"]
        );
        assert_eq!(cpu.r(Reg::Eax), 0);
    }

    const EVENT_MAIN: u32 = 0x0041_0000;
    const EVENT_AFTER: u32 = 0x0041_0100;
    const EVENT_WORKER: u32 = 0x0041_0200;
    const EVENT_SLOT: u32 = 0x0041_1000;

    fn event_guest(cpu: &mut Cpu, start: u32) -> u32 {
        match start {
            EVENT_MAIN => {
                // An event that is given to nobody yet.
                let event = crate::win32::dispatch(
                    cpu,
                    "kernel32.dll",
                    "CreateEventA",
                    &[0, 0, 0, 0],
                    0,
                );
                cpu.mem.write_u32(EVENT_SLOT, event);
                let handle = crate::win32::dispatch(
                    cpu,
                    "kernel32.dll",
                    "CreateThread",
                    &[0, 0, EVENT_WORKER, 0, 4, 0],
                    0,
                );
                crate::win32::dispatch(cpu, "kernel32.dll", "ResumeThread", &[handle], 0);
                crate::win32::dispatch(
                    cpu,
                    "kernel32.dll",
                    "WaitForSingleObject",
                    &[event, 0xffff_ffff],
                    0,
                );
                assert!(cpu.yielded);
                cpu.resume_ip = EVENT_AFTER;
                0
            }
            EVENT_WORKER => {
                let event = cpu.mem.read_u32(EVENT_SLOT);
                crate::win32::dispatch(cpu, "kernel32.dll", "SetEvent", &[event], 0);
                THREAD_BACK
            }
            EVENT_AFTER => {
                // The event woke the main thread, and it is not signaled
                // any more: it was an automatic one.
                let event = cpu.mem.read_u32(EVENT_SLOT);
                assert_eq!(cpu.r(Reg::Eax), 0);
                assert!(!cpu.threads.ready(event, cpu.thread_id));
                0
            }
            _ => 0,
        }
    }

    #[test]
    fn an_event_wakes_the_thread_that_waits_for_it() {
        // The main thread waits for an event; the worker gives the signal
        // and ends; the main thread comes back with the event in its hand.
        let mut cpu = cpu();
        run_with(&mut cpu, EVENT_MAIN, event_guest);
    }

    #[test]
    fn a_thread_gets_its_own_stack_and_waits_for_its_resume() {
        // The thread is made suspended, with its own stack and its own
        // block of the thread: it does not run until the game resumes it.
        fn create_guest(cpu: &mut Cpu, start: u32) -> u32 {
            assert_eq!(start, 0x0042_0000);
            let peb = cpu.mem.read_u32(cpu.tib + 0x30);
            let id_pointer: u32 = 0x0041_2000;
            let handle = crate::win32::dispatch(
                cpu,
                "kernel32.dll",
                "CreateThread",
                &[0, 0, 0x0040_3000, 0x0041_4000, 0x0000_0004, id_pointer],
                0,
            );
            assert_eq!(handle, 0x0000_9201);
            assert_eq!(handle, cpu.threads.list[1].handle);
            assert_eq!(cpu.threads.list[1].state, State::Suspended(1));
            let thread = &cpu.threads.list[1];
            assert_eq!(thread.ip, 0x0040_3000);
            assert_eq!(thread.stack_top - thread.stack_bottom, STACK_SIZE);
            assert_eq!(thread.stack_top, cpu.mem.stack_bottom() - 0x1000);
            let esp = thread.regs[Reg::Esp.index()];
            assert_eq!(cpu.mem.read_u32(esp), THREAD_BACK);
            assert_eq!(cpu.mem.read_u32(esp + 4), 0x0041_4000);
            let tib = thread.tib;
            assert_eq!(cpu.mem.read_u32(tib), 0xffff_ffff);
            assert_eq!(cpu.mem.read_u32(tib + 4), thread.stack_bottom);
            assert_eq!(cpu.mem.read_u32(tib + 8), thread.stack_top);
            assert_eq!(cpu.mem.read_u32(tib + 0x18), tib);
            assert_eq!(cpu.mem.read_u32(tib + 0x30), peb);
            assert_eq!(cpu.mem.read_u32(tib + 0x24), thread.id);
            assert_eq!(cpu.mem.read_u32(id_pointer), thread.id);
            // The thread goes on after the resume, and only once.
            assert_eq!(cpu.threads.resume(handle), 1);
            assert_eq!(cpu.threads.list[1].state, State::Runnable);
            assert_eq!(cpu.threads.resume(handle), 0);
            0
        }
        let mut cpu = cpu();
        run_with(&mut cpu, 0x0042_0000, create_guest);
    }
}
