//! Guest state for the translated Settlers 3 code.
//!
//! The recompiler turns the game's x86 into Rust. Everything the generated
//! code needs from the platform lives here: the registers, the flags, the
//! flat guest memory and the Win32 calls the game makes.

use std::cell::UnsafeCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

pub mod audio;
pub mod bench;
pub mod ddraw;
pub mod ddraw_table;
pub mod dinput;
pub mod dinput_table;
pub mod dplay;
pub mod dplay_table;
pub mod dsound;
pub mod dsound_table;
pub mod font;
#[cfg(windows)]
mod font_gdi;
mod font_bitmap;
pub mod fpu;
pub mod frame_shm;
pub mod music;
pub mod registry;
pub mod seh;
pub mod threads;
pub mod timers;
pub mod win32;
pub mod window;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reg {
    Eax,
    Ecx,
    Edx,
    Ebx,
    Esp,
    Ebp,
    Esi,
    Edi,
}

impl Reg {
    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Flags {
    pub cf: bool,
    pub pf: bool,
    pub af: bool,
    pub zf: bool,
    pub sf: bool,
    pub tf: bool,
    pub intf: bool,
    pub df: bool,
    pub of: bool,
}

fn parity(value: u32) -> bool {
    (value as u8).count_ones() % 2 == 0
}

/// The bits an operation of this size keeps.
fn mask(size: u8) -> u32 {
    match size {
        1 => 0xff,
        2 => 0xffff,
        _ => 0xffff_ffff,
    }
}

/// The bit that holds the sign for this size.
fn sign_bit(size: u8) -> u32 {
    1u32 << (size as u32 * 8 - 1)
}

/// The flat guest address space: the loaded module, a heap, the thread
/// information block and a scratch area for strings the runtime hands out.
pub struct Memory {
    base: u32,
    data: Vec<u8>,
    heap_next: u32,
    heap_end: u32,
    heap_base: u32,
    tib: u32,
    scratch_next: u32,
    scratch_end: u32,
    /// Where the next stack of a thread starts.
    thread_next: u32,
    /// The size of every block of the heap, by its address.
    sizes: BTreeMap<u32, u32>,
}

impl Memory {
    pub fn new(base: u32, size: usize) -> Self {
        let size = size.max(0x0080_0000);
        let scratch_end = base + size as u32;
        let scratch_base = scratch_end - 0x1_0000;
        let tib = scratch_base - 0x1000;
        let heap_end = tib - 0x1000;
        // The heap takes the upper half of what is free, so it never sits
        // over the module the player of the game loaded there.
        let heap_size = ((heap_end - base) / 2).min(0x4000_0000);
        let heap_base = heap_end - heap_size;
        // The stacks of the threads start just under the stack of the
        // main thread and go down, one after the other.
        let stack_bottom = (heap_base - 0x1000) - 0x0080_0000;
        Memory {
            base,
            data: vec![0u8; size],
            heap_next: heap_base,
            heap_end,
            heap_base,
            tib,
            scratch_next: scratch_base,
            scratch_end,
            thread_next: stack_bottom - 0x1000,
            sizes: BTreeMap::new(),
        }
    }

    pub fn base(&self) -> u32 {
        self.base
    }

    /// The address of the thread information block.
    pub fn tib(&self) -> u32 {
        self.tib
    }

    /// The room left in the heap of the guest.
    pub fn room(&self) -> u32 {
        self.heap_end - self.heap_next
    }

    /// The top of the stack of the guest: the free room between the
    /// image of the game and the heap.
    pub fn stack_top(&self) -> u32 {
        self.heap_base - 0x1000
    }

    /// The bottom of the stack of the guest: how much room it has under
    /// its top.
    pub fn stack_bottom(&self) -> u32 {
        self.stack_top() - 0x0080_0000
    }

    /// Takes a stack for a thread: the bottom and the top of it.
    pub fn alloc_stack(&mut self, size: u32) -> (u32, u32) {
        let top = self.thread_next & !15;
        let bottom = top - size;
        if bottom < self.base {
            panic!("no room for the stack of a thread");
        }
        self.thread_next = bottom - 0x1000;
        (bottom, top)
    }

    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// The start of the heap of the guest.
    pub fn heap_base(&self) -> u32 {
        self.heap_base
    }

    /// The end of the heap of the guest.
    pub fn heap_end(&self) -> u32 {
        self.heap_end
    }

    /// Tells if the bytes of the address are in the memory of the game.
    pub fn is_readable(&self, addr: u32, len: usize) -> bool {
        let offset = addr as i64 - self.base as i64;
        offset >= 0 && offset as usize + len <= self.data.len()
    }

    #[inline(always)]
    fn check(&self, addr: u32, len: usize) -> usize {
        let offset = addr.wrapping_sub(self.base) as usize;
        if offset.checked_add(len).map_or(true, |end| end > self.data.len()) {
            self.out_of_range(addr);
        }
        offset
    }

    #[cold]
    #[inline(never)]
    fn out_of_range(&self, addr: u32) -> ! {
            let mut chain = Vec::new();
            let stack = CURRENT_ESP.load(Ordering::Relaxed) as i64 - self.base as i64;
            for step in 0..8 {
                let at = stack + 4 * step;
                let value = if at >= 0 && at as usize + 4 <= self.data.len() {
                    u32::from_le_bytes([
                        self.data[at as usize],
                        self.data[at as usize + 1],
                        self.data[at as usize + 2],
                        self.data[at as usize + 3],
                    ])
                } else {
                    0
                };
                chain.push(format!("0x{value:08X}"));
            }
            let regs: Vec<String> = ["eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi"]
                .iter()
                .enumerate()
                .map(|(index, name)| {
                    format!("{}={:08X}", name, CURRENT_REGS[index].load(Ordering::Relaxed))
                })
                .collect();
            let strings: Vec<String> = SCRATCH
                .lock()
                .unwrap()
                .iter()
                .rev()
                .take(4)
                .map(|(at, text)| format!("0x{at:08X}={text}"))
                .collect();
            // The memory around the registers, to see what the game meant
            // to write and what was there instead.
            let names = ["eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi"];
            let mut around = Vec::new();
            for index in 0..8 {
                let at = CURRENT_REGS[index].load(Ordering::Relaxed);
                // The descriptor of the pool and its table are read in full,
                // the other registers only in their neighbourhood.
                let words_wanted = if index < 4 { 64 } else { 8 };
                let offset = at as i64 - self.base as i64;
                if offset < 0 || offset as usize + 4 * words_wanted > self.data.len() {
                    continue;
                }
                let words: Vec<String> = (0..words_wanted)
                    .map(|step| {
                        let at = offset as usize + 4 * step;
                        format!(
                            "0x{:08X}",
                            u32::from_le_bytes([
                                self.data[at],
                                self.data[at + 1],
                                self.data[at + 2],
                                self.data[at + 3]
                            ])
                        )
                    })
                    .collect();
                around.push(format!("{}@0x{at:08X}: {}", names[index], words.join(" ")));
            }
            panic!(
                "guest access out of range at 0x{addr:08X}, instruction 0x{:08X}, regs: {}, strings: {}, stack: {}, last: {}, memory: {}",
                CURRENT_EIP.load(Ordering::Relaxed),
                regs.join(" "),
                strings.join(" | "),
                chain.join(", "),
                history(),
                around.join(" | ")
            );
    }

