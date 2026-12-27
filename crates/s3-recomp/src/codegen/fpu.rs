//! The instructions of the coprocessor of the numbers.

use crate::decode::{Insn, Op, OpKind};

use super::emitter::Emitter;

impl<'a> Emitter<'a> {
/// The kind of the arithmetic of the coprocessor: the name without the
/// p of the end, without the fi of the beginning and without the r of
/// the end.
pub(super) fn fpu_kind(name: &str) -> &str {
    let mut name = name.trim_end_matches('p');
    if let Some(rest) = name.strip_prefix("fi") {
        name = rest;
    }
    if name.len() > 1 && name.ends_with('r') {
        &name[..name.len() - 1]
    } else {
        name
    }
}

/// True when the arithmetic goes the other way round.
pub(super) fn fpu_reversed(name: &str) -> bool {
    let mut name = name.trim_end_matches('p');
    if let Some(rest) = name.strip_prefix("fi") {
        name = rest;
    }
    name.len() > 1 && name.ends_with('r')
}

    /// The code of an instruction of the coprocessor of the numbers.
    ///
    /// The game of 1998 does its maths with the coprocessor of the
    /// processor: the numbers are kept in the runtime, in double
    /// precision.
    pub(super) fn fpu(&self, insn: &Insn) -> Result<Option<Vec<String>>, String> {
        let mnemonic = insn.mnemonic.as_str();
        let op = insn.ops.first();
        // The place of the number in the stack the instruction works on.
        let stack_index = match op {
            Some(Op {
                kind: OpKind::Reg(name),
                ..
            }) => {
                let lower = name.to_ascii_lowercase();
                match lower.strip_prefix("st") {
                    Some(rest) => {
                        let rest = rest.trim_start_matches('(').trim_end_matches(')');
                        Some(rest.parse::<usize>().map_err(|_| "stack place".to_string())?)
                    }
                    None => None,
                }
            }
            _ => None,
        };
        let memory = match op {
            Some(o @ Op {
                kind: OpKind::Mem { .. },
                ..
            }) => Some(o),
            _ => None,
        };
        let address = match memory {
            Some(o) => self.mem_ref(o)?.address(),
            None => String::new(),
        };
        let size = memory.map(|o| o.size).unwrap_or(8);
        // The number the memory holds.
        let number = if mnemonic.starts_with("fi") || mnemonic.starts_with("fist") {
            match size {
                8 => format!("cpu.mem.read_u64({address}) as i64 as f64"),
                4 => format!("cpu.mem.read_u32({address}) as i32 as f64"),
                2 => format!("cpu.mem.read_u16({address}) as i16 as f64"),
                _ => format!("cpu.mem.read_u8({address}) as i8 as f64"),
            }
        } else {
            match size {
                8 => format!("cpu.mem.read_f64({address})"),
                4 => format!("cpu.mem.read_f32({address}) as f64"),
                2 => format!("cpu.mem.read_u16({address}) as i16 as f64"),
                _ => format!("cpu.mem.read_u32({address}) as i32 as f64"),
            }
        };
        // The arithmetic of the stack: the second number goes first.
        let arithmetic = |kind: &str, left: String, right: String| -> String {
            match kind {
                "add" => format!("{left} + {right}"),
                "sub" => format!("{left} - {right}"),
                "subr" => format!("{right} - {left}"),
                "mul" => format!("{left} * {right}"),
                "div" => format!("{left} / {right}"),
                "divr" => format!("{right} / {left}"),
                _ => left,
            }
        };
        let mut code: Vec<String> = Vec::new();
        match mnemonic {
            // The numbers that go on the stack and come off it.
            "fld" => {
                if let Some(index) = stack_index {
                    code.push(format!("cpu.fpu.push(cpu.fpu.st({index}));"));
                } else {
                    code.push(format!("cpu.fpu.push({number});"));
                }
            }
            "fst" | "fstp" => {
                if let Some(index) = stack_index {
                    code.push(format!("cpu.fpu.set({index}, cpu.fpu.st(0));"));
                } else {
                    let value = "cpu.fpu.pop()";
                    let store = match size {
                        8 => format!("cpu.mem.write_f64({address}, {value});"),
                        4 => format!("cpu.mem.write_f32({address}, {value} as f32);"),
                        2 => format!("cpu.mem.write_u16({address}, {value} as i16 as u16);"),
                        _ => format!("cpu.mem.write_u32({address}, {value} as i32 as u32);"),
                    };
                    if mnemonic == "fst" {
                        let value = "cpu.fpu.st(0)";
                        let keep = match size {
                            8 => format!("cpu.mem.write_f64({address}, {value});"),
                            4 => format!("cpu.mem.write_f32({address}, {value} as f32);"),
                            2 => format!("cpu.mem.write_u16({address}, {value} as i16 as u16);"),
                            _ => format!("cpu.mem.write_u32({address}, {value} as i32 as u32);"),
                        };
                        code.push(keep);
                    } else {
                        code.push(store);
                    }
                }
                if mnemonic == "fstp" {
                    code.push("let _ = cpu.fpu.pop();".to_string());
                }
            }
            "fild" => code.push(format!("cpu.fpu.push({number});")),
            "fist" | "fistp" => {
                let value = "cpu.fpu.pop()";
                let store = match size {
                    8 => format!("cpu.mem.write_u64({address}, {value} as i64 as u64);"),
                    4 => format!("cpu.mem.write_u32({address}, {value} as i32 as u32);"),
                    2 => format!("cpu.mem.write_u16({address}, {value} as i16 as u16);"),
                    _ => format!("cpu.mem.write_u8({address}, {value} as i8 as u8);"),
                };
                if mnemonic == "fist" {
                    code.push(format!("cpu.mem.write_u32({address}, cpu.fpu.st(0) as i32 as u32);"));
                } else {
                    code.push(store);
                }
            }
            // The arithmetic of the numbers of the memory.
            "fadd" | "fsub" | "fsubr" | "fmul" | "fdiv" | "fdivr" | "faddp" | "fsubp"
            | "fsubrp" | "fmulp" | "fdivp" | "fdivrp" | "fiadd" | "fisub" | "fisubr"
            | "fimul" | "fidiv" | "fidivr" => {
                let kind = Self::fpu_kind(mnemonic);
                let (left, right) = if let Some(index) = stack_index {
                    (
                        format!("cpu.fpu.st({index})"),
                        "cpu.fpu.st(0)".to_string(),
                    )
                } else if memory.is_some() {
                    ("cpu.fpu.st(0)".to_string(), number.clone())
                } else {
                    ("cpu.fpu.st(1)".to_string(), "cpu.fpu.st(0)".to_string())
                };
                let result = if Self::fpu_reversed(mnemonic) {
                    arithmetic(kind, right, left)
                } else {
                    arithmetic(kind, left, right)
                };
                // The place of the stack the result goes to.
                let place = match stack_index {
                    Some(index) => index.to_string(),
                    None => {
                        if memory.is_some() {
                            "0".to_string()
                        } else {
                            "1".to_string()
                        }
                    }
                };
                code.push(format!("cpu.fpu.set({place}, {result});"));
                if mnemonic.ends_with('p') {
                    code.push("let _ = cpu.fpu.pop();".to_string());
                }
            }
            // The comparisons.
            "fcomp" | "fcompp" | "fcom" | "fucomi" | "fucomip" | "ftst" => {
                let (left, right) = match mnemonic {
                    "ftst" => ("cpu.fpu.st(0)".to_string(), "0.0".to_string()),
                    "fcompp" => ("cpu.fpu.st(0)".to_string(), "cpu.fpu.st(1)".to_string()),
                    "fcomp" => {
                        if let Some(index) = stack_index {
                            ("cpu.fpu.st(0)".to_string(), format!("cpu.fpu.st({index})"))
                        } else {
                            ("cpu.fpu.st(0)".to_string(), number.clone())
                        }
                    }
                    _ => {
                        if let Some(index) = stack_index {
                            ("cpu.fpu.st(0)".to_string(), format!("cpu.fpu.st({index})"))
                        } else {
                            ("cpu.fpu.st(0)".to_string(), "cpu.fpu.st(1)".to_string())
                        }
                    }
                };
                code.push(format!("cpu.fpu_compare({left}, {right});"));
                if mnemonic == "fcomp" || mnemonic == "fcompp" || mnemonic == "fcom" {
                    code.push("let _ = cpu.fpu.pop();".to_string());
                }
                if mnemonic == "fcompp" {
                    code.push("let _ = cpu.fpu.pop();".to_string());
                }
                if mnemonic == "fucomip" {
                    code.push("let _ = cpu.fpu.pop();".to_string());
                }
            }
            // The numbers that come from nowhere.
            "fchs" => code.push("cpu.fpu.set(0, -cpu.fpu.st(0));".to_string()),
            "fabs" => code.push("cpu.fpu.set(0, cpu.fpu.st(0).abs());".to_string()),
            "fsqrt" => code.push("cpu.fpu.set(0, cpu.fpu.st(0).sqrt());".to_string()),
            "frndint" => code.push("cpu.fpu.set(0, cpu.fpu.st(0).round());".to_string()),
            "fldz" => code.push("cpu.fpu.push(0.0);".to_string()),
            "fld1" => code.push("cpu.fpu.push(1.0);".to_string()),
            "fldpi" => code.push("cpu.fpu.push(std::f64::consts::PI);".to_string()),
            "fyl2x" => code.push("cpu.fpu.fyl2x();".to_string()),
            "f2xm1" => code.push("cpu.fpu.f2xm1();".to_string()),
            "fscale" => code.push("cpu.fpu.fscale();".to_string()),
            "fnsave" => code.push(format!("cpu.fpu_save({address});")),
            "frstor" => code.push(format!("cpu.fpu_restore({address});")),
            "fnop" => {}
            "fxch" => {
                let index = stack_index.ok_or("fxch without a place")?;
                code.push(format!("cpu.fpu.exchange({index});"));
            }
            // The words of the control and of the status.
            "fnstcw" => code.push(format!("cpu.mem.write_u16({address}, cpu.fpu.control);")),
            "fldcw" => code.push(format!("cpu.fpu.control = cpu.mem.read_u16({address});")),
            "fnstsw" => {
                if memory.is_some() {
                    code.push(format!("cpu.mem.write_u16({address}, cpu.fpu.status);"));
                } else {
                    code.push("cpu.sr16(Reg::Eax, cpu.fpu.status);".to_string());
                }
            }
            "wait" | "fwait" => {}
            _ => return Ok(None),
        }
        Ok(Some(code))
    }
}
