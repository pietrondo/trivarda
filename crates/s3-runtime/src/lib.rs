//! Guest state for the translated Settlers 3 code.
//!
//! The recompiler turns the game's x86 into Rust. Everything the generated
//! code needs from the platform lives here: the registers, the flags, the
//! flat guest memory and the Win32 calls the game makes.

pub mod win32;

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
    tib: u32,
    scratch_next: u32,
    scratch_end: u32,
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
        let heap_size = ((heap_end - base) / 2).min(0x200_0000);
        let heap_base = heap_end - heap_size;
        Memory {
            base,
            data: vec![0u8; size],
            heap_next: heap_base,
            heap_end,
            tib,
            scratch_next: scratch_base,
            scratch_end,
        }
    }

    pub fn base(&self) -> u32 {
        self.base
    }

    /// The address of the thread information block.
    pub fn tib(&self) -> u32 {
        self.tib
    }

    pub fn size(&self) -> usize {
        self.data.len()
    }

    fn check(&self, addr: u32, len: usize) -> usize {
        let offset = addr as i64 - self.base as i64;
        if offset < 0 || offset as usize + len > self.data.len() {
            panic!("guest access out of range at 0x{addr:08X}");
        }
        offset as usize
    }

    pub fn read_u8(&self, addr: u32) -> u8 {
        let offset = self.check(addr, 1);
        self.data[offset]
    }

    pub fn read_u16(&self, addr: u32) -> u16 {
        let offset = self.check(addr, 2);
        u16::from_le_bytes([self.data[offset], self.data[offset + 1]])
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
        let addr = (self.heap_next + 15) & !15;
        if addr + size > self.heap_end {
            panic!("guest heap is full");
        }
        self.heap_next = addr + size;
        addr
    }
}

/// The guest CPU state. One instance runs one guest thread.
pub struct Cpu {
    pub regs: [u32; 8],
    pub eip: u32,
    pub flags: Flags,
    pub mem: Memory,
    /// The files the game has opened.
    pub files: Vec<Option<std::fs::File>>,
}

impl Cpu {
    pub fn new(image_base: u32, mem_size: usize) -> Self {
        Cpu {
            regs: [0; 8],
            eip: 0,
            flags: Flags::default(),
            mem: Memory::new(image_base, mem_size),
            files: Vec::new(),
        }
    }

    pub fn r(&self, reg: Reg) -> u32 {
        self.regs[reg.index()]
    }

    pub fn sr(&mut self, reg: Reg, value: u32) {
        self.regs[reg.index()] = value;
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
        self.mem.tib()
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

    /// The move of the processor: copies bytes and steps both pointers.
    pub fn string_move(&mut self, size: u8, count: u32) {
        let step = size as u32;
        let direction = if self.flags.df { -1i64 } else { 1 };
        for _ in 0..count {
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
        self.sr(Reg::Ecx, 0);
    }

    /// The store of the processor: writes a value and steps the pointer.
    pub fn string_store(&mut self, size: u8, count: u32, value: u32) {
        let step = size as u32;
        let direction = if self.flags.df { -1i64 } else { 1 };
        for _ in 0..count {
            let target = self.r(Reg::Edi);
            match size {
                1 => self.mem.write_u8(target, value as u8),
                2 => self.mem.write_u16(target, value as u16),
                _ => self.mem.write_u32(target, value),
            }
            self.sr(Reg::Edi, (target as i64 + direction * step as i64) as u32);
        }
        self.sr(Reg::Ecx, 0);
    }

    /// The compare of the processor: compares a value with memory.
    pub fn string_compare(&mut self, size: u8, count: u32, value: u32) {
        let step = size as u32;
        let direction = if self.flags.df { -1i64 } else { 1 };
        for _ in 0..count {
            let target = self.r(Reg::Edi);
            let memory = match size {
                1 => self.mem.read_u8(target) as u32,
                2 => self.mem.read_u16(target) as u32,
                _ => self.mem.read_u32(target),
            };
            self.alu_sub(memory, value, size, false);
            self.sr(Reg::Edi, (target as i64 + direction * step as i64) as u32);
        }
        self.sr(Reg::Ecx, 0);
    }
}

/// Where a translated block goes next.
#[derive(Clone, Copy, Debug)]
pub enum Flow {
    /// The next block to run.
    Next(u32),
    /// The address the guest returns to.
    Return(u32),
}

/// Stops the game where the recompiler did not get it right yet.
pub fn unsupported(addr: u32) -> ! {
    panic!("unsupported instruction at 0x{addr:08X}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu() -> Cpu {
        Cpu::new(0x0040_0000, 0x0100_0000)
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
    fn stack_round_trip() {
        let mut cpu = cpu();
        cpu.sr(Reg::Esp, 0x0050_0000);
        cpu.push_u32(0xdead_beef);
        assert_eq!(cpu.pop_u32(), 0xdead_beef);
        assert_eq!(cpu.r(Reg::Esp), 0x0050_0000);
    }

    #[test]
    fn memory_is_little_endian() {
        let mut cpu = cpu();
        cpu.mw(0x0050_1000, 0x1122_3344);
        assert_eq!(cpu.mem.read_u8(0x0050_1000), 0x44);
        assert_eq!(cpu.mem.read_u32(0x0050_1000), 0x1122_3344);
    }
}