    pub fn read_u8(&self, addr: u32) -> u8 {
        let offset = self.check(addr, 1);
        self.data[offset]
    }

    pub fn read_u16(&self, addr: u32) -> u16 {
        let offset = self.check(addr, 2);
        let bytes: [u8; 2] = self.data[offset..offset + 2].try_into().unwrap();
        u16::from_le_bytes(bytes)
    }

    /// Reads eight bytes out of the guest memory.
    pub fn read_u64(&self, addr: u32) -> u64 {
        let offset = self.check(addr, 8);
        let bytes: [u8; 8] = self.data[offset..offset + 8].try_into().unwrap();
        u64::from_le_bytes(bytes)
    }

    /// Writes eight bytes into the guest memory.
    pub fn write_u64(&mut self, addr: u32, value: u64) {
        let offset = self.check(addr, 8);
        self.data[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }

    /// Reads a number of the game.
    pub fn read_f64(&self, addr: u32) -> f64 {
        f64::from_bits(self.read_u64(addr))
    }

    /// Writes a number of the game.
    pub fn write_f64(&mut self, addr: u32, value: f64) {
        self.write_u64(addr, value.to_bits());
    }

    /// Reads a small number of the game.
    pub fn read_f32(&self, addr: u32) -> f32 {
        f32::from_bits(self.read_u32(addr))
    }

    /// Writes a small number of the game.
    pub fn write_f32(&mut self, addr: u32, value: f32) {
        self.write_u32(addr, value.to_bits());
    }

    pub fn read_u32(&self, addr: u32) -> u32 {
        let offset = self.check(addr, 4);
        let bytes: [u8; 4] = self.data[offset..offset + 4].try_into().unwrap();
        u32::from_le_bytes(bytes)
    }

    pub fn write_u8(&mut self, addr: u32, value: u8) {
        let offset = self.check(addr, 1);
        self.data[offset] = value;
    }

    pub fn write_u16(&mut self, addr: u32, value: u16) {
        let offset = self.check(addr, 2);
        self.data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    pub fn write_u32(&mut self, addr: u32, value: u32) {
        let offset = self.check(addr, 4);
        self.data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    pub fn write_bytes(&mut self, addr: u32, bytes: &[u8]) {
        let offset = self.check(addr, bytes.len());
        self.data[offset..offset + bytes.len()].copy_from_slice(bytes);
    }

    /// Copies a run of bytes inside the memory of the guest, safely
    /// even when the two runs overlap.
    #[inline]
    pub(crate) fn copy_bytes(&mut self, from: u32, to: u32, len: usize) {
        let from_offset = self.check(from, len);
        let to_offset = self.check(to, len);
        self.data.copy_within(from_offset..from_offset + len, to_offset);
    }

    /// Reads a run of bytes without copying it.
    #[inline]
    pub(crate) fn bytes(&self, addr: u32, len: usize) -> &[u8] {
        let offset = self.check(addr, len);
        &self.data[offset..offset + len]
    }

    /// Mutable access to a run of guest bytes without allocating.
    #[inline]
    pub(crate) fn bytes_mut(&mut self, addr: u32, len: usize) -> &mut [u8] {
        let offset = self.check(addr, len);
        &mut self.data[offset..offset + len]
    }

    /// Reads bytes out of the guest memory.
    pub fn read_bytes(&self, addr: u32, len: usize) -> Vec<u8> {
        let offset = self.check(addr, len);
        self.data[offset..offset + len].to_vec()
    }

    pub fn read_cstr(&self, addr: u32, max: usize) -> String {
        let mut out = Vec::new();
        for i in 0..max {
            let byte = self.read_u8(addr + i as u32);
            if byte == 0 {
                break;
            }
            out.push(byte);
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    /// Puts a string in the scratch area and returns its guest address.
    pub fn alloc_string(&mut self, text: &str) -> u32 {
        let bytes = text.as_bytes();
        let addr = self.scratch_next;
        let mut strings = SCRATCH.lock().unwrap();
        strings.push((addr, text.to_string()));
        // Only the last ones are kept: the list is only for the fault.
        if strings.len() > 16 {
            strings.remove(0);
        }
        if addr + bytes.len() as u32 + 1 > self.scratch_end {
            panic!("guest scratch area is full");
        }
        self.write_bytes(addr, bytes);
        self.write_u8(addr + bytes.len() as u32, 0);
        self.scratch_next = addr + bytes.len() as u32 + 1;
        addr
    }

    /// Bump allocator for the guest heap.
    pub fn alloc(&mut self, size: u32) -> u32 {
        self.alloc_aligned(size, 16)
    }

    /// Bump allocator that starts the block on the alignment asked for.
    /// Windows gives the memory of VirtualAlloc on a page, and the game
    /// counts its pages with that alignment.
    pub fn alloc_aligned(&mut self, size: u32, align: u32) -> u32 {
        let addr = (self.heap_next + align - 1) & !(align - 1);
        if addr + size > self.heap_end {
            panic!(
                "guest heap is full: {size} bytes asked, room left {}",
                self.heap_end - self.heap_next
            );
        }
        self.heap_next = addr + size;
        self.set_size(addr, size);
        addr
    }

    /// Says how big a block of the heap is.
    pub fn set_size(&mut self, addr: u32, size: u32) {
        self.sizes.insert(addr, size);
    }

    /// The size of a block of the heap, if the game has one there.
    pub fn size_of(&self, addr: u32) -> Option<u32> {
        self.sizes.get(&addr).copied()
    }
}

/// One entry of a folder the game is looking at.
#[derive(Clone)]
pub struct Found {
    pub name: String,
    pub directory: bool,
    pub size: u32,
    pub modified: u64,
}

/// A folder the game is looking at, and how far it has gone in it.
#[derive(Default)]
pub struct Find {
    pub entries: Vec<Found>,
    pub at: usize,
}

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

    fn logic_flags(&mut self, result: u32, size: u8) {
        let sign = sign_bit(size);
        self.flags.zf = result == 0;
        self.flags.sf = result & sign != 0;
        self.flags.pf = parity(result);
        self.flags.cf = false;
        self.flags.of = false;
    }

    /// The add of the processor: returns the new value and sets the flags.
    pub fn alu_add(&mut self, a: u32, b: u32, size: u8, carry_in: bool) -> u32 {
        let m = mask(size);
        let sign = sign_bit(size);
        let a = a & m;
        let b = b & m;
        let carry = u32::from(carry_in);
        let sum = a as u64 + b as u64 + carry as u64;
        let result = (sum as u32) & m;
        self.flags.cf = sum > m as u64;
        self.flags.of = (a ^ b) & sign == 0 && (a ^ result) & sign != 0;
        self.flags.zf = result == 0;
        self.flags.sf = result & sign != 0;
        self.flags.pf = parity(result);
        self.flags.af = (a ^ b ^ result) & 0x10 != 0;
        result
    }

    /// The subtract of the processor.
    pub fn alu_sub(&mut self, a: u32, b: u32, size: u8, borrow_in: bool) -> u32 {
        let m = mask(size);
        let sign = sign_bit(size);
        let a = a & m;
        let b = b & m;
        let borrow = u32::from(borrow_in);
        let result = a.wrapping_sub(b).wrapping_sub(borrow) & m;
        self.flags.cf = (a as u64) < (b as u64) + (borrow as u64);
        self.flags.of = (a ^ b) & sign != 0 && (a ^ result) & sign != 0;
        self.flags.zf = result == 0;
        self.flags.sf = result & sign != 0;
        self.flags.pf = parity(result);
        self.flags.af = (a ^ b ^ result) & 0x10 != 0;
        result
    }

    pub fn alu_and(&mut self, a: u32, b: u32, size: u8) -> u32 {
        let result = (a & b) & mask(size);
        self.logic_flags(result, size);
        result
    }

    pub fn alu_or(&mut self, a: u32, b: u32, size: u8) -> u32 {
        let result = (a | b) & mask(size);
        self.logic_flags(result, size);
        result
    }

    pub fn alu_xor(&mut self, a: u32, b: u32, size: u8) -> u32 {
        let result = (a ^ b) & mask(size);
        self.logic_flags(result, size);
        result
    }

    /// The increment, which keeps the carry flag.
    pub fn alu_inc(&mut self, a: u32, size: u8) -> u32 {
        let carry = self.flags.cf;
        let result = self.alu_add(a, 1, size, false);
        self.flags.cf = carry;
        result
    }

    /// The decrement, which keeps the carry flag.
    pub fn alu_dec(&mut self, a: u32, size: u8) -> u32 {
        let carry = self.flags.cf;
        let result = self.alu_sub(a, 1, size, false);
        self.flags.cf = carry;
        result
    }

    pub fn alu_neg(&mut self, a: u32, size: u8) -> u32 {
        let result = self.alu_sub(0, a & mask(size), size, false);
        self.flags.cf = a & mask(size) != 0;
        result
    }

    pub fn alu_shl(&mut self, a: u32, count: u32, size: u8) -> u32 {
        let count = count & 31;
        if count == 0 {
            return a & mask(size);
        }
        let m = mask(size);
        let sign = sign_bit(size);
        let a = a & m;
        let carry = if count <= 31 { (a >> (32 - count)) & 1 == 1 } else { false };
        let result = a.wrapping_shl(count) & m;
        self.flags.cf = carry;
        self.flags.zf = result == 0;
        self.flags.sf = result & sign != 0;
        self.flags.pf = parity(result);
        self.flags.of = (result & sign != 0) != carry;
        result
    }

    /// Double precision shift left (SHLD): shifts `dest` left by `count`,
    /// pulling upper bits of `src` into the low end.
    pub fn alu_shld(&mut self, dest: u32, src: u32, count: u32, size: u8) -> u32 {
        let count = count & 31;
        let m = mask(size);
        let dest = dest & m;
        if count == 0 {
            return dest;
        }
        let sign = sign_bit(size);
        let (result, carry) = if size == 2 {
            let bits = 16u32;
            let src = src & 0xffff;
            if count <= bits {
                let carry = ((dest >> (bits - count)) & 1) != 0;
                let value = (((dest as u64) << count) | ((src as u64) >> (bits - count))) as u32;
                (value & m, carry)
            } else {
                let shift = count - bits;
                let carry = ((src >> (bits - shift)) & 1) != 0;
                let value = (src << shift) & m;
                (value, carry)
            }
        } else {
            let carry = ((dest >> (32 - count)) & 1) != 0;
            let value = dest.wrapping_shl(count) | src.wrapping_shr(32 - count);
            (value, carry)
        };
        self.flags.cf = carry;
        self.flags.zf = result == 0;
        self.flags.sf = result & sign != 0;
        self.flags.pf = parity(result);
        self.flags.of = (result & sign != 0) != (dest & sign != 0);
        result
    }

    /// Loads from ESI into AL/AX/EAX and steps ESI (LODSB/LODSW/LODSD).
    /// Updates ECX only when `repeated` is true.
    pub fn string_load(&mut self, size: u8, count: u32, repeated: bool) {
        let step = size as u32;
        let direction = if self.flags.df { -1i64 } else { 1 };
        let iters = if repeated { count } else { 1 };
        for _ in 0..iters {
            let source = self.r(Reg::Esi);
            match size {
                1 => {
                    let byte = self.mem.read_u8(source);
                    self.sr8(Reg::Eax, byte);
                }
                2 => {
                    let half = self.mem.read_u16(source);
                    self.sr16(Reg::Eax, half);
                }
                _ => {
                    let word = self.mem.read_u32(source);
                    self.sr(Reg::Eax, word);
                }
            }
            self.sr(Reg::Esi, (source as i64 + direction * step as i64) as u32);
        }
        if repeated {
            self.sr(Reg::Ecx, self.r(Reg::Ecx).wrapping_sub(count));
        }
    }

    /// MMX signed 32-bit packed greater-than comparison (PCMPGTD).
    pub fn mmx_pcmpgtd(&mut self, dst: usize, rhs: u64) {
        let lhs = self.mmx[dst % 8];
        let lo = if (lhs as u32 as i32) > (rhs as u32 as i32) {
            0xffff_ffffu64
        } else {
            0u64
        };
        let hi = if ((lhs >> 32) as u32 as i32) > ((rhs >> 32) as u32 as i32) {
            0xffff_ffffu64
        } else {
            0u64
        };
        self.mmx[dst % 8] = lo | (hi << 32);
    }

    pub fn alu_shr(&mut self, a: u32, count: u32, size: u8) -> u32 {
        let count = count & 31;
        if count == 0 {
            return a & mask(size);
        }
        let m = mask(size);
        let sign = sign_bit(size);
        let a = a & m;
        let carry = (a >> (count - 1)) & 1 == 1;
        let result = (a >> count) & m;
        self.flags.cf = carry;
        self.flags.zf = result == 0;
        self.flags.sf = result & sign != 0;
        self.flags.pf = parity(result);
        self.flags.of = a & sign != 0;
        result
    }

    pub fn alu_sar(&mut self, a: u32, count: u32, size: u8) -> u32 {
        let count = count & 31;
        if count == 0 {
            return a & mask(size);
        }
        let m = mask(size);
        let sign = sign_bit(size);
        let a = a & m;
        let signed = (a as i32) << (32 - size as u32 * 8) >> (32 - size as u32 * 8);
        let carry = (signed >> (count - 1)) & 1 == 1;
        let result = ((signed >> count) as u32) & m;
        self.flags.cf = carry;
        self.flags.zf = result == 0;
        self.flags.sf = result & sign != 0;
        self.flags.pf = parity(result);
        self.flags.of = false;
        result
    }

    /// The signed multiply. The flags say whether the product fits.
    pub fn alu_imul(&mut self, a: u32, b: u32, size: u8) -> u32 {
        let a = a as i32 as i64;
        let b = b as i32 as i64;
        let product = a * b;
        let result = (product as u32) & mask(size);
        self.flags.cf = product != result as i64;
        self.flags.of = self.flags.cf;
        self.flags.zf = result == 0;
        self.flags.sf = result & sign_bit(size) != 0;
        self.flags.pf = parity(result);
        result
    }

    /// Moves a single element and steps both pointers without changing ECX.
    pub fn string_move_one(&mut self, size: u8) {
        let step = size as u32;
        let direction = if self.flags.df { -1i64 } else { 1 };
        let source = self.r(Reg::Esi);
        let target = self.r(Reg::Edi);
        match size {
            1 => {
                let byte = self.mem.read_u8(source);
                self.mem.write_u8(target, byte);
            }
            2 => {
                let half = self.mem.read_u16(source);
                self.mem.write_u16(target, half);
            }
            _ => {
                let word = self.mem.read_u32(source);
                self.mem.write_u32(target, word);
            }
        }
        self.sr(Reg::Esi, (source as i64 + direction * step as i64) as u32);
        self.sr(Reg::Edi, (target as i64 + direction * step as i64) as u32);
    }

    /// The move of the processor: copies bytes and steps both pointers.
    pub fn string_move(&mut self, size: u8, count: u32) {
        for _ in 0..count {
            self.string_move_one(size);
        }
        self.sr(Reg::Ecx, self.r(Reg::Ecx).wrapping_sub(count));
    }

    /// Stores a single element and steps EDI without changing ECX.
    pub fn string_store_one(&mut self, size: u8, value: u32) {
        let step = size as u32;
        let direction = if self.flags.df { -1i64 } else { 1 };
        let target = self.r(Reg::Edi);
        match size {
            1 => self.mem.write_u8(target, value as u8),
            2 => self.mem.write_u16(target, value as u16),
            _ => self.mem.write_u32(target, value),
        }
        self.sr(Reg::Edi, (target as i64 + direction * step as i64) as u32);
    }

    /// The store of the processor: writes a value and steps the pointer.
    pub fn string_store(&mut self, size: u8, count: u32, value: u32) {
        for _ in 0..count {
            self.string_store_one(size, value);
        }
        self.sr(Reg::Ecx, self.r(Reg::Ecx).wrapping_sub(count));
    }

    /// The division of the processor: edx:eax by a divisor.
    ///
    /// The quotient goes to eax and the remainder to edx. A division that
    /// does not fit is an error, and the flags say so.
    pub fn alu_div(&mut self, divisor: u32, signed: bool) {
        let dividend = ((self.r(Reg::Edx) as u64) << 32) | self.r(Reg::Eax) as u64;
        if divisor == 0 {
            self.flags.cf = true;
            self.flags.of = true;
            return;
        }
        let result = if signed {
            let value = dividend as i64;
            let divisor = divisor as i32 as i64;
            value.checked_div(divisor).and_then(|quotient| {
                i32::try_from(quotient).ok()
                    .map(|quotient| (quotient as u32, (value % divisor) as u32))
            })
        } else {
            let divisor = divisor as u64;
            u32::try_from(dividend / divisor).ok()
                .map(|quotient| (quotient, (dividend % divisor) as u32))
        };
        let Some((quotient, remainder)) = result else {
            self.flags.cf = true;
            self.flags.of = true;
            return;
        };
        self.sr(Reg::Eax, quotient);
        self.sr(Reg::Edx, remainder);
        self.flags.cf = false;
        self.flags.of = false;
    }

    /// The test of a bit: the carry flag says if the bit was set.
    pub fn bit_test(&mut self, value: u32, bit: u32) -> bool {
        let set = (value >> (bit & 31)) & 1 == 1;
        self.flags.cf = set;
        set
    }

    /// The set of a bit: it returns the value with the bit on.
    pub fn bit_set(&mut self, value: u32, bit: u32) -> u32 {
        let set = (value >> (bit & 31)) & 1 == 1;
        self.flags.cf = set;
        value | (1 << (bit & 31))
    }

    /// The scan of a string: it looks for a byte in the memory.
    ///
    /// The mode says when the walk stops: 0 after one byte, 1 while the
    /// bytes are equal, 2 while they are different.
    pub fn string_scan(&mut self, size: u8, count: u32, value: u32, mode: u8) {
        if count == 0 {
            return;
        }
        let step = size as u32;
        let direction = if self.flags.df { -1i64 } else { 1 };
        let mut left = count;
        loop {
            let target = self.r(Reg::Edi);
            let memory = match size {
                1 => self.mem.read_u8(target) as u32,
                2 => self.mem.read_u16(target) as u32,
                _ => self.mem.read_u32(target),
            };
            self.alu_sub(memory, value, size, false);
            self.sr(Reg::Edi, (target as i64 + direction * step as i64) as u32);
            left = left.wrapping_sub(1);
            if mode != 0 {
                self.sr(Reg::Ecx, left);
            }
            if left == 0 || mode == 0 {
                break;
            }
            let equal = self.flags.zf;
            if mode == 1 && !equal {
                break;
            }
            if mode == 2 && equal {
                break;
            }
        }
    }

    /// The flags in the byte of the flags of the processor.
    pub fn flags_to_ah(&self) -> u8 {
        let mut ah = 0u8;
        if self.flags.cf {
            ah |= 0x01;
        }
        if self.flags.pf {
            ah |= 0x04;
        }
        if self.flags.af {
            ah |= 0x10;
        }
        if self.flags.zf {
            ah |= 0x40;
        }
        if self.flags.sf {
            ah |= 0x80;
        }
        ah
    }

    /// Takes the flags out of the byte of the flags of the processor.
    pub fn flags_from_ah(&mut self, ah: u8) {
        self.flags.cf = ah & 0x01 != 0;
        self.flags.pf = ah & 0x04 != 0;
        self.flags.af = ah & 0x10 != 0;
        self.flags.zf = ah & 0x40 != 0;
        self.flags.sf = ah & 0x80 != 0;
    }

    /// The flags in a word, the way they are pushed on the stack.
    pub fn flags_word(&self) -> u32 {
        let mut word = 0u32;
        if self.flags.cf {
            word |= 0x0000_0001;
        }
        if self.flags.pf {
            word |= 0x0000_0004;
        }
        if self.flags.af {
            word |= 0x0000_0010;
        }
        if self.flags.zf {
            word |= 0x0000_0040;
        }
        if self.flags.sf {
            word |= 0x0000_0080;
        }
        if self.flags.tf {
            word |= 0x0000_0100;
        }
        if self.flags.df {
            word |= 0x0000_0400;
        }
        if self.flags.of {
            word |= 0x0000_0800;
        }
        word
    }

    /// Takes the flags out of a word.
    pub fn flags_from_word(&mut self, word: u32) {
        self.flags.cf = word & 0x0000_0001 != 0;
        self.flags.pf = word & 0x0000_0004 != 0;
        self.flags.af = word & 0x0000_0010 != 0;
        self.flags.zf = word & 0x0000_0040 != 0;
        self.flags.sf = word & 0x0000_0080 != 0;
        self.flags.tf = word & 0x0000_0100 != 0;
        self.flags.df = word & 0x0000_0400 != 0;
        self.flags.of = word & 0x0000_0800 != 0;
    }

    /// The product of two numbers with their sign: the low half and the
    /// high half.
    pub fn alu_imul_wide(&mut self, a: u32, b: u32) -> (u32, u32) {
        let product = (a as i32 as i64) * (b as i32 as i64);
        let low = product as u32;
        let high = (product >> 32) as u32;
        // The sign of the result has to fill the high half.
        let expected = if product < 0 { 0xffff_ffff } else { 0 };
        self.flags.cf = high != expected;
        self.flags.of = self.flags.cf;
        (low, high)
    }

    /// The product of two numbers: the low half and the high half.
    pub fn alu_mul_wide(&mut self, a: u32, b: u32) -> (u32, u32) {
        let product = (a as u64) * (b as u64);
        let low = product as u32;
        let high = (product >> 32) as u32;
        self.flags.cf = high != 0;
        self.flags.of = high != 0;
        (low, high)
    }

    /// The turn to the left: the bits that come out on the right go in
    /// on the left.
    pub fn alu_rol(&mut self, a: u32, count: u32, size: u8) -> u32 {
        let m = mask(size);
        let bits = size as u32 * 8;
        let count = count % bits;
        let a = a & m;
        if count == 0 {
            return a;
        }
        let result = ((a << count) | (a >> (bits - count))) & m;
        self.flags.cf = result & 1 != 0;
        self.flags.zf = result == 0;
        self.flags.sf = result & sign_bit(size) != 0;
        self.flags.pf = parity(result);
        result
    }

    /// The turn to the right: the bits that come out on the left go in
    /// on the right.
    pub fn alu_ror(&mut self, a: u32, count: u32, size: u8) -> u32 {
        let m = mask(size);
        let bits = size as u32 * 8;
        let count = count % bits;
        let a = a & m;
        if count == 0 {
            return a;
        }
        let result = ((a >> count) | (a << (bits - count))) & m;
        self.flags.cf = result & (1 << (bits - 1)) != 0;
        self.flags.zf = result == 0;
        self.flags.sf = result & sign_bit(size) != 0;
        self.flags.pf = parity(result);
        result
    }

    /// The turn to the right through the carry: the bit that comes out
    /// on the right goes into the carry, and the carry goes in on the
    /// left.
    pub fn alu_rcr(&mut self, a: u32, count: u32, size: u8) -> u32 {
        let m = mask(size);
        let bits = size as u32 * 8;
        let mut count = count & 31;
        if count == 0 {
            count = bits;
        }
        let mut value = a & m;
        for _ in 0..count {
            let carry = self.flags.cf;
            self.flags.cf = value & 1 != 0;
            value = (value >> 1) | if carry { 1 << (bits - 1) } else { 0 };
            value &= m;
        }
        self.flags.of = (value & sign_bit(size) != 0) != (a & sign_bit(size) != 0);
        value
    }

    /// The turn to the left through the carry.
    pub fn alu_rcl(&mut self, a: u32, count: u32, size: u8) -> u32 {
        let m = mask(size);
        let bits = size as u32 * 8;
        let mut count = count & 31;
        if count == 0 {
            count = bits;
        }
        let mut value = a & m;
        for _ in 0..count {
            let carry = self.flags.cf;
            self.flags.cf = value & sign_bit(size) != 0;
            value = (value << 1) | u32::from(carry);
            value &= m;
        }
        self.flags.of = (value & sign_bit(size) != 0) != (a & sign_bit(size) != 0);
        value
    }

    /// The step of a loop: it takes one off the counter and says if the
    /// loop goes on.
    pub fn loop_step(&mut self) -> bool {
        let value = self.r(Reg::Ecx).wrapping_sub(1);
        self.sr(Reg::Ecx, value);
        value != 0
    }

    /// The compare of two strings with repeat: it stops at the first
    /// difference, and the zero flag says if they were equal.
    pub fn string_compare_repeat(&mut self, size: u8, count: u32, mode: u8) {
        if count == 0 {
            return;
        }
        let step = size as u32;
        let direction = if self.flags.df { -1i64 } else { 1 };
        let mut left = count;
        loop {
            let source = self.r(Reg::Esi);
            let target = self.r(Reg::Edi);
            let byte = match size {
                1 => self.mem.read_u8(source) as u32,
                2 => self.mem.read_u16(source) as u32,
                _ => self.mem.read_u32(source),
            };
            let other = match size {
                1 => self.mem.read_u8(target) as u32,
                2 => self.mem.read_u16(target) as u32,
                _ => self.mem.read_u32(target),
            };
            self.alu_sub(byte, other, size, false);
            self.sr(Reg::Esi, (source as i64 + direction * step as i64) as u32);
            self.sr(Reg::Edi, (target as i64 + direction * step as i64) as u32);
            left = left.wrapping_sub(1);
            if mode != 0 {
                self.sr(Reg::Ecx, left);
            }
            if left == 0 || mode == 0 {
                break;
            }
            let equal = self.flags.zf;
            if mode == 1 && !equal {
                break;
            }
            if mode == 2 && equal {
                break;
            }
        }
    }
}

/// Where a translated block goes next.
#[derive(Clone, Copy, Debug)]
pub enum Flow {
    /// The next block to run.
    Next(u32),
    /// The address the guest returns to.
    Return(u32),
    /// An exception has been taken: the game goes on where the handler
    /// of it says.
    Redirect,
}

/// The language the game speaks, as the launcher asked for it.
///
/// The launcher gives it with TRIVARDA_GAME_LANGUAGE; without it the
/// game speaks English, the language of the copy of GOG.
pub fn game_language() -> &'static str {
    static LANGUAGE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    LANGUAGE.get_or_init(|| {
        let asked = std::env::var("TRIVARDA_GAME_LANGUAGE").unwrap_or_default();
        crate::registry::language_code(&asked).to_string()
    })
}

/// The folder where the launcher keeps the data of the game.
///
/// The launcher of the player gives its own folder with RECOMPLAUNCHER_DATA;
/// our launcher gives the same folder with RECOMP_DATA_DIR.
pub fn data_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("RECOMP_DATA_DIR")
        .or_else(|| std::env::var_os("RECOMPLAUNCHER_DATA"))
        .map(std::path::PathBuf::from)
}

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
        let buf = self.extra.as_mut().unwrap();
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

/// Stops the game where the recompiler did not get it right yet.
pub fn unsupported(addr: u32) -> ! {
    panic!("unsupported instruction at 0x{addr:08X}");
}

/// Stops the game when it asks for more memory than there is, and
/// says who asked and how it got there.
pub fn no_room(cpu: &Cpu, size: u32, who: &str) -> ! {
    let mut chain = Vec::new();
    for step in 0..8 {
        let value = cpu.mem.read_u32(cpu.r(Reg::Esp) + 4 * step);
        chain.push(format!("0x{value:08X}"));
    }
    panic!(
        "{who} asks {size} bytes, room left {}; stack: {}",
        cpu.mem.room(),
        chain.join(", ")
    );
}

/// Stops the game and says how it got there: the stack holds the
/// addresses the guest returns to, the nearest one first.
pub fn unsupported_at(cpu: &Cpu, addr: u32) -> ! {
    let mut chain = Vec::new();
    for step in 0..8 {
        let value = cpu.mem.read_u32(cpu.r(Reg::Esp) + 4 * step);
        chain.push(format!("0x{value:08X}"));
    }
    panic!(
        "unsupported instruction at 0x{addr:08X}, stack: {}, last: {}",
        chain.join(", "),
        history()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu() -> Cpu {
        Cpu::new(0x0040_0000, 0x0100_0000)
    }

    #[test]
    fn signed_division_preserves_negative_terrain_steps() {
        let mut cpu = cpu();
        // CDQ; IDIV is used by the terrain rasterizer for signed increments.
        cpu.sr(Reg::Edx, u32::MAX);
        cpu.sr(Reg::Eax, (-2048i32) as u32);
        cpu.alu_div(9, true);
        assert_eq!(cpu.r(Reg::Eax) as i32, -227);
        assert_eq!(cpu.r(Reg::Edx) as i32, -5);
    }

    #[test]
    fn signed_division_uses_full_double_width_dividend() {
        let mut cpu = cpu();
        cpu.sr(Reg::Edx, 1);
        cpu.sr(Reg::Eax, 0);
        cpu.alu_div(4, true);
        assert_eq!(cpu.r(Reg::Eax), 0x4000_0000);
        assert_eq!(cpu.r(Reg::Edx), 0);
    }

    #[test]
    fn signed_division_rejects_both_widths_of_positive_overflow() {
        for (high, low, divisor) in [
            (0, 0x8000_0000, 1),
            (u32::MAX, 0x8000_0000, u32::MAX),
            (0x8000_0000, 0, u32::MAX),
        ] {
            let mut cpu = cpu();
            cpu.sr(Reg::Edx, high);
            cpu.sr(Reg::Eax, low);
            cpu.alu_div(divisor, true);
            assert!(cpu.flags.cf && cpu.flags.of);
            assert_eq!(cpu.r(Reg::Eax), low);
            assert_eq!(cpu.r(Reg::Edx), high);
        }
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

    #[test]
    fn a_buffer_of_sound_gives_the_game_the_place_to_write_its_samples() {
        // The game makes a buffer of sound and asks where to write its
        // samples: the object and the place are there, and no sound is
        // heard.
        let mut cpu = cpu();
        register_symbol("sb:11", 0x7FFF_0002);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let desc = 0x0041_0000;
        cpu.mem.write_u32(desc + 8, 100);
        let out = 0x0041_0100;
        // CreateSoundBuffer(this, desc, &buffer, 0)
        for value in [0u32, out, desc, 0x0041_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dsound::ds_method(&mut cpu, 3), 0x0040_0001);
        let object = cpu.mem.read_u32(out);
        assert_ne!(object, 0);
        let vtable = cpu.mem.read_u32(object);
        assert_eq!(cpu.mem.read_u32(vtable + 11 * 4), 0x7FFF_0002);
        // Lock(this, 0, 100, &place, &size, 0, 0, 0)
        for value in [0u32, 0, 0, 0x0041_0118, 0x0041_0120, 100, 0, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0002);
        assert_eq!(dsound::buffer_method(&mut cpu, 11), 0x0040_0002);
        assert_ne!(cpu.mem.read_u32(0x0041_0120), 0);
        assert_eq!(cpu.mem.read_u32(0x0041_0118), 100);
    }

    #[test]
    fn the_object_of_directplay_answers_its_methods() {
        // The game makes the object of DirectPlay and asks which
        // connections there are: there are none, and the call works.
        let mut cpu = cpu();
        register_symbol("dp:2", 0x7FFF_0003);
        register_symbol("dp:35", 0x7FFF_0004);
        let object = dplay::new_object(&mut cpu);
        let vtable = cpu.mem.read_u32(object);
        assert_eq!(cpu.mem.read_u32(vtable + 2 * 4), 0x7FFF_0003);
        assert_eq!(cpu.mem.read_u32(vtable + 35 * 4), 0x7FFF_0004);
        cpu.sr(Reg::Esp, 0x0050_0000);
        // EnumConnections(this, 0, 0, 0, 0)
        for value in [0u32, 0, 0, 0, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dplay::dp_method(&mut cpu, 35), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), 0);
    }

    #[test]
    fn the_network_of_directplay_has_no_message_to_give() {
        // The game asks DirectPlay for a message: there is none, and
        // the answer is the one of Windows, or the game takes the
        // buffer for a message of an unknown player and asks again.
        let mut cpu = cpu();
        register_symbol("dp:25", 0x7FFF_0006);
        let object = dplay::new_object(&mut cpu);
        let vtable = cpu.mem.read_u32(object);
        assert_eq!(cpu.mem.read_u32(vtable + 25 * 4), 0x7FFF_0006);
        cpu.sr(Reg::Esp, 0x0050_0000);
        // Receive(this, &from, &to, 0, data, &size)
        for value in [0u32, 0, 0, 0, 0x0041_0000, 0x0041_0100, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dplay::dp_method(&mut cpu, 25), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), 0x8877_00BE);
    }

    #[test]
    fn the_network_of_directplay_says_that_no_message_waits() {
        // The game asks how many messages wait: the answer is written in
        // the place it gives, or the game reads the stack around it and
        // asks for messages for ever.
        let mut cpu = cpu();
        let object = dplay::new_object(&mut cpu);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let count = 0x0041_0000;
        cpu.mem.write_u32(count, 0xDEAD_BEEF);
        // GetMessageCount(this, 0, &count)
        for value in [count, 0, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dplay::dp_method(&mut cpu, 17), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), 0);
        assert_eq!(cpu.mem.read_u32(count), 0);
    }

    #[test]
    fn directplay_reports_that_a_standalone_game_has_no_lobby_settings() {
        let mut cpu = cpu();
        let lobby = dplay::new_lobby_object(&mut cpu);
        let stack = 0x0050_0000;
        let settings = 0x0041_0000;
        let size = 0x0041_1000;
        for (buffer, room) in [(settings, 1024), (0, 0)] {
            cpu.sr(Reg::Esp, stack);
            cpu.mem.write_u32(settings, 0xDEAD_BEEF);
            cpu.mem.write_u32(size, room);
            // GetConnectionSettings(this, current application, buffer, &size).
            for value in [size, buffer, 0, lobby] {
                cpu.push_u32(value);
            }
            cpu.push_u32(0x0040_0001);
            assert_eq!(dplay::dpl_method(&mut cpu, 8), 0x0040_0001);
            assert_eq!(cpu.r(Reg::Eax), 0x8877_042E);
            assert_eq!(cpu.r(Reg::Esp), stack);
            assert_eq!(cpu.mem.read_u32(settings), 0xDEAD_BEEF);
            assert_eq!(cpu.mem.read_u32(size), room);
        }
    }

    #[test]
    fn the_lobby_of_directplay_hands_the_game_the_object_to_play_with() {
        // The lobby connects the game to DirectPlay: the interface it
        // gives back is an object whose table answers the calls.
        let mut cpu = cpu();
        register_symbol("dp:3", 0x7FFF_0011);
        let lobby = dplay::new_lobby_object(&mut cpu);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let out = 0x0041_0000;
        // Connect(this, 0, &object, 0)
        for value in [0u32, out, 0, lobby] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dplay::dpl_method(&mut cpu, 3), 0x0040_0001);
        assert_eq!(cpu.r(Reg::Eax), 0);
        let object = cpu.mem.read_u32(out);
        assert_ne!(object, 0);
        let vtable = cpu.mem.read_u32(object);
        assert_eq!(cpu.mem.read_u32(vtable + 3 * 4), 0x7FFF_0011);
    }

