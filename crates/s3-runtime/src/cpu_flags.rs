//! The flags of the processor, the multiplies and the turns of bits.

use super::*;
impl Cpu {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu() -> Cpu {
        Cpu::new(0x0040_0000, 0x0100_0000)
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


}
