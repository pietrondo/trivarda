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
}

impl Cpu {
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
