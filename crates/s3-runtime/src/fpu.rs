//! The coprocessor of the numbers: the stack of the game.
//!
//! The game of 1998 does its maths with the coprocessor of the
//! processor: eight numbers, each of them eighty bits long. Here the
//! numbers are kept as doubles: the game never asks for more.

use crate::Cpu;

/// The stack of the coprocessor.
pub struct Fpu {
    /// The eight numbers: the first one is the top of the stack.
    pub stack: [f64; 8],
    /// The word of the control.
    pub control: u16,
    /// The word of the status.
    pub status: u16,
}

impl Fpu {
    pub fn new() -> Fpu {
        Fpu {
            stack: [0.0; 8],
            control: 0x037f,
            status: 0,
        }
    }

    /// Puts a number on the stack.
    pub fn push(&mut self, value: f64) {
        self.stack.rotate_right(1);
        self.stack[0] = value;
    }

    /// Takes the number at the top of the stack away.
    pub fn pop(&mut self) -> f64 {
        let value = self.stack[0];
        self.stack.rotate_left(1);
        value
    }

    /// The number at the place given: zero is the top of the stack.
    pub fn st(&self, index: usize) -> f64 {
        self.stack[index % 8]
    }

    /// Puts a number at the place given.
    pub fn set(&mut self, index: usize, value: f64) {
        self.stack[index % 8] = value;
    }

    /// Swaps the number at the top with the one at the place given.
    pub fn exchange(&mut self, index: usize) {
        self.stack.swap(0, index % 8);
    }

    /// Computes `ST(1) * log2(ST(0))`, pops `ST(0)`, and stores in new `ST(0)`.
    pub fn fyl2x(&mut self) {
        let x = self.pop();
        let y = self.st(0);
        self.set(0, y * x.log2());
    }

    /// Computes `2^ST(0) - 1` in `ST(0)`.
    pub fn f2xm1(&mut self) {
        let x = self.st(0);
        self.set(0, x.exp2() - 1.0);
    }

    /// Scales `ST(0)` by `2^(trunc(ST(1)))`.
    pub fn fscale(&mut self) {
        let scale = self.st(1).trunc();
        let value = self.st(0);
        self.set(0, value * scale.exp2());
    }
}

/// Encodes an `f64` into an 80-bit IEEE 754 extended-precision float (little-endian).
pub fn f64_to_f80(value: f64) -> [u8; 10] {
    let bits = value.to_bits();
    let sign = ((bits >> 63) as u16) << 15;
    let exp64 = ((bits >> 52) & 0x7ff) as i32;
    let frac64 = bits & 0x000f_ffff_ffff_ffff;

    let (exp80, mant) = if exp64 == 0 {
        if frac64 == 0 {
            (0u16, 0u64)
        } else {
            let mut f = frac64;
            let mut e = 16383 - 1022;
            while f & (1u64 << 52) == 0 {
                f <<= 1;
                e -= 1;
            }
            (e as u16, f << 11)
        }
    } else if exp64 == 0x7ff {
        let m = if frac64 == 0 {
            1u64 << 63
        } else {
            (1u64 << 63) | (frac64 << 11)
        };
        (0x7fffu16, m)
    } else {
        let e = (exp64 - 1023 + 16383) as u16;
        (e, (1u64 << 63) | (frac64 << 11))
    };

    let mut out = [0u8; 10];
    out[0..8].copy_from_slice(&mant.to_le_bytes());
    out[8..10].copy_from_slice(&(sign | exp80).to_le_bytes());
    out
}

/// Decodes an 80-bit IEEE 754 extended-precision float (little-endian) into `f64`.
pub fn f80_to_f64(bytes: [u8; 10]) -> f64 {
    let mut mbytes = [0u8; 8];
    mbytes.copy_from_slice(&bytes[0..8]);
    let mant = u64::from_le_bytes(mbytes);
    let se = u16::from_le_bytes([bytes[8], bytes[9]]);
    let sign = ((se >> 15) as u64) << 63;
    let exp80 = (se & 0x7fff) as i32;

    if exp80 == 0 {
        if mant == 0 {
            return f64::from_bits(sign);
        }
        let mag = (mant as f64) * 2.0_f64.powi(-16382 - 63);
        return if sign != 0 { -mag } else { mag };
    }
    if exp80 == 0x7fff {
        if (mant & 0x7fff_ffff_ffff_ffff) == 0 {
            return f64::from_bits(sign | 0x7ff0_0000_0000_0000);
        }
        return f64::from_bits(sign | 0x7ff8_0000_0000_0000 | ((mant >> 11) & 0x000f_ffff_ffff_ffff));
    }

    let mut exp64 = exp80 - 16383 + 1023;
    if exp64 >= 0x7ff {
        return f64::from_bits(sign | 0x7ff0_0000_0000_0000);
    }
    if exp64 <= 0 {
        let mag = (mant as f64) * 2.0_f64.powi(exp80 - 16383 - 63);
        return if sign != 0 { -mag } else { mag };
    }

    let mut frac64 = (mant >> 11) & 0x000f_ffff_ffff_ffff;
    let half = (mant >> 10) & 1 != 0;
    let sticky = (mant & 0x3ff) != 0;
    if half && (sticky || (frac64 & 1) != 0) {
        frac64 += 1;
        if frac64 >= (1u64 << 52) {
            frac64 = 0;
            exp64 += 1;
            if exp64 >= 0x7ff {
                return f64::from_bits(sign | 0x7ff0_0000_0000_0000);
            }
        }
    }
    f64::from_bits(sign | ((exp64 as u64) << 52) | frac64)
}

