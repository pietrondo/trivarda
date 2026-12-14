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
    // The chain of the handlers starts in the block of the thread.
    let mut frame = cpu.mem.read_u32(cpu.mem.tib());
    while frame != END_OF_CHAIN {
        let handler = cpu.mem.read_u32(frame + 4);
        trace_exception(code, address, frame, handler);
        let answer = call_handler(cpu, handler, record, frame, context);
        trace_answer(answer);
        if answer == CONTINUE_EXECUTION {
            // The handler took the exception: the game goes on where
            // the context says.
            restore(cpu, context);
            return 0;
        }
        // The handler did not take it: the frame leaves the chain and
        // the next one is asked.
        let next = cpu.mem.read_u32(frame);
        cpu.mem.write_u32(cpu.mem.tib(), next);
        frame = next;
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
fn call_handler(cpu: &mut Cpu, handler: u32, record: u32, frame: u32, context: u32) -> u32 {
    let stack = cpu.r(Reg::Esp);
    // The arguments go on the stack in the opposite order, and the
    // handler takes them off in the order of the C convention.
    cpu.push_u32(0);
    cpu.push_u32(context);
    cpu.push_u32(frame);
    cpu.push_u32(record);
    cpu.push_u32(BACK);
    let back = crate::run_guest(cpu, handler);
    if back != BACK {
        // The handler did not come back: it took the exception and went
        // on by itself.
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
pub fn unwind(cpu: &mut Cpu, establisher: u32, record: u32, context: u32) -> u32 {
    if record != 0 {
        // The handlers of the frames that are left see that the
        // exception is on its way out.
        let flags = cpu.mem.read_u32(record + 4);
        cpu.mem.write_u32(record + 4, flags | UNWINDING);
    }
    let mut frame = cpu.mem.read_u32(cpu.mem.tib());
    while frame != END_OF_CHAIN && frame != establisher {
        let handler = cpu.mem.read_u32(frame + 4);
        call_handler(cpu, handler, record, frame, context);
        let next = cpu.mem.read_u32(frame);
        cpu.mem.write_u32(cpu.mem.tib(), next);
        frame = next;
    }
    0
}
