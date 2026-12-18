//! The exceptions of the game.
//!
//! The game is built with the exceptions of C++, so it keeps a chain of
//! handlers in the first word of the block of the thread and gives every
//! exception to them, one after the other, until one of them takes it.
//! The handler is the code of the translated C library, so the runtime
//! only has to give it the record of the exception and the context of
//! the thread, as Windows does.

use crate::{Cpu, Reg};

/// The code of the exception of C++.
pub const CXX: u32 = 0xE06D_7363;

/// The handler takes the exception: the game goes on.
pub const CONTINUE_EXECUTION: u32 = 0;
/// The handler does not take the exception.
pub const CONTINUE_SEARCH: u32 = 1;
/// The exception is on its way out of the frames.
pub const UNWINDING: u32 = 0x2;

/// The end of the chain of the handlers.
const END_OF_CHAIN: u32 = 0xffff_ffff;

/// The size of the record of the exception.
const RECORD: u32 = 0x50;
/// The size of the context of the thread.
const CONTEXT: u32 = 0x2cc;

/// The address the runtime knows the game comes back to.
const BACK: u32 = 0x7FFF_FF00;

/// Gives the exception to the handlers of the game, one after the other,
/// until one of them takes it.
///
/// The address where the game goes on is left in the cpu, for the
/// dispatcher of the translated code.
pub fn raise(
    cpu: &mut Cpu,
    code: u32,
    flags: u32,
    address: u32,
    arguments: &[u32],
    stack: u32,
) -> u32 {
    let record = record(cpu, code, flags, address, arguments);
    let context = context(cpu, stack);
    // The chain of the handlers starts in the block of the thread
    // that raised the exception, not in the one of the main thread.
    let mut frame = cpu.mem.read_u32(cpu.tib());
    while frame != END_OF_CHAIN {
        let handler = cpu.mem.read_u32(frame + 4);
        trace_exception(code, address, frame, handler);
        let answer = call_handler(cpu, handler, record, frame, context, 0);
        trace_answer(answer);
        if answer == CONTINUE_EXECUTION {
            if cpu.redirect.is_none() {
                // The handler took the exception: the game goes on where
                // the context says.
                restore(cpu, context);
            }
            return 0;
        }
        // The handler did not take it: the next one is asked. The chain
        // of the handlers is left as it is: Windows does not take the
        // frames out of it, and the unwinding of the stack has to find
        // them all.
        frame = cpu.mem.read_u32(frame);
    }
    panic!("the game raised the exception 0x{code:08X} and nobody took it");
}

/// Says which handler gets the exception.
fn trace_exception(code: u32, address: u32, frame: u32, handler: u32) {
    if std::env::var_os("RECOMP_TRACE").is_some() {
        eprintln!(
            "exception 0x{code:08X} at 0x{address:08X}, frame 0x{frame:08X}, handler 0x{handler:08X}"
        );
    }
}

/// Says what the handler answered.
fn trace_answer(answer: u32) {
    if std::env::var_os("RECOMP_TRACE").is_some() {
        eprintln!("the handler answered {answer}");
    }
}

/// Builds the record of the exception, as Windows writes it.
fn record(cpu: &mut Cpu, code: u32, flags: u32, address: u32, arguments: &[u32]) -> u32 {
    let record = cpu.mem.alloc(RECORD);
    cpu.mem.write_u32(record, code);
    cpu.mem.write_u32(record + 4, flags);
    // The record of the exception that is being handled: there is none.
    cpu.mem.write_u32(record + 8, 0);
    // The address of the exception is at the twelfth byte, the number
    // of the parameters at the sixteenth and the parameters themselves
    // from the twentieth: the game reads them where Windows puts them.
    cpu.mem.write_u32(record + 12, address);
    cpu.mem.write_u32(record + 16, arguments.len() as u32);
    for (index, argument) in arguments.iter().enumerate() {
        cpu.mem.write_u32(record + 20 + 4 * index as u32, *argument);
    }
    record
}

