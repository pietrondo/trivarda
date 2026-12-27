//! The state of the processor of the guest: its registers, its flags
//! and the memory it works on.

use super::*;
use std::sync::atomic::Ordering;
/// The guest CPU state. One instance runs one guest thread.
pub struct Cpu {
    pub regs: [u32; 8],
    pub eip: u32,
    pub flags: Flags,
    pub mem: Memory,
    /// The files the game has opened.
    pub files: Vec<Option<std::fs::File>>,
    /// The files behind the mappings the game has made.
    pub mappings: Vec<u32>,
    /// The values the guest keeps for every thread, by slot.
    pub tls: Vec<u32>,
    /// The state of DirectDraw.
    pub ddraw: ddraw::Ddraw,
    /// The state of DirectSound.
    pub dsound: dsound::Dsound,
    /// The state of DirectPlay: the player of the game and its messages.
    pub dplay: dplay::Dplay,
    /// The music of the game: the CD audio of MCI.
    pub music: music::Music,
    /// Stateful DirectInput devices and sequence tracking.
    pub dinput: dinput::Dinput,
    /// The windows of the game and the messages that come to them.
    pub window: window::Window,
    /// The stack of the coprocessor of the numbers.
    pub fpu: fpu::Fpu,
    /// The eight 64-bit MMX registers.
    pub mmx: [u64; 8],
    /// The registry of the guest, with the settings of the game.
    pub registry: registry::Registry,
    /// The path of the program of the game: it asks where it is.
    pub game_path: String,
    /// The folders the game is looking at.
    pub finds: Vec<Find>,
    /// The last error the system gave.
    pub last_error: u32,
    /// Where the game goes on when an exception has been taken.
    pub redirect: Option<u32>,
    /// How many calls of the game are open.
    pub depth: u32,
    /// The block of the thread that runs right now.
    pub tib: u32,
    /// The top and the bottom of the stack of that thread.
    pub stack_top: u32,
    pub stack_bottom: u32,
    /// How many values the game keeps for every thread.
    pub tls_slots: u32,
    /// The number of the thread that runs right now.
    pub thread_id: u32,
    /// The thread waits for something: another one takes its turn.
    pub yielded: bool,
    /// What the thread is waiting for.
    pub waiting: Option<threads::Wait>,
    /// Where the thread goes on when its wait is over.
    pub resume_ip: u32,
    /// What keeps the thread its turn while it is above zero: the
    /// critical sections it holds and the procedures the runtime called
    /// for it. The runtime never takes the processor away from it then.
    pub held: u32,
    /// How many calls of the system the thread made in this turn.
    pub slice: u32,
    /// The threads of the game and the events they wait for.
    pub threads: threads::Threads,
    /// The timers the game set with timeSetEvent.
    pub timers: timers::Timers,
}

impl Cpu {
    pub fn new(image_base: u32, mem_size: usize) -> Self {
        let mem = Memory::new(image_base, mem_size);
        let tib = mem.tib();
        let stack_top = mem.stack_top();
        let stack_bottom = mem.stack_bottom();
        let mut cpu = Cpu {
            regs: [0; 8],
            eip: 0,
            flags: Flags::default(),
            mem,
            files: Vec::new(),
            mappings: Vec::new(),
            tls: Vec::new(),
            ddraw: ddraw::Ddraw::new(),
        dsound: dsound::Dsound::new(),
        dplay: dplay::Dplay::new(),
        music: music::Music::new(),
            dinput: dinput::Dinput::new(),
            window: window::Window::new(),
            fpu: fpu::Fpu::new(),
            mmx: [0u64; 8],
            registry: registry::Registry::new(),
            game_path: String::new(),
            finds: Vec::new(),
            last_error: 0,
            redirect: None,
            depth: 0,
            tib,
            stack_top,
            stack_bottom,
            tls_slots: 0,
            thread_id: 1,
            yielded: false,
            waiting: None,
            resume_ip: 0,
            held: 0,
            slice: 0,
            threads: threads::Threads::new(),
            timers: timers::Timers::new(),
        };
        cpu.setup_thread();
        cpu
    }