impl Cpu {
    /// Saves the 108-byte 32-bit protected-mode x87 environment and stack (`FNSAVE`),
    /// then reinitializes the FPU state.
    pub fn fpu_save(&mut self, addr: u32) {
        self.mem.write_u32(addr, self.fpu.control as u32);
        self.mem.write_u32(addr + 4, self.fpu.status as u32);
        self.mem.write_u32(addr + 8, 0);
        for off in [12u32, 16, 20, 24] {
            self.mem.write_u32(addr + off, 0);
        }
        for i in 0..8 {
            let bytes = f64_to_f80(self.fpu.st(i));
            self.mem.write_bytes(addr + 28 + (i as u32) * 10, &bytes);
        }
        self.fpu = Fpu::new();
    }

    /// Restores the 108-byte 32-bit protected-mode x87 environment and stack (`FRSTOR`).
    pub fn fpu_restore(&mut self, addr: u32) {
        self.fpu.control = self.mem.read_u16(addr);
        self.fpu.status = self.mem.read_u16(addr + 4);
        for i in 0..8 {
            let raw = self.mem.read_bytes(addr + 28 + (i as u32) * 10, 10);
            let mut bytes = [0u8; 10];
            bytes.copy_from_slice(&raw);
            self.fpu.set(i, f80_to_f64(bytes));
        }
    }

    /// Compares two numbers of the coprocessor and sets the flags.
    ///
    /// The carry says that the first is the smaller, the zero that they
    /// are the same, and the parity that one of them is not a number.
    pub fn fpu_compare(&mut self, a: f64, b: f64) {
        if a.is_nan() || b.is_nan() {
            self.flags.zf = true;
            self.flags.pf = true;
            self.flags.cf = true;
        } else {
            self.flags.zf = a == b;
            self.flags.pf = false;
            self.flags.cf = a < b;
        }
        self.flags.of = false;
        self.flags.sf = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transcendental_fpu_helpers_compute_expected_values() {
        let mut fpu = Fpu::new();
        fpu.push(3.0);
        fpu.push(8.0);
        fpu.fyl2x();
        assert!((fpu.st(0) - 9.0).abs() < 1e-12);

        let mut fpu = Fpu::new();
        fpu.push(0.5);
        fpu.f2xm1();
        assert!((fpu.st(0) - (2.0_f64.sqrt() - 1.0)).abs() < 1e-12);

        let mut fpu = Fpu::new();
        fpu.push(3.9);
        fpu.push(1.5);
        fpu.fscale();
        assert!((fpu.st(0) - 12.0).abs() < 1e-12);
    }

    #[test]
    fn f80_conversion_and_save_restore_round_trip() {
        let samples = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            std::f64::consts::PI,
            1e-20,
            1e20,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        for v in samples {
            let back = f80_to_f64(f64_to_f80(v));
            assert_eq!(back.to_bits(), v.to_bits(), "mismatch for {v}");
        }
        assert!(f80_to_f64(f64_to_f80(f64::NAN)).is_nan());

        let mut cpu = Cpu::new(0x0040_0000, 0x0100_0000);
        cpu.fpu.control = 0x027f;
        cpu.fpu.status = 0x3800;
        cpu.fpu.push(std::f64::consts::PI);
        cpu.fpu.push(-42.25);
        cpu.fpu_save(0x0050_0000);
        assert_eq!(cpu.fpu.control, 0x037f);
        assert_eq!(cpu.fpu.status, 0);
        assert_eq!(cpu.fpu.st(0), 0.0);

        cpu.fpu_restore(0x0050_0000);
        assert_eq!(cpu.fpu.control, 0x027f);
        assert_eq!(cpu.fpu.status, 0x3800);
        assert_eq!(cpu.fpu.st(0), -42.25);
        assert_eq!(cpu.fpu.st(1), std::f64::consts::PI);
    }
}