/// Builds the context of the thread, as Windows writes it.
///
/// The stack is the one of the caller of the function that raised the
/// exception: it is where the game was when it raised it.
fn context(cpu: &mut Cpu, stack: u32) -> u32 {
    let context = cpu.mem.alloc(CONTEXT);
    // The context has everything of it.
    cpu.mem.write_u32(context, 0x0001_001f);
    // The registers are where Windows puts them: the game reads them
    // there when it writes the report of the exception.
    cpu.mem.write_u32(context + 0x9c, cpu.r(Reg::Edi));
    cpu.mem.write_u32(context + 0xa0, cpu.r(Reg::Esi));
    cpu.mem.write_u32(context + 0xa4, cpu.r(Reg::Ebx));
    cpu.mem.write_u32(context + 0xa8, cpu.r(Reg::Edx));
    cpu.mem.write_u32(context + 0xac, cpu.r(Reg::Ecx));
    cpu.mem.write_u32(context + 0xb0, cpu.r(Reg::Eax));
    cpu.mem.write_u32(context + 0xb4, cpu.r(Reg::Ebp));
    cpu.mem.write_u32(context + 0xb8, cpu.eip);
    cpu.mem.write_u32(context + 0xc4, stack);
    // The size of the context, as Windows writes it.
    cpu.mem.write_u32(context + 0xcc, CONTEXT);
    context
}

/// Calls one handler of the game, the way Windows calls it.
///
/// The handler is called with the record of the exception, the frame of
/// the chain, the context of the thread and the dispatcher of the
/// system, and it answers where the game goes on.
fn call_handler(
    cpu: &mut Cpu,
    handler: u32,
    record: u32,
    frame: u32,
    context: u32,
    dispatcher: u32,
) -> u32 {
    let stack = cpu.r(Reg::Esp);
    // The arguments go on the stack in the opposite order, and the
    // handler takes them off in the order of the C convention.
    cpu.push_u32(dispatcher);
    cpu.push_u32(context);
    cpu.push_u32(frame);
    cpu.push_u32(record);
    cpu.push_u32(BACK);
    let back = crate::call_guest(cpu, handler);
    if back != BACK {
        // The handler did not come back: it took the exception and went
        // on by itself. The game goes on where it went. When the game
        // has already been sent elsewhere, that place wins.
        if cpu.redirect.is_none() {
            cpu.redirect = Some(back);
        }
        return CONTINUE_EXECUTION;
    }
    // The handler leaves the arguments on the stack.
    cpu.sr(Reg::Esp, stack);
    cpu.r(Reg::Eax)
}