    /// Sets the thread of the guest up: the chain of the exceptions, the
    /// stack and the process.
    fn setup_thread(&mut self) {
        if crate::win32::trace_enabled() {
            eprintln!(
                "memory: base 0x{:08X} size 0x{:X} stack 0x{:08X}-0x{:08X} heap 0x{:08X}-0x{:08X}",
                self.mem.base(),
                self.mem.size(),
                self.mem.stack_bottom(),
                self.mem.stack_top(),
                self.mem.heap_base(),
                self.mem.heap_end()
            );
        }
        let tib = self.tib;
        // The chain of the exceptions starts with the end of the chain.
        self.mem.write_u32(tib, 0xffff_ffff);
        // The block of the thread tells where the stack goes: the bottom
        // of it and its top, where the pointer of the stack starts.
        self.mem.write_u32(tib + 4, self.stack_bottom);
        self.mem.write_u32(tib + 8, self.stack_top);
        // The block of the thread points to itself.
        self.mem.write_u32(tib + 0x18, tib);
        // The process of the game.
        let peb = self.mem.alloc(0x100);
        self.mem.write_u32(tib + 0x30, peb);
        self.mem.write_u32(peb + 0x08, self.mem.base());
        self.mem.write_u32(peb + 0x18, 0x0004_0000);
        self.mem.write_u32(peb + 0x68, 0);
    }

    pub fn r(&self, reg: Reg) -> u32 {
        self.regs[reg.index()]
    }