    #[test]
    fn the_device_of_directinput_says_that_nothing_was_pressed() {
        // The game makes the object of DirectInput and the device of the
        // mouse: there is no mouse, and every call works anyway.
        let mut cpu = cpu();
        register_symbol("di:3", 0x7FFF_0005);
        register_symbol("didev:10", 0x7FFF_0006);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let out = 0x0041_0000;
        // DirectInputCreateA(hinst, version, &object, 0)
        for value in [0u32, out, 0x300, 0x0041_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        assert_eq!(dinput::direct_input_create(&mut cpu), 0x0040_0001);
        let object = cpu.mem.read_u32(out);
        assert_ne!(object, 0);
        let vtable = cpu.mem.read_u32(object);
        assert_eq!(cpu.mem.read_u32(vtable + 3 * 4), 0x7FFF_0005);
        // CreateDevice(this, &guid, &device, 0)
        let dev = 0x0041_0100;
        for value in [0u32, dev, 0x0041_0210, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0002);
        assert_eq!(dinput::di_method(&mut cpu, 3), 0x0040_0002);
        let device = cpu.mem.read_u32(dev);
        assert_ne!(device, 0);
        let table = cpu.mem.read_u32(device);
        assert_eq!(cpu.mem.read_u32(table + 10 * 4), 0x7FFF_0006);
        // GetDeviceData(this, 16, events, &count, 0)
        let count = 0x0041_0120;
        cpu.mem.write_u32(count, 7);
        for value in [0u32, count, 0x0041_0140, 16, device] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0003);
        assert_eq!(dinput::device_method(&mut cpu, 10), 0x0040_0003);
        assert_eq!(cpu.mem.read_u32(count), 0);
    }