/// Gives the registers of the game back as the context says, and says
/// where the game goes on.
fn restore(cpu: &mut Cpu, context: u32) {
    cpu.sr(Reg::Edi, cpu.mem.read_u32(context + 0x9c));
    cpu.sr(Reg::Esi, cpu.mem.read_u32(context + 0xa0));
    cpu.sr(Reg::Ebx, cpu.mem.read_u32(context + 0xa4));
    cpu.sr(Reg::Edx, cpu.mem.read_u32(context + 0xa8));
    cpu.sr(Reg::Ecx, cpu.mem.read_u32(context + 0xac));
    cpu.sr(Reg::Eax, cpu.mem.read_u32(context + 0xb0));
    cpu.sr(Reg::Ebp, cpu.mem.read_u32(context + 0xb4));
    cpu.sr(Reg::Esp, cpu.mem.read_u32(context + 0xc4));
    cpu.redirect = Some(cpu.mem.read_u32(context + 0xb8));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn the_record_of_the_exception_is_the_one_of_windows() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let record = record(&mut cpu, CXX, 1, 0x0040_1000, &[7, 9]);
        assert_eq!(cpu.mem.read_u32(record), CXX);
        assert_eq!(cpu.mem.read_u32(record + 4), 1);
        assert_eq!(cpu.mem.read_u32(record + 12), 0x0040_1000);
        assert_eq!(cpu.mem.read_u32(record + 16), 2);
        assert_eq!(cpu.mem.read_u32(record + 20), 7);
        assert_eq!(cpu.mem.read_u32(record + 24), 9);
    }

    #[test]
    fn the_game_recognizes_the_exception_of_c_plus_plus() {
        // The game looks at the record the way Windows writes it: the
        // code of C++ at the first word, three parameters at the fifth
        // word and the magic of C++ at the sixth.
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let record = record(
            &mut cpu,
            CXX,
            1,
            0x0040_1000,
            &[0x1993_0520, 0x0040_2000, 0x0040_3000],
        );
        assert_eq!(cpu.mem.read_u32(record), 0xE06D_7363);
        assert_eq!(cpu.mem.read_u32(record + 16), 3);
        assert_eq!(cpu.mem.read_u32(record + 20), 0x1993_0520);
    }

    /// The handler of the first frame of the chain: the exception is
    /// not its.
    const HANDLER_ONE: u32 = 0x0050_1001;
    /// The handler of the second frame of the chain: it takes the
    /// exception.
    const HANDLER_TWO: u32 = 0x0050_1002;

    /// The handler of the first frame of the chain of the unwind.
    const UNWIND_ONE: u32 = 0x0050_2001;
    /// The handler of the second frame of the chain of the unwind.
    const UNWIND_TWO: u32 = 0x0050_2002;
    /// The handler of the frame the unwinding stops at: it is not asked.
    const TARGET_HANDLER: u32 = 0x0050_2301;
    /// The handler of a frame that goes on by itself.
    const GONE_HANDLER: u32 = 0x0050_2401;
    /// The address the game goes on to when the handler goes on by itself.
    const GONE: u32 = 0x0050_3000;

    /// What the handlers of the tests saw: the address they were called
    /// at, the head of the chain and the context they were given.
    static CALLS: Mutex<Vec<(u32, u32, u32, u32)>> = Mutex::new(Vec::new());

    /// Says that a handler was asked.
    fn note_call(cpu: &Cpu, start: u32) {
        let stack = cpu.r(Reg::Esp);
        let context = cpu.mem.read_u32(stack + 12);
        let frame = cpu.mem.read_u32(stack + 8);
        CALLS.lock().unwrap().push((
            start,
            cpu.mem.read_u32(cpu.mem.tib()),
            context,
            frame,
        ));
    }

    /// What the handler at the address saw.
    fn saw(start: u32) -> Option<(u32, u32, u32)> {
        CALLS
            .lock()
            .unwrap()
            .iter()
            .find(|(called, _, _, _)| *called == start)
            .map(|(_, head, context, frame)| (*head, *context, *frame))
    }

    /// Stands for the code of the game: the first handler lets the
    /// exception go on to the next one, the second one takes it.
    fn fake_guest(cpu: &mut Cpu, start: u32) -> u32 {
        match start {
            HANDLER_ONE => {
                note_call(cpu, start);
                cpu.sr(Reg::Eax, CONTINUE_SEARCH);
                BACK
            }
            HANDLER_TWO => {
                note_call(cpu, start);
                cpu.sr(Reg::Eax, CONTINUE_EXECUTION);
                BACK
            }
            UNWIND_ONE | UNWIND_TWO => {
                note_call(cpu, start);
                cpu.sr(Reg::Eax, CONTINUE_SEARCH);
                BACK
            }
            GONE_HANDLER => {
                note_call(cpu, start);
                // The handler goes on by itself: it leaves the frame
                // of the caller and the game goes on where it went.
                cpu.sr(Reg::Eax, 0x9999);
                GONE
            }
            _ => 0,
        }
    }

    #[test]
    fn the_chain_of_the_handlers_is_left_as_it_is() {
        // Windows asks the handlers of the chain, one after the other,
        // and the chain is not changed: the frames are all there when the
        // stack is unwound.
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_guest);
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // Two frames in the chain: the first one does not take the
        // exception, the second one takes it.
        let first = 0x0050_1000;
        let second = 0x0050_1100;
        cpu.mem.write_u32(first, second);
        cpu.mem.write_u32(first + 4, HANDLER_ONE);
        cpu.mem.write_u32(second, END_OF_CHAIN);
        cpu.mem.write_u32(second + 4, HANDLER_TWO);
        cpu.mem.write_u32(cpu.mem.tib(), first);
        let stack = cpu.mem.stack_top();
        cpu.sr(Reg::Esp, stack);
        raise(&mut cpu, CXX, 1, 0x0040_1000, &[], stack);
        // The head of the chain is the frame it was.
        assert_eq!(cpu.mem.read_u32(cpu.mem.tib()), first);
    }

    #[test]
    fn the_chain_of_the_handlers_is_the_one_of_the_thread_that_raises() {
        // The handlers of a thread start in its own block of the thread:
        // the chain of the main one is not walked for it.
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_guest);
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // The chain of the main thread does not take the exception.
        let main_frame = 0x0050_1200;
        cpu.mem.write_u32(main_frame, END_OF_CHAIN);
        cpu.mem.write_u32(main_frame + 4, HANDLER_ONE);
        cpu.mem.write_u32(cpu.mem.tib(), main_frame);
        // The thread that raises has its own block with the handler that
        // takes it.
        let tib = cpu.mem.alloc(0x1000);
        let frame = 0x0050_1300;
        cpu.mem.write_u32(frame, END_OF_CHAIN);
        cpu.mem.write_u32(frame + 4, HANDLER_TWO);
        cpu.mem.write_u32(tib, frame);
        cpu.tib = tib;
        let stack = cpu.mem.stack_top();
        cpu.sr(Reg::Esp, stack);
        let before = CALLS.lock().unwrap().len();
        raise(&mut cpu, CXX, 1, 0x0040_1000, &[], stack);
        let calls = CALLS.lock().unwrap();
        assert_eq!(calls.len(), before + 1);
        assert_eq!(calls[before].0, HANDLER_TWO);
    }

    #[test]
    fn the_unwind_asks_the_handlers_of_the_frames_it_leaves() {
        // Windows takes the frame out of the chain before it asks its
        // handler, and the handler is asked with the context of the
        // thread.
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_guest);
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        // Three frames in the chain: the first two are left, the third
        // is the frame the unwinding stops at.
        let first = 0x0050_2000;
        let second = 0x0050_2100;
        let target = 0x0050_2200;
        cpu.mem.write_u32(first, second);
        cpu.mem.write_u32(first + 4, UNWIND_ONE);
        cpu.mem.write_u32(second, target);
        cpu.mem.write_u32(second + 4, UNWIND_TWO);
        cpu.mem.write_u32(target, END_OF_CHAIN);
        cpu.mem.write_u32(target + 4, TARGET_HANDLER);
        cpu.mem.write_u32(cpu.mem.tib(), first);
        let stack = cpu.mem.stack_top();
        cpu.sr(Reg::Esp, stack);
        let record = cpu.mem.alloc(0x50);
        cpu.mem.write_u32(record, CXX);
        cpu.mem.write_u32(record + 4, 1);
        unwind(&mut cpu, target, record, 0);
        // The handlers of the frames that are left are asked.
        assert!(saw(UNWIND_ONE).is_some());
        assert!(saw(UNWIND_TWO).is_some());
        // The handler of the frame the unwinding stops at is not asked:
        // the catch is there.
        assert!(saw(TARGET_HANDLER).is_none());
        // The frame is out of the chain when its handler is asked.
        assert_eq!(saw(UNWIND_ONE).map(|(head, _, _)| head), Some(second));
        // The handler is asked with the context of the thread.
        assert_ne!(saw(UNWIND_ONE).map(|(_, context, _)| context), Some(0));
        // The handler is asked with the frame it belongs to: Windows asks
        // every handler with its own frame, and the C library of the game
        // reads the level of the frame from it.
        assert_eq!(saw(UNWIND_ONE).map(|(_, _, frame)| frame), Some(first));
    }

    #[test]
    fn rtl_unwind_supplies_a_record_when_the_caller_passes_null() {
        use std::sync::atomic::{AtomicU32, Ordering};
        const HANDLER: u32 = 0x0050_2600;
        const RETURN: u32 = 0x0040_1840;
        static RECORD_SEEN: AtomicU32 = AtomicU32::new(0);
        fn cleanup(cpu: &mut Cpu, addr: u32) -> u32 {
            if addr == HANDLER {
                RECORD_SEEN.store(cpu.mem.read_u32(cpu.r(Reg::Esp) + 4), Ordering::Relaxed);
                cpu.sr(Reg::Eax, CONTINUE_SEARCH);
            }
            BACK
        }

        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(cleanup);
        for (target, flags) in [(0x0050_2520, UNWINDING), (0, UNWINDING | 4)] {
            let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
            let frame = 0x0050_2510;
            cpu.mem.write_u32(frame, if target == 0 { END_OF_CHAIN } else { target });
            cpu.mem.write_u32(frame + 4, HANDLER);
            cpu.mem.write_u32(cpu.tib(), frame);
            let stack = cpu.mem.stack_top() - 0x100;
            cpu.sr(Reg::Esp, stack);
            for arg in [0, 0, RETURN, target, RETURN] {
                cpu.push_u32(arg);
            }
            RECORD_SEEN.store(0, Ordering::Relaxed);
            assert_eq!(crate::win32::call_import(&mut cpu, "kernel32.dll", "RtlUnwind"), RETURN);
            let record = RECORD_SEEN.load(Ordering::Relaxed);
            assert_ne!(record, 0, "cleanup must receive a real exception record");
            assert_eq!(cpu.mem.read_u32(record), 0xC000_0027);
            assert_eq!(cpu.mem.read_u32(record + 4), flags);
            assert_eq!(cpu.mem.read_u32(record + 8), 0);
            assert_eq!(cpu.mem.read_u32(record + 12), RETURN);
            assert_eq!(cpu.mem.read_u32(record + 16), 0);
        }
    }

    #[test]
    fn the_handler_that_goes_on_by_itself_takes_the_game_with_it() {
        // The catch of an exception goes on by itself: the game goes
        // on where it went, and the context of the thread is not
        // restored.
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_guest);
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let frame = 0x0050_2400;
        cpu.mem.write_u32(frame, END_OF_CHAIN);
        cpu.mem.write_u32(frame + 4, GONE_HANDLER);
        cpu.mem.write_u32(cpu.mem.tib(), frame);
        let stack = cpu.mem.stack_top();
        cpu.sr(Reg::Esp, stack);
        raise(&mut cpu, CXX, 1, 0x0040_1000, &[], stack);
        // The game goes on where the handler went.
        assert_eq!(cpu.redirect, Some(GONE));
        // The context of the thread is not restored: the handler took
        // the game with it.
        assert_eq!(cpu.r(Reg::Eax), 0x9999);
    }

    #[test]
    fn the_place_the_game_is_sent_to_wins_over_the_handler() {
        // The handler went on by itself, but the game has already been
        // sent somewhere else: that other place is the right one.
        let _guard = crate::GUEST_RUN_LOCK.lock().unwrap();
        crate::set_guest_run(fake_guest);
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let frame = 0x0050_2400;
        cpu.mem.write_u32(frame, END_OF_CHAIN);
        cpu.mem.write_u32(frame + 4, GONE_HANDLER);
        cpu.mem.write_u32(cpu.mem.tib(), frame);
        let stack = cpu.mem.stack_top();
        cpu.sr(Reg::Esp, stack);
        cpu.redirect = Some(0x0050_4000);
        raise(&mut cpu, CXX, 1, 0x0040_1000, &[], stack);
        assert_eq!(cpu.redirect, Some(0x0050_4000));
    }

    #[test]
    fn the_context_holds_the_registers_of_the_game() {
        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        let stack = cpu.mem.stack_top() - 0x100;
        let frame = stack - 0x40;
        cpu.sr(Reg::Ebp, frame);
        cpu.sr(Reg::Esp, stack);
        let context = context(&mut cpu, stack);
        assert_eq!(cpu.mem.read_u32(context + 0xb4), frame);
        assert_eq!(cpu.mem.read_u32(context + 0xc4), stack);
        // The game goes on where the context says.
        cpu.mem.write_u32(context + 0xb8, 0x0040_2000);
        restore(&mut cpu, context);
        assert_eq!(cpu.redirect, Some(0x0040_2000));
        assert_eq!(cpu.r(Reg::Ebp), frame);
        assert_eq!(cpu.r(Reg::Esp), stack);
    }
}

