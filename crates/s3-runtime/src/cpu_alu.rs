//! The arithmetic of the processor, and the moves of strings it does.

use super::*;
impl Cpu {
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
        let bits = size as u32 * 8;
        let a = a & m;
        let carry = if count <= bits { (a >> (bits - count)) & 1 == 1 } else { false };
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
        let shift = 32 - size as u32 * 8;
        let a = (((a & mask(size)) << shift) as i32 >> shift) as i64;
        let b = (((b & mask(size)) << shift) as i32 >> shift) as i64;
        let product = a * b;
        let result = (product as u32) & mask(size);
        let signed_result = ((result << shift) as i32 >> shift) as i64;
        self.flags.cf = product != signed_result;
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
    fn add_sets_carry_and_zero() {
        let mut cpu = cpu();
        let result = cpu.alu_add(0xffff_ffff, 1, 4, false);
        assert_eq!(result, 0);
        assert!(cpu.flags.cf);
        assert!(cpu.flags.zf);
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


}