    #[test]
    fn the_mouse_of_directinput_reports_its_movements() {
        // The game reads the mouse through the buffered device: the X and Y
        // movements since the last read, as DIDEVICEOBJECTDATA of 16 bytes.
        let mut cpu = cpu();
        register_symbol("di:3", 0x7FFF_0005);
        register_symbol("didev:10", 0x7FFF_0006);
        cpu.sr(Reg::Esp, 0x0050_0000);
        let out = 0x0041_0000;
        for value in [0u32, out, 0x300, 0x0041_0200] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0001);
        dinput::direct_input_create(&mut cpu);
        let object = cpu.mem.read_u32(out);
        let dev = 0x0041_0100;
        for value in [0u32, dev, 0x0041_0210, object] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0002);
        dinput::di_method(&mut cpu, 3);
        let device = cpu.mem.read_u32(dev);
        // The mouse starts at (320, 240): this move is +10 on both axes.
        cpu.window.move_mouse(330, 250);
        let events = 0x0041_0140;
        let count = 0x0041_0120;
        // The peek of the game: no buffer, -1 as count, DIGDD_PEEK.
        cpu.mem.write_u32(count, 0xffff_ffff);
        for value in [1u32, count, 0, 16, device] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0004);
        assert_eq!(dinput::device_method(&mut cpu, 10), 0x0040_0004);
        assert_eq!(cpu.mem.read_u32(count), 2);
        // The read takes the two events away: X at dwOfs 0, Y at dwOfs 4.
        cpu.mem.write_u32(count, 2);
        for value in [0u32, count, events, 16, device] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0005);
        assert_eq!(dinput::device_method(&mut cpu, 10), 0x0040_0005);
        assert_eq!(cpu.mem.read_u32(count), 2);
        assert_eq!(cpu.mem.read_u32(events), 0);
        assert_eq!(cpu.mem.read_u32(events + 4), 10);
        assert_eq!(cpu.mem.read_u32(events + 16), 4);
        assert_eq!(cpu.mem.read_u32(events + 20), 10);
        cpu.mem.write_u32(count, 2);
        for value in [0u32, count, events, 16, device] {
            cpu.push_u32(value);
        }
        cpu.push_u32(0x0040_0006);
        assert_eq!(dinput::device_method(&mut cpu, 10), 0x0040_0006);
        assert_eq!(cpu.mem.read_u32(count), 0);
    }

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
    fn the_window_keeps_what_the_game_puts_in_it() {
        // The game puts a value with its window and finds it again: this
        // is how its window procedure knows which object it belongs to.
        let mut cpu = cpu();
        let window = cpu.window.create_window("S3");
        assert_eq!(cpu.window.get_long(window), 0);
        assert_eq!(cpu.window.set_long(window, 0x0041_0000), 0);
        assert_eq!(cpu.window.get_long(window), 0x0041_0000);
        assert_eq!(cpu.window.set_long(window, 0x0041_0100), 0x0041_0000);
    }

    #[test]
    fn add_sets_carry_and_zero() {
        let mut cpu = cpu();
        let result = cpu.alu_add(0xffff_ffff, 1, 4, false);
        assert_eq!(result, 0);
        assert!(cpu.flags.cf);
        assert!(cpu.flags.zf);
    }

    #[test]
    fn rcr_takes_the_carry_in() {
        let mut cpu = cpu();
        cpu.flags.cf = true;
        let result = cpu.alu_rcr(0x8000_0000, 1, 4);
        assert_eq!(result, 0xC000_0000);
        assert!(!cpu.flags.cf);
    }

    #[test]
    fn scan_stops_at_the_end_of_the_string() {
        let mut cpu = cpu();
        cpu.mem.write_bytes(0x0050_0000, b"abc\0");
        cpu.sr(Reg::Edi, 0x0050_0000);
        cpu.sr(Reg::Ecx, 0xffff_ffff);
        cpu.sr8(Reg::Eax, 0);
        // repne scasb: it walks until the byte it looks for.
        cpu.string_scan(1, cpu.r(Reg::Ecx), 0, 2);
        assert_eq!(cpu.r(Reg::Edi), 0x0050_0004);
        assert_eq!(cpu.r(Reg::Ecx), 0xffff_fffb);
    }

    #[test]
    fn sub_borrows() {
        let mut cpu = cpu();
        let result = cpu.alu_sub(1, 2, 4, false);
        assert_eq!(result, u32::MAX);
        assert!(cpu.flags.cf);
    }

    #[test]
    fn a_byte_add_keeps_the_rest_of_the_register() {
        let mut cpu = cpu();
        cpu.sr(Reg::Eax, 0x1234_5600);
        let result = cpu.alu_add(0xff, 1, 1, false);
        assert_eq!(result, 0);
        assert!(cpu.flags.zf);
    }

    #[test]
    fn shift_counts_are_masked() {
        let mut cpu = cpu();
        let result = cpu.alu_shl(1, 33, 4);
        assert_eq!(result, 2);
    }

    #[test]
    fn shld_shifts_across_operands_and_respects_zero_count() {
        let mut cpu = cpu();
        let value = cpu.alu_shld(0x1234_5678, 0xABCD_EF01, 11, 4);
        assert_eq!(value, (0x1234_5678u32 << 11) | (0xABCD_EF01u32 >> 21));
        assert!(cpu.flags.cf);
        let unchanged = cpu.alu_shld(0xDEAD_BEEF, 0xFFFF_FFFF, 32, 4);
        assert_eq!(unchanged, 0xDEAD_BEEF);
        let half = cpu.alu_shld(0x1234, 0xF000, 4, 2);
        assert_eq!(half, 0x234F);
        assert!(cpu.flags.cf);
    }

    #[test]
    fn string_load_handles_plain_and_df_backward() {
        let mut cpu = cpu();
        cpu.mem.write_u32(0x0050_1000, 0x1122_3344);
        cpu.mem.write_u32(0x0050_1004, 0x5566_7788);
        cpu.sr(Reg::Esi, 0x0050_1000);
        cpu.sr(Reg::Ecx, 99);
        cpu.string_load(4, 1, false);
        assert_eq!(cpu.r(Reg::Eax), 0x1122_3344);
        assert_eq!(cpu.r(Reg::Esi), 0x0050_1004);
        assert_eq!(cpu.r(Reg::Ecx), 99);

        cpu.flags.df = true;
        cpu.string_load(4, 1, false);
        assert_eq!(cpu.r(Reg::Eax), 0x5566_7788);
        assert_eq!(cpu.r(Reg::Esi), 0x0050_1000);
        assert_eq!(cpu.r(Reg::Ecx), 99);
    }

    #[test]
    fn mmx_pcmpgtd_compares_signed_dwords() {
        let mut cpu = cpu();
        cpu.mmx[3] = ((-1i32 as u32) as u64) | ((5u64) << 32);
        let rhs = ((0i32 as u32) as u64) | (((-2i32 as u32) as u64) << 32);
        cpu.mmx_pcmpgtd(3, rhs);
        assert_eq!(cpu.mmx[3], 0xffff_ffff_0000_0000);
    }

    #[test]
    fn a_string_move_copies_and_steps() {
        let mut cpu = cpu();
        cpu.mem.write_bytes(0x0050_1000, b"abcd");
        cpu.sr(Reg::Esi, 0x0050_1000);
        cpu.sr(Reg::Edi, 0x0050_2000);
        cpu.sr(Reg::Ecx, 4);
        cpu.string_move(1, 4);
        assert_eq!(cpu.mem.read_cstr(0x0050_2000, 8), "abcd");
        assert_eq!(cpu.r(Reg::Ecx), 0);
        assert_eq!(cpu.r(Reg::Edi), 0x0050_2004);
    }

    #[test]
    fn non_rep_string_ops_preserve_ecx() {
        let mut cpu = cpu();
        cpu.mem.write_bytes(0x0050_1000, b"XY");
        cpu.mem.write_bytes(0x0050_2000, b"XZ");
        cpu.sr(Reg::Ecx, 0x1234_5678);

        cpu.sr(Reg::Esi, 0x0050_1000);
        cpu.sr(Reg::Edi, 0x0050_3000);
        cpu.string_move_one(1);
        assert_eq!(cpu.mem.read_u8(0x0050_3000), b'X');
        assert_eq!(cpu.r(Reg::Esi), 0x0050_1001);
        assert_eq!(cpu.r(Reg::Edi), 0x0050_3001);
        assert_eq!(cpu.r(Reg::Ecx), 0x1234_5678);

        cpu.sr(Reg::Edi, 0x0050_3000);
        cpu.string_store_one(2, 0xBEEF);
        assert_eq!(cpu.mem.read_u16(0x0050_3000), 0xBEEF);
        assert_eq!(cpu.r(Reg::Edi), 0x0050_3002);
        assert_eq!(cpu.r(Reg::Ecx), 0x1234_5678);

        cpu.sr(Reg::Edi, 0x0050_1000);
        cpu.string_scan(1, 1, b'X' as u32, 0);
        assert!(cpu.flags.zf);
        assert_eq!(cpu.r(Reg::Edi), 0x0050_1001);
        assert_eq!(cpu.r(Reg::Ecx), 0x1234_5678);

        cpu.sr(Reg::Esi, 0x0050_1000);
        cpu.sr(Reg::Edi, 0x0050_2000);
        cpu.string_compare_repeat(1, 1, 0);
        assert!(cpu.flags.zf);
        assert_eq!(cpu.r(Reg::Esi), 0x0050_1001);
        assert_eq!(cpu.r(Reg::Edi), 0x0050_2001);
        assert_eq!(cpu.r(Reg::Ecx), 0x1234_5678);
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
    fn the_stack_of_the_numbers_keeps_its_order() {
        let mut cpu = cpu();
        cpu.fpu.push(1.0);
        cpu.fpu.push(2.0);
        assert_eq!(cpu.fpu.st(0), 2.0);
        assert_eq!(cpu.fpu.st(1), 1.0);
        assert_eq!(cpu.fpu.pop(), 2.0);
        assert_eq!(cpu.fpu.st(0), 1.0);
        cpu.fpu.set(1, 9.0);
        assert_eq!(cpu.fpu.st(1), 9.0);
    }

    #[test]
    fn the_flags_go_in_and_out_of_the_byte() {
        let mut machine = cpu();
        machine.flags.zf = true;
        machine.flags.sf = true;
        machine.flags.cf = true;
        let byte = machine.flags_to_ah();
        assert_eq!(byte, 0xc1);
        let mut other = cpu();
        other.flags_from_ah(byte);
        assert!(other.flags.zf && other.flags.sf && other.flags.cf);
    }

    #[test]
    fn the_product_of_two_numbers_has_two_halves() {
        let mut cpu = cpu();
        // The product does not fit in thirty-two bits: the flag says so.
        let (low, high) = cpu.alu_imul_wide(0x4000_0000, 4);
        assert_eq!(low, 0);
        assert_eq!(high, 1);
        assert!(cpu.flags.cf);
        // And here it fits.
        let (low, high) = cpu.alu_imul_wide(0xffff_ffff, 2);
        assert_eq!(low, 0xffff_fffe);
        assert_eq!(high, 0xffff_ffff);
        assert!(!cpu.flags.cf);
        let (low, high) = cpu.alu_mul_wide(0x0001_0000, 0x0001_0000);
        assert_eq!(low, 0);
        assert_eq!(high, 1);
    }

    #[test]
    fn memory_is_little_endian() {
        let mut cpu = cpu();
        cpu.mw(0x0050_1000, 0x1122_3344);
        assert_eq!(cpu.mem.read_u8(0x0050_1000), 0x44);
        assert_eq!(cpu.mem.read_u32(0x0050_1000), 0x1122_3344);
    }

    #[test]
    #[should_panic(expected = "guest access out of range at 0x003FFFFC")]
    fn a_read_outside_the_memory_stops_with_its_address() {
        let cpu = cpu();
        let _ = cpu.mem.read_u8(0x003F_FFFC);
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
    fn memory_read_write_widths_round_trip() {
        let mut cpu = cpu();
        cpu.mem.write_u8(0x0050_1000, 0xAB);
        cpu.mem.write_u16(0x0050_1002, 0xCDEF);
        cpu.mem.write_u32(0x0050_1004, 0x1234_5678);
        cpu.mem.write_u64(0x0050_1008, 0x0102_0304_0506_0708);
        assert_eq!(cpu.mem.read_u8(0x0050_1000), 0xAB);
        assert_eq!(cpu.mem.read_u16(0x0050_1002), 0xCDEF);
        assert_eq!(cpu.mem.read_u32(0x0050_1004), 0x1234_5678);
        assert_eq!(cpu.mem.read_u64(0x0050_1008), 0x0102_0304_0506_0708);
    }

    #[test]
    #[should_panic(expected = "guest access out of range at 0xFFFFFFFF")]
    fn a_read_wrapping_end_of_u32_stops_with_its_address() {
        let cpu = cpu();
        let _ = cpu.mem.read_u32(0xFFFF_FFFF);
    }

    #[test]
    #[should_panic(expected = "guest access out of range at 0x013FFFFE")]
    fn a_read_crossing_memory_end_stops_with_its_address() {
        let cpu = cpu();
        let end = cpu.mem.base() + cpu.mem.size() as u32;
        let _ = cpu.mem.read_u32(end - 2);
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

    #[test]
    #[should_panic(expected = "the stack of the guest jumped to 0x00000000")]
    fn a_stack_pointer_outside_its_stack_stops_the_game() {
        let mut cpu = cpu();
        cpu.sr(Reg::Esp, 0);
    }
}