    pub fn sr(&mut self, reg: Reg, value: u32) {
        let index = reg.index();
        let old = self.regs[index];
        self.regs[index] = value;
        CURRENT_REGS[index].store(value, Ordering::Relaxed);
        if reg == Reg::Esp {
            // The stack of the guest is kept here, so that a fault says
            // how the game got there.
            CURRENT_ESP.store(value, Ordering::Relaxed);
            // The stack of the thread lives under the heap: if the
            // pointer goes over its top, something went wrong.
            if value > self.stack_top || value < self.stack_bottom {
                self.stack_jumped(value, old);
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn stack_jumped(&self, value: u32, old: u32) -> ! {
        let top = self.stack_top;
        let bottom = self.stack_bottom;
        panic!(
            "the stack of the guest jumped to 0x{value:08X}, instruction 0x{:08X}, before: 0x{old:08X}, top: 0x{top:08X}, bottom: 0x{bottom:08X}, last: {}",
            CURRENT_EIP.load(Ordering::Relaxed),
            history()
        );
    }

    /// Effective address of a memory operand.
    pub fn addr(&self, base: Option<Reg>, index: Option<Reg>, scale: i32, disp: i64) -> u32 {
        let mut addr = disp;
        if let Some(base) = base {
            addr += self.r(base) as i64;
        }
        if let Some(index) = index {
            addr += (self.r(index) as i64).wrapping_mul(scale.max(1) as i64);
        }
        addr as u32
    }

    /// Effective address of a memory operand with a fixed base.
    pub fn addr_at(&self, base: u32, index: Option<Reg>, scale: i32, disp: i64) -> u32 {
        let mut addr = base as i64 + disp;
        if let Some(index) = index {
            addr += (self.r(index) as i64).wrapping_mul(scale.max(1) as i64);
        }
        addr as u32
    }

    pub fn mr(&self, addr: u32) -> u32 {
        self.mem.read_u32(addr)
    }

    pub fn mr16(&self, addr: u32) -> u16 {
        self.mem.read_u16(addr)
    }

    pub fn mr8(&self, addr: u32) -> u8 {
        self.mem.read_u8(addr)
    }

    pub fn mw(&mut self, addr: u32, value: u32) {
        self.mem.write_u32(addr, value);
    }

    pub fn mw16(&mut self, addr: u32, value: u16) {
        self.mem.write_u16(addr, value);
    }

    pub fn mw8(&mut self, addr: u32, value: u8) {
        self.mem.write_u8(addr, value);
    }

    /// Reads the low byte of a register.
    pub fn r8(&self, reg: Reg) -> u8 {
        self.r(reg) as u8
    }

    /// Reads the high byte of a register.
    pub fn r8h(&self, reg: Reg) -> u8 {
        (self.r(reg) >> 8) as u8
    }

    /// Reads the low half of a register.
    pub fn r16(&self, reg: Reg) -> u16 {
        self.r(reg) as u16
    }

    pub fn sr8(&mut self, reg: Reg, value: u8) {
        let old = self.r(reg);
        self.sr(reg, (old & !0xff) | value as u32);
    }

    pub fn sr8h(&mut self, reg: Reg, value: u8) {
        let old = self.r(reg);
        self.sr(reg, (old & !0xff00) | ((value as u32) << 8));
    }

    pub fn sr16(&mut self, reg: Reg, value: u16) {
        let old = self.r(reg);
        self.sr(reg, (old & !0xffff) | value as u32);
    }

    /// Opens a file of the game and returns the handle the game uses.
    pub fn open_file(&mut self, file: std::fs::File) -> u32 {
        self.files.push(Some(file));
        self.files.len() as u32
    }

    /// Runs something on a file the game has opened.
    pub fn with_file<R>(
        &mut self,
        handle: u32,
        action: impl FnOnce(&mut std::fs::File, &mut Memory) -> R,
    ) -> Option<R> {
        let index = handle.checked_sub(1)? as usize;
        let slot = self.files.get_mut(index)?;
        let mut file = slot.take()?;
        let result = action(&mut file, &mut self.mem);
        *slot = Some(file);
        Some(result)
    }

    /// Closes a file the game has opened.
    pub fn close_file(&mut self, handle: u32) {
        if let Some(slot) = self.files.get_mut(handle.wrapping_sub(1) as usize) {
            *slot = None;
        }
    }

    /// The address of the thread information block, where fs and gs point.
    pub fn tib(&self) -> u32 {
        self.tib
    }

    /// Reads a value of the given size from memory.
    pub fn load(&self, base: Option<Reg>, index: Option<Reg>, scale: i32, disp: i64, size: u8) -> u32 {
        let addr = self.addr(base, index, scale, disp);
        self.read_at(addr, size)
    }

    /// Reads a value of the given size from memory with a fixed base.
    pub fn load_at(&self, base: u32, index: Option<Reg>, scale: i32, disp: i64, size: u8) -> u32 {
        let addr = self.addr_at(base, index, scale, disp);
        self.read_at(addr, size)
    }

    fn read_at(&self, addr: u32, size: u8) -> u32 {
        match size {
            1 => self.mem.read_u8(addr) as u32,
            2 => self.mem.read_u16(addr) as u32,
            _ => self.mem.read_u32(addr),
        }
    }

    /// Writes a value of the given size into memory.
    pub fn store(
        &mut self,
        base: Option<Reg>,
        index: Option<Reg>,
        scale: i32,
        disp: i64,
        size: u8,
        value: u32,
    ) {
        let addr = self.addr(base, index, scale, disp);
        self.write_at(addr, size, value);
    }

    /// Writes a value of the given size into memory with a fixed base.
    pub fn store_at(
        &mut self,
        base: u32,
        index: Option<Reg>,
        scale: i32,
        disp: i64,
        size: u8,
        value: u32,
    ) {
        let addr = self.addr_at(base, index, scale, disp);
        self.write_at(addr, size, value);
    }

    fn write_at(&mut self, addr: u32, size: u8, value: u32) {
        match size {
            1 => self.mem.write_u8(addr, value as u8),
            2 => self.mem.write_u16(addr, value as u16),
            _ => self.mem.write_u32(addr, value),
        }
    }

    /// The bitwise not of the processor.
    pub fn alu_not(&self, a: u32, size: u8) -> u32 {
        !a & mask(size)
    }

    pub fn push_u32(&mut self, value: u32) {
        let sp = self.r(Reg::Esp).wrapping_sub(4);
        self.sr(Reg::Esp, sp);
        self.mem.write_u32(sp, value);
    }

    pub fn pop_u32(&mut self) -> u32 {
        let sp = self.r(Reg::Esp);
        let value = self.mem.read_u32(sp);
        self.sr(Reg::Esp, sp.wrapping_add(4));
        value
    }

    /// Drops `bytes` of caller-pushed arguments from the guest stack (`ret imm16`).
    pub fn drop_stack(&mut self, bytes: u32) {
        let sp = self.r(Reg::Esp).wrapping_add(bytes);
        self.sr(Reg::Esp, sp);
    }

    /// Reads the arguments of a stdcall import and pops them.
    pub fn pop_args(&mut self, count: usize) -> Vec<u32> {
        let mut args = vec![0u32; count];
        for slot in args.iter_mut().rev() {
            *slot = self.pop_u32();
        }
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu() -> Cpu {
        Cpu::new(0x0040_0000, 0x0100_0000)
    }

    #[test]
    fn stack_round_trip() {
        let mut cpu = cpu();
        cpu.sr(Reg::Esp, 0x0050_0000);
        cpu.push_u32(0xdead_beef);
        assert_eq!(cpu.pop_u32(), 0xdead_beef);
        assert_eq!(cpu.r(Reg::Esp), 0x0050_0000);
    }


    #[test]
    fn drop_stack_skips_caller_args() {
        let mut cpu = cpu();
        cpu.sr(Reg::Esp, 0x0050_0000);
        cpu.push_u32(0x1111_1111);
        cpu.push_u32(0x2222_2222);
        cpu.push_u32(0x0040_1234);
        let ret = cpu.pop_u32();
        cpu.drop_stack(8);
        assert_eq!(ret, 0x0040_1234);
        assert_eq!(cpu.r(Reg::Esp), 0x0050_0000);
    }


    #[test]
    #[should_panic(expected = "the stack of the guest jumped to 0x00000000")]
    fn a_stack_pointer_outside_its_stack_stops_the_game() {
        let mut cpu = cpu();
        cpu.sr(Reg::Esp, 0);
    }

}