/// Unwinds the stack up to the frame of the game.
///
/// The handlers of the frames that are left are called with the flag of
/// the unwinding, so they can do the work of their clean up.
pub fn unwind(cpu: &mut Cpu, establisher: u32, supplied_record: u32, caller: u32) -> u32 {
    const STATUS_UNWIND: u32 = 0xC000_0027;
    const EXIT_UNWIND: u32 = 0x4;
    let record = if supplied_record == 0 {
        // RtlUnwind permits a null record. The cleanup handlers still
        // get a real EXCEPTION_RECORD and may inspect its flags.
        let flags = UNWINDING | if establisher == 0 { EXIT_UNWIND } else { 0 };
        record(cpu, STATUS_UNWIND, flags, caller, &[])
    } else {
        let flags = cpu.mem.read_u32(supplied_record + 4);
        cpu.mem.write_u32(supplied_record + 4, flags | UNWINDING);
        supplied_record
    };
    // The handlers are asked with the context of the thread, the way
    // Windows asks them.
    let context = context(cpu, cpu.r(Reg::Esp));
    let mut frame = cpu.mem.read_u32(cpu.tib());
    while frame != END_OF_CHAIN && frame != establisher {
        let handler = cpu.mem.read_u32(frame + 4);
        // The frame leaves the chain before its handler is asked: the
        // handler has to find the chain without its own frame.
        let next = cpu.mem.read_u32(frame);
        cpu.mem.write_u32(cpu.tib(), next);
        // The handler is asked with its own frame: Windows asks every
        // handler with the frame it belongs to, and the C library of the
        // game reads the level of the frame from it.
        call_handler(cpu, handler, record, frame, context, 0);
        if cpu.redirect.is_some() {
            // The handler took the exception and the game went on by
            // itself: the frames that are left stay as they are.
            break;
        }
        frame = next;
    }
    0
}
