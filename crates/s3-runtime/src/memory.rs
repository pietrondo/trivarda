//! The memory of the guest: the module it loaded, the heap of it and
//! the scratch area where the runtime puts the strings it hands out.

use super::*;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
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
        let bottom = top
            .checked_sub(size)
            .expect("no room for the stack of a thread");
        if bottom < self.base {
            panic!("no room for the stack of a thread");
        }
        self.thread_next = bottom
            .checked_sub(0x1000)
            .expect("no room for the stack of a thread");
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
        u16::from_le_bytes([self.data[offset], self.data[offset + 1]])
    }

    /// Reads eight bytes out of the guest memory.
    pub fn read_u64(&self, addr: u32) -> u64 {
        let offset = self.check(addr, 8);
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&self.data[offset..offset + 8]);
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
        u32::from_le_bytes([
            self.data[offset],
            self.data[offset + 1],
            self.data[offset + 2],
            self.data[offset + 3],
        ])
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
    /// shortcut: fixed 64 KiB bump area because guest code may retain returned pointers.
    pub fn alloc_string(&mut self, text: &str) -> u32 {
        let bytes = text.as_bytes();
        let addr = self.scratch_next;
        let end = bytes
            .len()
            .checked_add(1)
            .and_then(|len| u32::try_from(len).ok())
            .and_then(|len| addr.checked_add(len));
        if end.is_none_or(|end| end > self.scratch_end) {
            panic!("guest scratch area is full");
        }
        let end = end.unwrap();
        let mut strings = SCRATCH.lock().unwrap();
        strings.push((addr, text.to_string()));
        // Only the last ones are kept: the list is only for the fault.
        if strings.len() > 16 {
            strings.remove(0);
        }
        drop(strings);
        self.write_bytes(addr, bytes);
        self.write_u8(addr + bytes.len() as u32, 0);
        self.scratch_next = end;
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
        let align = align.max(1);
        let addr = self
            .heap_next
            .checked_add(align - 1)
            .map(|value| value & !(align - 1));
        let end = addr.and_then(|addr| addr.checked_add(size));
        let (Some(addr), Some(end)) = (addr, end) else {
            panic!(
                "guest heap is full: {size} bytes asked, room left {}",
                self.heap_end - self.heap_next
            );
        };
        if end > self.heap_end {
            panic!(
                "guest heap is full: {size} bytes asked, room left {}",
                self.heap_end - self.heap_next
            );
        }
        self.heap_next = end;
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


#[cfg(test)]
mod tests {
    use super::*;

    fn cpu() -> Cpu {
        Cpu::new(0x0040_0000, 0x0100_0000)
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


}
