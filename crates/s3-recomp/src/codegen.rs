//! Turns the analysed game into Rust source.
//!
//! Every basic block becomes a Rust function. Inside it the game's
//! instructions become Rust statements over the guest state, so the
//! compiler does the work an interpreter would do at run time.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use crate::analyze::{is_conditional_jump, Analysis, Block};
use crate::decode::{Insn, Op, OpKind};
use crate::pe::Pe;

// The tables of the methods of DirectDraw: the game asks for them
// at run time, and the translated program needs them to build the
// tables of the objects.
include!("../../s3-runtime/src/ddraw_table.rs");
// The tables of the methods of DirectSound, the same way.
include!("../../s3-runtime/src/dsound_table.rs");
// And the tables of the methods of DirectPlay and of its lobby.
include!("../../s3-runtime/src/dplay_table.rs");
// And the tables of the methods of DirectInput and of its devices.
include!("../../s3-runtime/src/dinput_table.rs");

pub struct Report {
    pub functions: usize,
    pub blocks: usize,
    pub instructions: usize,
    pub unsupported: Vec<String>,
}

enum Stmt {
    Code(Vec<String>),
    Jump(u32),
    CondJump { condition: String, target: u32 },
    Return,
    /// A return that takes the arguments of the call off the stack.
    ReturnArgs(u32),
    Call { target: u32, next: u32 },
    /// A call to an address that is only known at run time.
    IndirectCall { target: String, next: u32 },
    /// A jump to an address that is only known at run time.
    IndirectJump { target: String },
    ImportCall { dll: String, name: String },
    ImportJump { dll: String, name: String },
}

/// The register a name stands for, its width in bytes and whether it is the
/// high half of a register.
fn parse_reg(name: &str) -> Option<(String, u8, bool)> {
    const NAMES: &[(&str, &str)] = &[
        ("eax", "Reg::Eax"),
        ("ecx", "Reg::Ecx"),
        ("edx", "Reg::Edx"),
        ("ebx", "Reg::Ebx"),
        ("esp", "Reg::Esp"),
        ("ebp", "Reg::Ebp"),
        ("esi", "Reg::Esi"),
        ("edi", "Reg::Edi"),
    ];
    let lower = name.to_ascii_lowercase();
    for (full, rust) in NAMES {
        if lower == *full {
            return Some((rust.to_string(), 4, false));
        }
    }
    for (full, rust) in NAMES {
        let short = &full[1..];
        if lower == short {
            return Some((rust.to_string(), 2, false));
        }
        let byte = &short[..1];
        if lower == format!("{byte}l") {
            return Some((rust.to_string(), 1, false));
        }
        if lower == format!("{byte}h") {
            return Some((rust.to_string(), 1, true));
        }
    }
    None
}

fn condition(mnemonic: &str) -> Option<&'static str> {
    Some(match mnemonic {
        "je" | "jz" | "sete" | "setz" => "cpu.flags.zf",
        "jne" | "jnz" | "setne" | "setnz" => "!cpu.flags.zf",
        "jl" | "jnge" | "setl" | "setnge" => "cpu.flags.sf != cpu.flags.of",
        "jle" | "jng" | "setle" | "setng" => "cpu.flags.zf || cpu.flags.sf != cpu.flags.of",
        "jg" | "jnle" | "setg" | "setnle" => "!cpu.flags.zf && cpu.flags.sf == cpu.flags.of",
        "jge" | "jnl" | "setge" | "setnl" => "cpu.flags.sf == cpu.flags.of",
        "js" | "sets" => "cpu.flags.sf",
        "jns" | "setns" => "!cpu.flags.sf",
        "ja" | "jnbe" | "seta" | "setnbe" => "!cpu.flags.cf && !cpu.flags.zf",
        "jae" | "jnb" | "jnc" | "setae" | "setnb" | "setnc" => "!cpu.flags.cf",
        "jb" | "jnae" | "jc" | "setb" | "setnae" | "setc" => "cpu.flags.cf",
        "jbe" | "jna" | "setbe" | "setna" => "cpu.flags.cf || cpu.flags.zf",
        "jpe" | "jp" | "setpe" | "setp" => "cpu.flags.pf",
        "jpo" | "jnp" | "setpo" | "setnp" => "!cpu.flags.pf",
        "jo" | "seto" => "cpu.flags.of",
        _ => return None,
    })
}

/// A memory operand, ready to be turned into a call.
struct MemRef {
    base: Option<String>,
    index: Option<String>,
    scale: i32,
    disp: i64,
    thread: bool,
}

impl MemRef {
    fn load(&self, size: u8) -> String {
        if self.thread {
            format!(
                "cpu.load_at(cpu.tib(), {}, {}, {}i64, {size})",
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        } else {
            format!(
                "cpu.load({}, {}, {}, {}i64, {size})",
                self.base_arg(),
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        }
    }

    fn store(&self, size: u8, value: &str) -> String {
        if self.thread {
            format!(
                "cpu.store_at(cpu.tib(), {}, {}, {}i64, {size}, {value});",
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        } else {
            format!(
                "cpu.store({}, {}, {}, {}i64, {size}, {value});",
                self.base_arg(),
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        }
    }

    fn address(&self) -> String {
        if self.thread {
            format!(
                "cpu.addr_at(cpu.tib(), {}, {}, {}i64)",
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        } else {
            format!(
                "cpu.addr({}, {}, {}, {}i64)",
                self.base_arg(),
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        }
    }

    fn base_arg(&self) -> String {
        match &self.base {
            Some(reg) => format!("Some({reg})"),
            None => "None".to_string(),
        }
    }

    fn index_arg(&self) -> String {
        match &self.index {
            Some(reg) => format!("Some({reg})"),
            None => "None".to_string(),
        }
    }
}

/// The two values a multiply works on.
///
/// `imul r, r/m` multiplies the value the register had by the source.
/// `imul r, r/m, imm` multiplies the source by the number, and the value
/// the register had is lost.
fn imul_operands(current: &str, source: &str, immediate: Option<u32>) -> (String, String) {
    match immediate {
        Some(number) => (source.to_string(), format!("{number}u32")),
        None => (current.to_string(), source.to_string()),
    }
}

/// The accumulator, the value the store and the compare of the processor
/// work with.
fn accumulator(size: u8) -> String {
    match size {
        1 => "cpu.r8(Reg::Eax) as u32".to_string(),
        2 => "cpu.r16(Reg::Eax) as u32".to_string(),
        _ => "cpu.r(Reg::Eax)".to_string(),
    }
}

/// Where an instruction writes to.
enum Dest {
    Reg(String, u8, bool),
    Mem(MemRef, u8),
}

struct Emitter<'a> {
    pe: &'a Pe,
    imports: HashMap<u32, (String, String)>,
    unsupported: Vec<String>,
}

impl<'a> Emitter<'a> {
    fn mem_ref(&self, op: &Op) -> Result<MemRef, String> {
        let OpKind::Mem {
            base,
            index,
            scale,
            disp,
            segment,
        } = &op.kind
        else {
            return Err("not a memory operand".into());
        };
        let mut thread = false;
        if let Some(segment) = segment {
            match segment.to_ascii_lowercase().as_str() {
                "ds" | "es" | "ss" => {}
                "fs" | "gs" => thread = true,
                other => return Err(format!("segment {other}")),
            }
        }
        let base = match base {
            Some(name) => {
                let (reg, width, _) = parse_reg(name).ok_or_else(|| format!("register {name}"))?;
                if width != 4 {
                    return Err(format!("16 bit base register {name}"));
                }
                Some(reg)
            }
            None => None,
        };
        let index = match index {
            Some(name) => {
                let (reg, width, _) = parse_reg(name).ok_or_else(|| format!("register {name}"))?;
                if width != 4 {
                    return Err(format!("16 bit index register {name}"));
                }
                Some(reg)
            }
            None => None,
        };
        Ok(MemRef {
            base,
            index,
            scale: *scale,
            disp: *disp,
            thread,
        })
    }

    fn read_expr(&self, op: &Op) -> Result<String, String> {
        match &op.kind {
            OpKind::Reg(name) => {
                let (reg, width, high) = parse_reg(name).ok_or_else(|| format!("register {name}"))?;
                Ok(match width {
                    1 => {
                        if high {
                            format!("cpu.r8h({reg}) as u32")
                        } else {
                            format!("cpu.r8({reg}) as u32")
                        }
                    }
                    2 => format!("cpu.r16({reg}) as u32"),
                    _ => format!("cpu.r({reg})"),
                })
            }
            OpKind::Imm(value) => Ok(format!("{}u32", *value as u32)),
            OpKind::Mem { .. } => {
                let mem = self.mem_ref(op)?;
                Ok(mem.load(op.size))
            }
        }
    }

    fn dest(&self, op: &Op) -> Result<Dest, String> {
        match &op.kind {
            OpKind::Reg(name) => {
                let (reg, width, high) = parse_reg(name).ok_or_else(|| format!("register {name}"))?;
                Ok(Dest::Reg(reg, width, high))
            }
            OpKind::Mem { .. } => {
                let mem = self.mem_ref(op)?;
                let size = op.size;
                Ok(Dest::Mem(mem, size))
            }
            OpKind::Imm(_) => Err("cannot write to an immediate".into()),
        }
    }

    fn write_dest(&self, dest: &Dest, value: &str) -> String {
        match dest {
            Dest::Reg(reg, width, high) => match width {
                1 => {
                    let value = format!("{value} as u8");
                    if *high {
                        format!("let __v = {value};\ncpu.sr8h({reg}, __v);")
                    } else {
                        format!("let __v = {value};\ncpu.sr8({reg}, __v);")
                    }
                }
                2 => format!("let __v = {value} as u16;\ncpu.sr16({reg}, __v);"),
                _ => format!("let __v = {value};\ncpu.sr({reg}, __v);"),
            },
            Dest::Mem(mem, size) => {
                let store = mem.store(*size, "__v");
                format!("let __v = {value};\n{store}")
            }
        }
    }

    fn read_dest(&self, dest: &Dest) -> String {
        match dest {
            Dest::Reg(reg, width, high) => match width {
                1 => {
                    if *high {
                        format!("cpu.r8h({reg}) as u32")
                    } else {
                        format!("cpu.r8({reg}) as u32")
                    }
                }
                2 => format!("cpu.r16({reg}) as u32"),
                _ => format!("cpu.r({reg})"),
            },
            Dest::Mem(mem, size) => mem.load(*size),
        }
    }

    fn import_of(&self, op: &Op) -> Option<(String, String)> {
        let OpKind::Mem {
            base: None,
            index: None,
            disp,
            ..
        } = &op.kind
        else {
            return None;
        };
        let rva = (*disp as u32).checked_sub(self.pe.image_base)?;
        self.imports.get(&rva).cloned()
    }



/// The kind of the arithmetic of the coprocessor: the name without the
/// p of the end, without the fi of the beginning and without the r of
/// the end.
fn fpu_kind(name: &str) -> &str {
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
fn fpu_reversed(name: &str) -> bool {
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
    fn fpu(&self, insn: &Insn) -> Result<Option<Vec<String>>, String> {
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

    fn emit_insn(&mut self, insn: &Insn) -> Result<Stmt, String> {
        let mnemonic = insn.mnemonic.as_str();
        let ops = &insn.ops;

        // The coprocessor of the numbers has its own instructions.
        if let Some(code) = self.fpu(insn)? {
            return Ok(Stmt::Code(code));
        }

        if let Some(rest) = mnemonic.strip_prefix("rep ") {
            return self.emit_string(rest, ops, 1);
        }
        if let Some(rest) = mnemonic.strip_prefix("repe ") {
            return self.emit_string(rest, ops, 1);
        }
        if let Some(rest) = mnemonic.strip_prefix("repne ") {
            return self.emit_string(rest, ops, 2);
        }
        if matches!(
            mnemonic,
            "movsb" | "movsw" | "movsd" | "stosb" | "stosw" | "stosd" | "lodsb" | "lodsw"
                | "lodsd" | "scasb" | "scasw" | "scasd" | "cmpsb" | "cmpsw" | "cmpsd"
        ) {
            return self.emit_string(mnemonic, ops, 0);
        }

        match mnemonic {
            // The loops: they count and they go on.
            "loop" | "loope" | "loopne" => {
                let target = match ops.first() {
                    Some(Op {
                        kind: OpKind::Imm(target),
                        ..
                    }) => *target as u32,
                    _ => return Err("loop without a place".into()),
                };
                let condition = match mnemonic {
                    "loope" => "cpu.loop_step() && cpu.flags.zf",
                    "loopne" => "cpu.loop_step() && !cpu.flags.zf",
                    _ => "cpu.loop_step()",
                };
                Ok(Stmt::CondJump {
                    condition: condition.to_string(),
                    target,
                })
            }
            // The frame of a function that is built in one go.
            "enter" => {
                let size = match ops.first() {
                    Some(Op {
                        kind: OpKind::Imm(value),
                        ..
                    }) => *value as u32 & 0xffff,
                    _ => 0,
                };
                Ok(Stmt::Code(vec![format!(
                    "cpu.push_u32(cpu.r(Reg::Ebp)); cpu.sr(Reg::Ebp, cpu.r(Reg::Esp)); cpu.sr(Reg::Esp, cpu.r(Reg::Esp).wrapping_sub({size}));"
                )]))
            }
            // The little things of the processor.
            "cwde" => Ok(Stmt::Code(vec![
                "cpu.sr(Reg::Eax, cpu.r16(Reg::Eax) as i16 as i32 as u32);".to_string(),
            ])),
            "cmc" => Ok(Stmt::Code(vec!["cpu.flags.cf = !cpu.flags.cf;".to_string()])),
            "salc" => Ok(Stmt::Code(vec![
                "cpu.sr8(Reg::Eax, if cpu.flags.cf { 0xff } else { 0x00 });".to_string(),
            ])),
            "cpuid" => Ok(Stmt::Code(vec![
                "cpu.sr(Reg::Eax, 1); cpu.sr(Reg::Ebx, 0); cpu.sr(Reg::Ecx, 0); cpu.sr(Reg::Edx, 0);".to_string(),
            ])),
            "xlatb" => Ok(Stmt::Code(vec![
                "let __a = cpu.r8(Reg::Eax) as u32; let __v = cpu.mem.read_u8(cpu.r(Reg::Ebx).wrapping_add(__a)); cpu.sr8(Reg::Eax, __v);".to_string(),
            ])),
            "fnclex" | "emms" => Ok(Stmt::Code(vec![])),
            "pcmpgtd" => {
                let dst_name = match ops.first() {
                    Some(Op {
                        kind: OpKind::Reg(name),
                        ..
                    }) => name.to_ascii_lowercase(),
                    _ => return Err("pcmpgtd without mmx destination".into()),
                };
                let dst = dst_name
                    .strip_prefix("mm")
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|&i| i < 8)
                    .ok_or_else(|| format!("pcmpgtd bad register {dst_name}"))?;
                let rhs = match ops.get(1) {
                    Some(Op {
                        kind: OpKind::Reg(name),
                        ..
                    }) => {
                        let lower = name.to_ascii_lowercase();
                        let idx = lower
                            .strip_prefix("mm")
                            .and_then(|s| s.parse::<usize>().ok())
                            .filter(|&i| i < 8)
                            .ok_or_else(|| format!("pcmpgtd bad register {name}"))?;
                        format!("cpu.mmx[{idx}]")
                    }
                    Some(op @ Op {
                        kind: OpKind::Mem { .. },
                        ..
                    }) => {
                        let addr = self.mem_ref(op)?.address();
                        format!("cpu.mem.read_u64({addr})")
                    }
                    _ => return Err("pcmpgtd without source".into()),
                };
                Ok(Stmt::Code(vec![format!("cpu.mmx_pcmpgtd({dst}, {rhs});")]))
            }
            "pushal" => Ok(Stmt::Code(vec![
                "let __esp = cpu.r(Reg::Esp);".to_string(),
                "cpu.push_u32(cpu.r(Reg::Eax));".to_string(),
                "cpu.push_u32(cpu.r(Reg::Ecx));".to_string(),
                "cpu.push_u32(cpu.r(Reg::Edx));".to_string(),
                "cpu.push_u32(cpu.r(Reg::Ebx));".to_string(),
                "cpu.push_u32(__esp);".to_string(),
                "cpu.push_u32(cpu.r(Reg::Ebp));".to_string(),
                "cpu.push_u32(cpu.r(Reg::Esi));".to_string(),
                "cpu.push_u32(cpu.r(Reg::Edi));".to_string(),
            ])),
            "popal" => Ok(Stmt::Code(vec![
                "let __v = cpu.pop_u32(); cpu.sr(Reg::Edi, __v);".to_string(),
                "let __v = cpu.pop_u32(); cpu.sr(Reg::Esi, __v);".to_string(),
                "let __v = cpu.pop_u32(); cpu.sr(Reg::Ebp, __v);".to_string(),
                "let _ = cpu.pop_u32();".to_string(),
                "let __v = cpu.pop_u32(); cpu.sr(Reg::Ebx, __v);".to_string(),
                "let __v = cpu.pop_u32(); cpu.sr(Reg::Edx, __v);".to_string(),
                "let __v = cpu.pop_u32(); cpu.sr(Reg::Ecx, __v);".to_string(),
                "let __v = cpu.pop_u32(); cpu.sr(Reg::Eax, __v);".to_string(),
            ])),
            // The flags that go in and out of the byte of the flags.
            "sahf" => Ok(Stmt::Code(vec![
                "cpu.flags_from_ah(cpu.r8h(Reg::Eax));".to_string(),
            ])),
            "lahf" => Ok(Stmt::Code(vec![
                "cpu.sr8h(Reg::Eax, cpu.flags_to_ah());".to_string(),
            ])),
            "pushfd" => Ok(Stmt::Code(vec!["cpu.push_u32(cpu.flags_word());".to_string()])),
            "popfd" => Ok(Stmt::Code(vec![
                "let __f = cpu.pop_u32(); cpu.flags_from_word(__f);".to_string(),
            ])),
            // The product of two numbers, with the two halves.
            "imul" if ops.len() == 1 => {
                let source = ops.get(0).ok_or("imul without a source")?;
                let value = self.read_expr(source)?;
                Ok(Stmt::Code(vec![format!(
                    "let (__lo, __hi) = cpu.alu_imul_wide(cpu.r(Reg::Eax), {value}); cpu.sr(Reg::Eax, __lo); cpu.sr(Reg::Edx, __hi);"
                )]))
            }
            "mul" if ops.len() == 1 => {
                let source = ops.get(0).ok_or("mul without a source")?;
                let value = self.read_expr(source)?;
                Ok(Stmt::Code(vec![format!(
                    "let (__lo, __hi) = cpu.alu_mul_wide(cpu.r(Reg::Eax), {value}); cpu.sr(Reg::Eax, __lo); cpu.sr(Reg::Edx, __hi);"
                )]))
            }
            // The exchange of two places.
            "xchg" => {
                let first = self.dest(&ops[0])?;
                let second = self.dest(&ops[1])?;
                let one = self.read_dest(&first);
                let two = self.read_dest(&second);
                Ok(Stmt::Code(vec![
                    format!("let __a = {one};"),
                    format!("let __b = {two};"),
                    self.write_dest(&first, "__b"),
                    self.write_dest(&second, "__a"),
                ]))
            }
            // The end of the code: the game puts it between the parts.
            "int3" => Ok(Stmt::Code(vec![])),
            "mov" | "movzx" => {
                let source = ops.get(1).ok_or("mov without a source")?;
                let value = self.read_expr(source)?;
                let dest = self.dest(&ops[0])?;
                Ok(Stmt::Code(vec![self.write_dest(&dest, &value)]))
            }
            "movsx" => {
                let source = ops.get(1).ok_or("movsx without a source")?;
                let value = self.read_expr(source)?;
                let value = match source.size {
                    1 => format!("({value} as i8) as i32 as u32"),
                    2 => format!("({value} as i16) as i32 as u32"),
                    _ => value,
                };
                let dest = self.dest(&ops[0])?;
                Ok(Stmt::Code(vec![self.write_dest(&dest, &value)]))
            }
            "lea" => {
                let source = ops.get(1).ok_or("lea without a source")?;
                let mem = self.mem_ref(source)?;
                let dest = self.dest(&ops[0])?;
                Ok(Stmt::Code(vec![self.write_dest(&dest, &mem.address())]))
            }
            "push" => {
                let source = ops.first().ok_or("push without a source")?;
                let value = self.read_expr(source)?;
                Ok(Stmt::Code(vec![format!("cpu.push_u32({value});")]))
            }
            "pop" => {
                let dest = self.dest(&ops[0])?;
                let value = match &dest {
                    Dest::Reg(reg, width, high) => match width {
                        1 => {
                            if *high {
                                format!("let __v = cpu.pop_u32() as u8;\ncpu.sr8h({reg}, __v);")
                            } else {
                                format!("let __v = cpu.pop_u32() as u8;\ncpu.sr8({reg}, __v);")
                            }
                        }
                        2 => format!("let __v = cpu.pop_u32() as u16;\ncpu.sr16({reg}, __v);"),
                        _ => format!("let __v = cpu.pop_u32();\ncpu.sr({reg}, __v);"),
                    },
                    Dest::Mem(mem, size) => {
                        // Pop before computing the destination address so `pop [esp+...]`
                        // observes the post-incremented stack pointer per Intel semantics.
                        let store = mem.store(*size, "__v");
                        format!("let __v = cpu.pop_u32();\n{store}")
                    }
                };
                Ok(Stmt::Code(vec![value]))
            }
            "add" | "adc" | "sub" | "sbb" | "and" | "or" | "xor" | "cmp" | "test" => {
                let source = ops.get(1).ok_or("operation without a source")?;
                let value = self.read_expr(source)?;
                let dest = self.dest(&ops[0])?;
                let size = match &dest {
                    Dest::Reg(_, width, _) => *width,
                    Dest::Mem(_, size) => *size,
                };
                let carry = match mnemonic {
                    "adc" | "sbb" => "cpu.flags.cf",
                    _ => "false",
                };
                let current = self.read_dest(&dest);
                let statement = match mnemonic {
                    "add" | "adc" => {
                        format!("let __v = cpu.alu_add({current}, {value}, {size}, {carry});")
                    }
                    "sub" | "sbb" | "cmp" => {
                        format!("let __v = cpu.alu_sub({current}, {value}, {size}, {carry});")
                    }
                    "and" | "test" => {
                        format!("let __v = cpu.alu_and({current}, {value}, {size});")
                    }
                    "or" => format!("let __v = cpu.alu_or({current}, {value}, {size});"),
                    _ => format!("let __v = cpu.alu_xor({current}, {value}, {size});"),
                };
                if matches!(mnemonic, "cmp" | "test") {
                    Ok(Stmt::Code(vec![statement]))
                } else {
                    Ok(Stmt::Code(vec![statement, self.write_dest(&dest, "__v")]))
                }
            }
            "inc" | "dec" | "neg" | "not" | "lock inc" | "lock dec" => {
                let dest = self.dest(&ops[0])?;
                let size = match &dest {
                    Dest::Reg(_, width, _) => *width,
                    Dest::Mem(_, size) => *size,
                };
                let current = self.read_dest(&dest);
                let call = match mnemonic {
                    "inc" | "lock inc" => "alu_inc",
                    "dec" | "lock dec" => "alu_dec",
                    "neg" => "alu_neg",
                    _ => "alu_not",
                };
                let statement = format!("let __v = cpu.{call}({current}, {size});");
                if mnemonic == "not" {
                    Ok(Stmt::Code(vec![statement, self.write_dest(&dest, "__v")]))
                } else {
                    Ok(Stmt::Code(vec![statement, self.write_dest(&dest, "__v")]))
                }
            }
            "shld" => {
                let dest = self.dest(&ops[0])?;
                let size = match &dest {
                    Dest::Reg(_, width, _) => *width,
                    Dest::Mem(_, size) => *size,
                };
                let src = self.read_expr(ops.get(1).ok_or("shld without a source")?)?;
                let count = self.read_expr(ops.get(2).ok_or("shld without a count")?)?;
                let current = self.read_dest(&dest);
                Ok(Stmt::Code(vec![
                    format!("let __v = cpu.alu_shld({current}, {src}, {count}, {size});"),
                    self.write_dest(&dest, "__v"),
                ]))
            }
            "shl" | "sal" | "shr" | "sar" | "rol" | "ror" | "rcr" | "rcl" => {
                let dest = self.dest(&ops[0])?;
                let size = match &dest {
                    Dest::Reg(_, width, _) => *width,
                    Dest::Mem(_, size) => *size,
                };
                let count = match ops.get(1) {
                    Some(Op {
                        kind: OpKind::Imm(value),
                        ..
                    }) => format!("{}u32", *value as u32),
                    Some(source) => self.read_expr(source)?,
                    None => return Err("shift without a count".into()),
                };
                let current = self.read_dest(&dest);
                let call = match mnemonic {
                    "shl" | "sal" => "alu_shl",
                    "shr" => "alu_shr",
                    "rol" => "alu_rol",
                    "ror" => "alu_ror",
                    "rcr" => "alu_rcr",
                    "rcl" => "alu_rcl",
                    _ => "alu_sar",
                };
                Ok(Stmt::Code(vec![
                    format!("let __v = cpu.{call}({current}, {count}, {size});"),
                    self.write_dest(&dest, "__v"),
                ]))
            }
            "imul" => {
                let dest = self.dest(&ops[0])?;
                let size = match &dest {
                    Dest::Reg(_, width, _) => *width,
                    Dest::Mem(_, size) => *size,
                };
                let source = ops.get(1).ok_or("imul without a source")?;
                let value = self.read_expr(source)?;
                let current = self.read_dest(&dest);
                let extra = match ops.get(2) {
                    Some(Op {
                        kind: OpKind::Imm(immediate),
                        ..
                    }) => Some(*immediate as u32),
                    _ => None,
                };
                // A multiply with a number works on the source: the
                // value the register had is lost. A multiply without
                // one works on the value the register had.
                let (left, right) = imul_operands(&current, &value, extra);
                Ok(Stmt::Code(vec![
                    format!("let __v = cpu.alu_imul({left}, {right}, {size});"),
                    self.write_dest(&dest, "__v"),
                ]))
            }
            "sete" | "setz" | "setne" | "setnz" | "setl" | "setnge" | "setle"
            | "setng" | "setg" | "setnle" | "setge" | "setnl" | "sets" | "setns"
            | "seta" | "setnbe" | "setae" | "setnb" | "setnc" | "setb" | "setnae"
            | "setc" | "setbe" | "setna" | "setpe" | "setpo" => {
                let condition = condition(mnemonic).ok_or("unknown condition")?;
                let dest = self.dest(&ops[0])?;
                let value = format!("if {condition} {{ 1u32 }} else {{ 0u32 }}");
                Ok(Stmt::Code(vec![self.write_dest(&dest, &value)]))
            }
            "div" | "idiv" => {
                let source = ops.first().ok_or("division without a divisor")?;
                let divisor = self.read_expr(source)?;
                let signed = mnemonic == "idiv";
                Ok(Stmt::Code(vec![format!("cpu.alu_div({divisor}, {signed});")]))
            }
            "cdq" => Ok(Stmt::Code(vec![format!(
                "cpu.sr(Reg::Edx, if (cpu.r(Reg::Eax) as i32) < 0 {{ 0xffff_ffffu32 }} else {{ 0u32 }});"
            )])),
            "bt" | "bts" => {
                let value = self.read_expr(&ops[0])?;
                let bit = self.read_expr(ops.get(1).ok_or("bit test without a bit")?)?;
                if mnemonic == "bt" {
                    Ok(Stmt::Code(vec![format!("cpu.bit_test({value}, {bit});")]))
                } else {
                    let dest = self.dest(&ops[0])?;
                    Ok(Stmt::Code(vec![
                        format!("let __v = cpu.bit_set({value}, {bit});"),
                        self.write_dest(&dest, "__v"),
                    ]))
                }
            }
            "jcxz" | "jecxz" => {
                // The prefix of the address changes the register that is
                // tested: cx for jcxz, ecx for jecxz.
                let condition = if mnemonic == "jcxz" {
                    "(cpu.r(Reg::Ecx) & 0xffff) == 0"
                } else {
                    "cpu.r(Reg::Ecx) == 0"
                };
                match &ops[0].kind {
                    OpKind::Imm(target) => Ok(Stmt::CondJump {
                        condition: condition.to_string(),
                        target: *target as u32,
                    }),
                    _ => Err(format!("{mnemonic} {}", insn.op_str)),
                }
            }
            "nop" => Ok(Stmt::Code(Vec::new())),
            "clc" => Ok(Stmt::Code(vec!["cpu.flags.cf = false;".into()])),
            "stc" => Ok(Stmt::Code(vec!["cpu.flags.cf = true;".into()])),
            "cld" => Ok(Stmt::Code(vec!["cpu.flags.df = false;".into()])),
            "std" => Ok(Stmt::Code(vec!["cpu.flags.df = true;".into()])),
            "leave" => Ok(Stmt::Code(vec![
                "cpu.sr(Reg::Esp, cpu.r(Reg::Ebp));".into(),
                "let __v = cpu.pop_u32();\ncpu.sr(Reg::Ebp, __v);".into(),
            ])),
            "jmp" => match &ops[0].kind {
                OpKind::Imm(target) => Ok(Stmt::Jump(*target as u32)),
                _ => match self.import_of(&ops[0]) {
                    Some((dll, name)) => Ok(Stmt::ImportJump { dll, name }),
                    None => {
                        let target = self.read_expr(&ops[0])?;
                        Ok(Stmt::IndirectJump { target })
                    }
                },
            },
            "ret" => match ops.first() {
                Some(op) => match &op.kind {
                    // The rules of the calling convention: the function
                    // takes the arguments off the stack before it goes.
                    OpKind::Imm(value) => Ok(Stmt::ReturnArgs(*value as u32)),
                    _ => Ok(Stmt::Return),
                },
                None => Ok(Stmt::Return),
            },
            "call" => match &ops[0].kind {
                OpKind::Imm(target) => Ok(Stmt::Call {
                    target: *target as u32,
                    next: insn.addr + insn.len as u32,
                }),
                _ => match self.import_of(&ops[0]) {
                    Some((dll, name)) => Ok(Stmt::ImportCall { dll, name }),
                    None => {
                        let target = self.read_expr(&ops[0])?;
                        Ok(Stmt::IndirectCall {
                            target,
                            next: insn.addr + insn.len as u32,
                        })
                    }
                },
            },
            other if is_conditional_jump(other) => {
                let condition = condition(other).ok_or("unknown condition")?;
                match &ops[0].kind {
                    OpKind::Imm(target) => Ok(Stmt::CondJump {
                        condition: condition.to_string(),
                        target: *target as u32,
                    }),
                    _ => Err(format!("{other} {}", insn.op_str)),
                }
            }
            other => Err(format!("{other} {}", insn.op_str)),
        }
    }

    /// The string instructions: movs, stos and scas.
    fn emit_string(&mut self, mnemonic: &str, _ops: &[Op], mode: u8) -> Result<Stmt, String> {
        let size = match mnemonic.chars().last() {
            Some('b') => 1,
            Some('w') => 2,
            Some('d') => 4,
            _ => return Err(format!("{mnemonic} is not known")),
        };
        let count = if mode == 0 {
            "1u32".to_string()
        } else {
            "cpu.r(Reg::Ecx)".to_string()
        };
        let kind = &mnemonic[..mnemonic.len() - 1];
        match kind {
            "movs" => {
                if mode == 0 {
                    Ok(Stmt::Code(vec![format!("cpu.string_move_one({size});")]))
                } else {
                    Ok(Stmt::Code(vec![format!(
                        "cpu.string_move({size}, {count});"
                    )]))
                }
            }
            "stos" => {
                let value = accumulator(size);
                if mode == 0 {
                    Ok(Stmt::Code(vec![format!(
                        "cpu.string_store_one({size}, {value});"
                    )]))
                } else {
                    Ok(Stmt::Code(vec![format!(
                        "cpu.string_store({size}, {count}, {value});"
                    )]))
                }
            }
            "lods" => {
                let repeated = if mode != 0 { "true" } else { "false" };
                Ok(Stmt::Code(vec![format!(
                    "cpu.string_load({size}, {count}, {repeated});"
                )]))
            }
            "scas" => {
                let value = accumulator(size);
                Ok(Stmt::Code(vec![format!(
                    "cpu.string_scan({size}, {count}, {value}, {mode});"
                )]))
            }
            "cmps" => Ok(Stmt::Code(vec![format!(
                "cpu.string_compare_repeat({size}, {count}, {mode});"
            )])),
            other => Err(format!("{other} is not known")),
        }
    }

    fn emit_block(&mut self, block: &Block) -> String {
        let mut lines: Vec<String> = Vec::new();
        let mut fallthrough = block.addr;
        let mut terminated = false;
        let mut has_self_loop = false;
        let mut has_call = false;
        for insn in &block.insns {
            let next = insn.addr + insn.len as u32;
            match self.emit_insn(insn) {
                Ok(Stmt::Code(code)) => {
                    for line in code {
                        lines.push(line);
                    }
                    fallthrough = next;
                }
                Ok(Stmt::Jump(target)) => {
                    if target == block.addr {
                        has_self_loop = true;
                    }
                    lines.push(format!("return Flow::Next(0x{target:08X});"));
                    fallthrough = next;
                    terminated = true;
                }
                Ok(Stmt::CondJump { condition, target }) => {
                    if target == block.addr {
                        has_self_loop = true;
                    }
                    lines.push(format!("if {condition} {{"));
                    lines.push(format!("    return Flow::Next(0x{target:08X});"));
                    lines.push("}".into());
                    fallthrough = next;
                }
                Ok(Stmt::Return) => {
                    lines.push("return Flow::Return(cpu.pop_u32());".into());
                    fallthrough = next;
                    terminated = true;
                }
                Ok(Stmt::ReturnArgs(amount)) => {
                    lines.push("let __ret = cpu.pop_u32();".into());
                    lines.push(format!("cpu.drop_stack({amount}u32);"));
                    lines.push("return Flow::Return(__ret);".into());
                    fallthrough = next;
                    terminated = true;
                }
                Ok(Stmt::Call { target, next }) => {
                    has_call = true;
                    lines.extend(call_lines(&format!("0x{target:08X}"), next));
                    // The thread can wake up at the address after the
                    // call: the game goes on in the block of that address.
                    lines.push(format!("return Flow::Next(0x{next:08X});"));
                    fallthrough = next;
                    terminated = true;
                }
                Ok(Stmt::IndirectCall { target, next }) => {
                    has_call = true;
                    // The target is read before the address of the
                    // return goes on the stack: the guest may read the
                    // stack to know where to call.
                    lines.push(format!("let __target = {target};"));
                    lines.extend(call_lines("__target", next));
                    lines.push(format!("return Flow::Next(0x{next:08X});"));
                    fallthrough = next;
                    terminated = true;
                }
                Ok(Stmt::IndirectJump { target }) => {
                    lines.push(format!("return Flow::Next({target});"));
                    fallthrough = next;
                    terminated = true;
                }
                Ok(Stmt::ImportCall { dll, name }) => {
                    has_call = true;
                    // The call of the system leaves the address the game
                    // continues at on the stack, like the call it replaces.
                    lines.push(format!("cpu.push_u32(0x{next:08X});"));
                    lines.push(format!(
                        "s3_runtime::win32::call_import(cpu, \"{dll}\", \"{name}\");"
                    ));
                    lines.push(REDIRECT.to_string());
                    // The runtime can stop the thread at the call and come
                    // back to the address after it: the game goes on in
                    // the block of that address.
                    lines.push(format!("return Flow::Next(0x{next:08X});"));
                    fallthrough = next;
                    terminated = true;
                }
                Ok(Stmt::ImportJump { dll, name }) => {
                    has_call = true;
                    // The jump to an import is a tail call: the address
                    // the game comes back to is already on the stack,
                    // with the arguments of the call below it.
                    lines.push(format!(
                        "let continuation = s3_runtime::win32::call_import(cpu, \"{dll}\", \"{name}\");"
                    ));
                    lines.push(REDIRECT.to_string());
                    lines.push("return Flow::Return(continuation);".into());
                    fallthrough = next;
                    terminated = true;
                }
                Err(text) => {
                    lines.push(format!("s3_runtime::unsupported(0x{:08X}u32);", insn.addr));
                    self.unsupported
                        .push(format!("0x{:08X}: {}", insn.addr, text));
                    fallthrough = next;
                }
            }
        }
        let body = if has_self_loop && !has_call {
            let self_ret = format!("return Flow::Next(0x{:08X});", block.addr);
            let mut inner: Vec<String> = lines
                .into_iter()
                .map(|line| {
                    if line.trim() == self_ret {
                        let indent_len = line.len() - line.trim_start().len();
                        format!("{}continue;", " ".repeat(indent_len))
                    } else {
                        line
                    }
                })
                .collect();
            if !terminated {
                inner.push(format!("return Flow::Next(0x{fallthrough:08X});"));
            }
            let inner_text = inner
                .iter()
                .map(|line| format!("        {line}"))
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "    for _ in 0..1024u32 {{\n{inner_text}\n    }}\n    Flow::Next(0x{:08X})",
                block.addr
            )
        } else {
            if !terminated {
                lines.push(format!("Flow::Next(0x{fallthrough:08X})"));
            }
            lines
                .iter()
                .map(|line| format!("    {line}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        format!(
            "pub fn bb_{:08X}(cpu: &mut Cpu) -> Flow {{\n{body}\n}}\n",
            block.addr
        )
    }
}

/// The lines of a call of the game.
///
/// The stack of the guest is watched: a function of the game can go
/// on by itself, the way the catch of an exception does, and the
/// frame of the caller is then gone with it: the caller must not go
/// on, and the game goes on where the function it called went.
fn call_lines(target: &str, next: u32) -> Vec<String> {
    vec![
        format!("cpu.push_u32(0x{next:08X});"),
        format!("let __back = s3_core::run_from(cpu, {target});"),
        // The function that was called can go on by itself, the way the
        // catch of an exception does: the frame of the caller is then
        // gone with it, and the game goes on where the function it
        // called went.
        format!("if !s3_runtime::call_back(cpu, 0x{next:08X}, __back) {{ return Flow::Redirect; }}"),
    ]
}

/// Where the trampolines of the imports live.
///
/// They are above the image of the game, so they never collide with it,
/// and the memory of the guest does not have to hold them.
const TRAMPOLINE_BASE: u32 = 0x7000_0000;

/// The line that stops the game where it is, when an exception has been
/// taken and the game goes on somewhere else.
const REDIRECT: &str = "if cpu.redirect.is_some() { return Flow::Redirect; }";

/// How many files the generated code is split into.
///
/// The blocks are the functions of the game, and there are thousands of
/// them. In one file the compiler makes one unit of code and works on it
/// alone, which takes a minute. In many files it works on them in
/// parallel, and the build is a few times faster.
const PARTS: usize = 16;

/// A piece of the generated code.
pub struct Part {
    /// The name of the piece, without the extension.
    pub name: String,
    pub source: String,
    /// True when the piece is a crate of its own, and not a file of the
    /// crate of the game.
    pub is_crate: bool,
}

/// Writes the Rust source of the translated game.
pub fn generate(pe: &Pe, analysis: &Analysis) -> (Vec<Part>, Report) {
    let mut imports = HashMap::new();
    for import in &pe.imports {
        imports.insert(import.iat_rva, (import.dll.clone(), import.name.clone()));
    }
    let mut emitter = Emitter {
        pe,
        imports,
        unsupported: Vec::new(),
    };

    let mut unique: BTreeMap<u32, &Block> = BTreeMap::new();
    for function in &analysis.functions {
        for block in &function.blocks {
            unique.entry(block.addr).or_insert(block);
        }
    }
    let blocks = unique.len();
    let all: Vec<&Block> = unique.values().copied().collect();

    // The blocks, in as many files as there are parts.
    let size = (all.len() + PARTS - 1) / PARTS;
    let mut parts: Vec<Part> = Vec::new();
    for (index, group) in all.chunks(size.max(1)).enumerate() {
        let mut source = String::new();
        let _ = writeln!(
            source,
            "// Generated by s3-recomp. Do not edit: every change is lost on the next build."
        );
        let _ = writeln!(
            source,
            "#![allow(dead_code, non_snake_case, unreachable_code, unused_mut, unused_parens, unused_variables)]"
        );
        let _ = writeln!(source, "use s3_runtime::{{Cpu, Flow, Reg}};");
        let _ = writeln!(source);
        for block in group {
            source.push_str(&emitter.emit_block(block));
            source.push('\n');
        }
        // The blocks of this part, by address. The core reads them all
        // when the game starts.
        let _ = writeln!(source, "/// The blocks of this part, by address.");
        let _ = writeln!(
            source,
            "pub const BLOCKS: &[(u32, fn(&mut Cpu) -> Flow)] = &["
        );
        for block in group {
            let _ = writeln!(source, "    (0x{:08X}, bb_{:08X}),", block.addr, block.addr);
        }
        let _ = writeln!(source, "];");
        parts.push(Part {
            name: format!("part_{index:02}"),
            source,
            is_crate: true,
        });
    }

    // The file that sends the guest to the right block.
    let mut out = String::new();
    let _ = writeln!(
        out,
        "// Generated by s3-recomp. Do not edit: every change is lost on the next build."
    );
    let _ = writeln!(out, "use s3_runtime::{{Cpu, Flow}};");
    let _ = writeln!(out);

    // The trampolines: one per import of the game, and one per
    // function the game asks for at run time.
    let mut entries: Vec<(u32, String)> = Vec::new();
    let mut symbols: Vec<(String, u32)> = Vec::new();
    let mut next = 0u32;
    for (index, _import) in pe.imports.iter().enumerate() {
        entries.push((TRAMPOLINE_BASE + next, format!("tramp_{index}")));
        next += 1;
    }
    for (slot, _name) in DIRECTDRAW_METHODS.iter().enumerate() {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_dd_{slot}(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::ddraw::dd_method(cpu, {slot})) }}"
        );
        entries.push((address, format!("dyn_dd_{slot}")));
        symbols.push((format!("dd:{slot}"), address));
        next += 1;
    }
    for (slot, _name) in SURFACE_METHODS.iter().enumerate() {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_sf_{slot}(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::ddraw::surface_method(cpu, {slot})) }}"
        );
        entries.push((address, format!("dyn_sf_{slot}")));
        symbols.push((format!("surface:{slot}"), address));
        next += 1;
    }
    {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_direct_draw_create(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::ddraw::direct_draw_create(cpu)) }}"
        );
        entries.push((address, "dyn_direct_draw_create".to_string()));
        symbols.push(("DirectDrawCreate".to_string(), address));
    }
    {
        let address = TRAMPOLINE_BASE + next + 1;
        let _ = writeln!(
            out,
            "fn dyn_direct_draw_enumerate(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::ddraw::direct_draw_enumerate(cpu)) }}"
        );
        entries.push((address, "dyn_direct_draw_enumerate".to_string()));
        symbols.push(("DirectDrawEnumerateA".to_string(), address));
    }
    next += 2;
    for (slot, _name) in DIRECTSOUND_METHODS.iter().enumerate() {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_ds_{slot}(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::dsound::ds_method(cpu, {slot})) }}"
        );
        entries.push((address, format!("dyn_ds_{slot}")));
        symbols.push((format!("ds:{slot}"), address));
        next += 1;
    }
    for (slot, _name) in SOUNDBUFFER_METHODS.iter().enumerate() {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_sb_{slot}(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::dsound::buffer_method(cpu, {slot})) }}"
        );
        entries.push((address, format!("dyn_sb_{slot}")));
        symbols.push((format!("sb:{slot}"), address));
        next += 1;
    }
    {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_direct_sound_create(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::dsound::direct_sound_create(cpu)) }}"
        );
        entries.push((address, "dyn_direct_sound_create".to_string()));
        symbols.push(("DirectSoundCreate".to_string(), address));
    }
    next += 1;
    for (slot, _name) in DIRECTPLAY_METHODS.iter().enumerate() {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_dp_{slot}(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::dplay::dp_method(cpu, {slot})) }}"
        );
        entries.push((address, format!("dyn_dp_{slot}")));
        symbols.push((format!("dp:{slot}"), address));
        next += 1;
    }
    for (slot, _name) in DIRECTPLAYLOBBY_METHODS.iter().enumerate() {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_dpl_{slot}(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::dplay::dpl_method(cpu, {slot})) }}"
        );
        entries.push((address, format!("dyn_dpl_{slot}")));
        symbols.push((format!("dpl:{slot}"), address));
        next += 1;
    }
    for (slot, _name) in DIRECTINPUT_METHODS.iter().enumerate() {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_di_{slot}(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::dinput::di_method(cpu, {slot})) }}"
        );
        entries.push((address, format!("dyn_di_{slot}")));
        symbols.push((format!("di:{slot}"), address));
        next += 1;
    }
    for (slot, _name) in DIRECTINPUTDEVICE_METHODS.iter().enumerate() {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_didev_{slot}(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::dinput::device_method(cpu, {slot})) }}"
        );
        entries.push((address, format!("dyn_didev_{slot}")));
        symbols.push((format!("didev:{slot}"), address));
        next += 1;
    }
    {
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_direct_input_create(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::dinput::direct_input_create(cpu)) }}"
        );
        entries.push((address, "dyn_direct_input_create".to_string()));
        symbols.push(("DirectInputCreateA".to_string(), address));
    }
    next += 1;
    {
        // The game asks ole32 for it with GetProcAddress and not in the
        // import table.
        let address = TRAMPOLINE_BASE + next;
        let _ = writeln!(
            out,
            "fn dyn_co_initialize_ex(cpu: &mut Cpu) -> Flow {{ Flow::Return(s3_runtime::win32::call_import(cpu, \"ole32.dll\", \"CoInitializeEx\")) }}"
        );
        entries.push((address, "dyn_co_initialize_ex".to_string()));
        symbols.push(("CoInitializeEx".to_string(), address));
    }

    // The trampolines, by address.
    let _ = writeln!(out, "/// The trampolines, by address.");
    let _ = writeln!(out, "static TRAMPOLINES: &[(u32, fn(&mut Cpu) -> Flow)] = &[");
    for (address, function) in &entries {
        let _ = writeln!(out, "    (0x{address:08X}, {function}),");
    }
    let _ = writeln!(out, "];");
    let _ = writeln!(out);
    // The blocks of the game, by address. The target of a jump that is
    // only known at run time is looked up here.
    let _ = writeln!(out, "/// The blocks of the game, by address, and the trampolines.");
    let _ = writeln!(out, "pub fn blocks() -> Vec<(u32, fn(&mut Cpu) -> Flow)> {{");
    let _ = writeln!(out, "    let mut all = Vec::new();");
    for part in &parts {
        let _ = writeln!(out, "    all.extend_from_slice({}::BLOCKS);", part.name);
    }
    let _ = writeln!(out, "    all.extend_from_slice(TRAMPOLINES);");
    let _ = writeln!(out, "    all");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(out, "/// The trampolines: one per import of the game.");
    let _ = writeln!(out, "pub const TRAMPOLINE_BASE: u32 = 0x{:08X};", TRAMPOLINE_BASE);
    let _ = writeln!(out);
    let _ = writeln!(out, "/// The address of the trampoline of an import.");
    let _ = writeln!(out, "pub fn trampoline_address(index: usize) -> u32 {{");
    let _ = writeln!(out, "    TRAMPOLINE_BASE + index as u32");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    for (index, import) in pe.imports.iter().enumerate() {
        let _ = writeln!(out, "/// The trampoline of {}!{}.", import.dll, import.name);
        let _ = writeln!(
            out,
            "fn tramp_{index}(cpu: &mut Cpu) -> Flow {{"
        );
        let _ = writeln!(
            out,
            "    Flow::Return(s3_runtime::win32::call_import(cpu, \"{}\", \"{}\"))",
            import.dll, import.name
        );
        let _ = writeln!(out, "}}");
        let _ = writeln!(out);
    }
    let _ = writeln!(out, "/// Says to the runtime the names of the functions the game asks for.");
    let _ = writeln!(out, "pub fn register_symbols() {{");
    let _ = writeln!(out, "    s3_runtime::set_guest_run(s3_core::run_from);");
    for (name, address) in &symbols {
        let _ = writeln!(out, "    s3_runtime::register_symbol(\"{name}\", 0x{address:08X});");
    }
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(out, "/// Gives the core the blocks of the game.");
    let _ = writeln!(out, "pub fn register_blocks() {{");
    let _ = writeln!(out, "    s3_core::register(&blocks());");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    // The core: the crate that runs the blocks of the game. It has the
    // table of the blocks and the loop that runs them, so that the parts
    // can call it without knowing the crate of the game.
    let mut core = String::new();
    let _ = writeln!(
        core,
        "// Generated by s3-recomp. Do not edit: every change is lost on the next build."
    );
    let _ = writeln!(core, "use s3_runtime::{{Cpu, Flow}};");
    let _ = writeln!(core, "use std::sync::OnceLock;");
    let _ = writeln!(core);
    let _ = writeln!(core, "/// Where the blocks of the game are, by address.");
    let _ = writeln!(core, "///");
    let _ = writeln!(core, "/// Every address from the first block to the last one has a place:");
    let _ = writeln!(core, "/// the place holds the index of the block plus one, or zero.");
    let _ = writeln!(core, "struct Lookup {{");
    let _ = writeln!(core, "    blocks: Vec<(u32, fn(&mut Cpu) -> Flow)>,");
    let _ = writeln!(core, "    base: u32,");
    let _ = writeln!(core, "    table: Vec<u32>,");
    let _ = writeln!(core, "    high_base: u32,");
    let _ = writeln!(core, "    high_table: Vec<u32>,");
    let _ = writeln!(core, "}}");
    let _ = writeln!(core);
    let _ = writeln!(core, "/// The blocks of the game, by address.");
    let _ = writeln!(core, "static BLOCKS: OnceLock<Lookup> = OnceLock::new();");
    let _ = writeln!(core);
    let _ = writeln!(core, "/// Where the trampolines start: the game is far below them.");
    let _ = writeln!(core, "const HIGH_BASE: u32 = 0x{:08X};", TRAMPOLINE_BASE);
    let _ = writeln!(core);
    let _ = writeln!(core, "/// A place for every byte from base to end: the index plus one.");
    let _ = writeln!(core, "fn table_of(blocks: &[(u32, fn(&mut Cpu) -> Flow)], base: u32, end: u32) -> Vec<u32> {{");
    let _ = writeln!(core, "    let mut table = vec![0u32; (end - base) as usize + 1];");
    let _ = writeln!(core, "    for (index, (addr, _)) in blocks.iter().enumerate() {{");
    let _ = writeln!(core, "        if *addr >= base && *addr <= end {{");
    let _ = writeln!(core, "            table[(*addr - base) as usize] = index as u32 + 1;");
    let _ = writeln!(core, "        }}");
    let _ = writeln!(core, "    }}");
    let _ = writeln!(core, "    table");
    let _ = writeln!(core, "}}");
    let _ = writeln!(core);
    let _ = writeln!(core, "/// Gives the core the blocks of the game.");
    let _ = writeln!(core, "pub fn register(blocks: &[(u32, fn(&mut Cpu) -> Flow)]) {{");
    let _ = writeln!(core, "    let mut blocks = blocks.to_vec();");
    let _ = writeln!(core, "    blocks.sort_by_key(|(addr, _)| *addr);");
    let _ = writeln!(core, "    let low: Vec<u32> = blocks.iter().map(|(addr, _)| *addr).filter(|addr| *addr < HIGH_BASE).collect();");
    let _ = writeln!(core, "    let high: Vec<u32> = blocks.iter().map(|(addr, _)| *addr).filter(|addr| *addr >= HIGH_BASE).collect();");
    let _ = writeln!(core, "    let (base, table) = match (low.first(), low.last()) {{");
    let _ = writeln!(core, "        (Some(first), Some(last)) => (*first, table_of(&blocks, *first, *last)),");
    let _ = writeln!(core, "        _ => (0, Vec::new()),");
    let _ = writeln!(core, "    }};");
    let _ = writeln!(core, "    let (high_base, high_table) = match (high.first(), high.last()) {{");
    let _ = writeln!(core, "        (Some(first), Some(last)) => (*first, table_of(&blocks, *first, *last)),");
    let _ = writeln!(core, "        _ => (0, Vec::new()),");
    let _ = writeln!(core, "    }};");
    let _ = writeln!(core, "    let _ = BLOCKS.set(Lookup {{ blocks, base, table, high_base, high_table }});");
    let _ = writeln!(core, "}}");
    let _ = writeln!(core);
    let _ = writeln!(core, "/// The index of the block that starts at ip, if there is one.");
    let _ = writeln!(core, "#[inline(always)]");
    let _ = writeln!(core, "fn index_in(lookup: &Lookup, ip: u32) -> Option<usize> {{");
    let _ = writeln!(core, "    let (table, base) = if ip >= HIGH_BASE {{");
    let _ = writeln!(core, "        (&lookup.high_table, lookup.high_base)");
    let _ = writeln!(core, "    }} else {{");
    let _ = writeln!(core, "        (&lookup.table, lookup.base)");
    let _ = writeln!(core, "    }};");
    let _ = writeln!(core, "    let entry = *table.get(ip.wrapping_sub(base) as usize)?;");
    let _ = writeln!(core, "    if entry == 0 {{ None }} else {{ Some((entry - 1) as usize) }}");
    let _ = writeln!(core, "}}");
    let _ = writeln!(core);
    let _ = writeln!(core, "/// Says if an address is the start of a block of the game.");
    let _ = writeln!(core, "pub fn is_code(ip: u32) -> bool {{");
    let _ = writeln!(core, "    BLOCKS.get().map_or(false, |lookup| index_in(lookup, ip).is_some())");
    let _ = writeln!(core, "}}");
    let _ = writeln!(core);
    let _ = writeln!(core, "/// Runs the guest code from an address until it returns.");
    let _ = writeln!(core, "pub fn run_from(cpu: &mut Cpu, start: u32) -> u32 {{");
    let _ = writeln!(core, "    let Some(lookup) = BLOCKS.get() else {{");
    let _ = writeln!(core, "        s3_runtime::unsupported_at(cpu, start);");
    let _ = writeln!(core, "    }};");
    let _ = writeln!(core, "    cpu.depth += 1;");
    let _ = writeln!(core, "    let mut ip = start;");
    let _ = writeln!(core, "    let result = loop {{");
    let _ = writeln!(core, "        s3_runtime::set_eip(ip);");
    let _ = writeln!(core, "        let block = match index_in(lookup, ip) {{");
    let _ = writeln!(core, "            Some(index) => lookup.blocks[index].1,");
    let _ = writeln!(core, "            None => s3_runtime::unsupported_at(cpu, ip),");
    let _ = writeln!(core, "        }};");
    let _ = writeln!(core, "        match block(cpu) {{");
    let _ = writeln!(core, "            Flow::Next(next) => ip = next,");
    let _ = writeln!(core, "            Flow::Return(ret) => {{");
    let _ = writeln!(core, "                // A thread that wakes up inside a call, or a game");
    let _ = writeln!(core, "                // that comes back from an exception, goes on with");
    let _ = writeln!(core, "                // the addresses that are on its stack.");
    let _ = writeln!(core, "                if cpu.depth == 1 && index_in(lookup, ret).is_some() && !cpu.yielded {{");
    let _ = writeln!(core, "                    ip = ret;");
    let _ = writeln!(core, "                }} else {{");
    let _ = writeln!(core, "                    break ret;");
    let _ = writeln!(core, "                }}");
    let _ = writeln!(core, "            }}");
    let _ = writeln!(core, "            Flow::Redirect => break 0,");
    let _ = writeln!(core, "        }}");
    let _ = writeln!(core, "    }};");
    let _ = writeln!(core, "    cpu.depth -= 1;");
    let _ = writeln!(core, "    if cpu.depth == 0 {{");
    let _ = writeln!(core, "        // The thread waits for something: the game goes on with");
    let _ = writeln!(core, "        // another thread from where this one stopped.");
    let _ = writeln!(core, "        if cpu.yielded {{");
    let _ = writeln!(core, "            cpu.redirect = None;");
    let _ = writeln!(core, "            return 0;");
    let _ = writeln!(core, "        }}");
    let _ = writeln!(core, "        // The frame that is left takes the exception: the");
    let _ = writeln!(core, "        // game goes on where the handler of it says.");
    let _ = writeln!(core, "        if let Some(target) = cpu.redirect.take() {{");
    let _ = writeln!(core, "            return run_from(cpu, target);");
    let _ = writeln!(core, "        }}");
    let _ = writeln!(core, "    }}");
    let _ = writeln!(core, "    result");
    let _ = writeln!(core, "}}");
    let _ = writeln!(out);

    parts.push(Part {
        name: "core".to_string(),
        source: core,
        is_crate: true,
    });
    parts.push(Part {
        name: "guest".to_string(),
        source: out,
        is_crate: false,
    });

    let report = Report {
        functions: analysis.functions.len(),
        blocks,
        instructions: analysis.instructions,
        unsupported: emitter.unsupported,
    };
    (parts, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_multiply_with_a_number_works_on_the_source() {
        // `imul ecx, ecx, 516` multiplies what ecx holds by 516: the
        // source is the first value, the number the second.
        let (left, right) = imul_operands("cpu.r(Reg::Ecx)", "cpu.r(Reg::Ecx)", Some(516));
        assert_eq!(left, "cpu.r(Reg::Ecx)");
        assert_eq!(right, "516u32");
    }

    #[test]
    fn the_caller_watches_the_frame_of_the_function_it_calls() {
        // A function of the game can go on by itself, the way the
        // catch of an exception does: the frame of the caller is then
        // gone with it, and the caller must not go on.
        let code = call_lines("0x0061EB95", 0x0040_1005).join("\n");
        assert!(code.contains("cpu.push_u32(0x00401005);"));
        assert!(code.contains(
            "if !s3_runtime::call_back(cpu, 0x00401005, __back) { return Flow::Redirect; }"
        ));
    }

    #[test]
    fn the_multiply_without_a_number_works_on_the_register() {
        // `imul ecx, edx` multiplies what ecx holds by what edx holds.
        let (left, right) = imul_operands("cpu.r(Reg::Ecx)", "cpu.r(Reg::Edx)", None);
        assert_eq!(left, "cpu.r(Reg::Ecx)");
        assert_eq!(right, "cpu.r(Reg::Edx)");
    }

    #[test]
    fn co_initialize_ex_has_a_trampoline_and_a_symbol_of_its_own() {
        let pe = Pe {
            machine: 0x014c,
            image_base: 0x0040_0000,
            entry_rva: 0x1000,
            size_of_image: 0x2000,
            sections: Vec::new(),
            imports: Vec::new(),
        };
        let analysis = Analysis {
            functions: Vec::new(),
            unsupported: Vec::new(),
            instructions: 0,
        };
        let (parts, _) = generate(&pe, &analysis);
        let guest = parts
            .iter()
            .find(|part| part.name == "guest")
            .expect("the guest part is missing")
            .source
            .clone();
        assert!(guest.contains("call_import(cpu, \"ole32.dll\", \"CoInitializeEx\")"));
        let address = |name: &str| {
            guest
                .lines()
                .find(|line| line.contains(&format!("register_symbol(\"{name}\"")))
                .unwrap_or_else(|| panic!("{name} is not registered"))
                .split(", 0x")
                .nth(1)
                .unwrap()
                .trim_end_matches(");")
                .to_string()
        };
        assert_ne!(address("CoInitializeEx"), address("DirectInputCreateA"));
    }

    #[test]
    fn the_core_looks_the_blocks_up_by_address() {
        // The loop of the blocks looks an address up in a table and not
        // with a search: the search over the blocks costs more than the
        // block it finds.
        let pe = Pe {
            machine: 0x014c,
            image_base: 0x0040_0000,
            entry_rva: 0x1000,
            size_of_image: 0x2000,
            sections: Vec::new(),
            imports: Vec::new(),
        };
        let analysis = Analysis {
            functions: Vec::new(),
            unsupported: Vec::new(),
            instructions: 0,
        };
        let (parts, _) = generate(&pe, &analysis);
        let core = parts
            .iter()
            .find(|part| part.name == "core")
            .expect("the core part is missing")
            .source
            .clone();
        assert!(core.contains("struct Lookup"));
        assert!(core.contains("table_of(&blocks"));
        assert!(core.contains("table: Vec<u32>"));
        assert!(core.contains("ip.wrapping_sub(base)"));
        assert!(core.contains("let Some(lookup) = BLOCKS.get() else"));
        assert!(!core.contains("binary_search"));
    }

    #[test]
    fn ret_imm16_uses_drop_stack_and_self_loop_is_bounded() {
        let pe = Pe {
            machine: 0x014c,
            image_base: 0x0040_0000,
            entry_rva: 0x1000,
            size_of_image: 0x2000,
            sections: Vec::new(),
            imports: Vec::new(),
        };
        let mut emitter = Emitter {
            pe: &pe,
            imports: HashMap::new(),
            unsupported: Vec::new(),
        };
        let ret_block = Block {
            addr: 0x0040_1000,
            insns: vec![Insn {
                addr: 0x0040_1000,
                len: 3,
                mnemonic: "ret".into(),
                op_str: "4".into(),
                ops: vec![Op { kind: OpKind::Imm(4), size: 2 }],
            }],
        };
        let ret_src = emitter.emit_block(&ret_block);
        assert!(ret_src.contains("cpu.drop_stack(4u32);"), "{ret_src}");
        assert!(!ret_src.contains("pop_args"), "{ret_src}");

        let loop_block = Block {
            addr: 0x0040_2000,
            insns: vec![
                Insn {
                    addr: 0x0040_2000,
                    len: 1,
                    mnemonic: "nop".into(),
                    op_str: String::new(),
                    ops: vec![],
                },
                Insn {
                    addr: 0x0040_2001,
                    len: 2,
                    mnemonic: "jne".into(),
                    op_str: "0x402000".into(),
                    ops: vec![Op { kind: OpKind::Imm(0x0040_2000), size: 4 }],
                },
            ],
        };
        let loop_src = emitter.emit_block(&loop_block);
        assert!(loop_src.contains("for _ in 0..1024u32"), "{loop_src}");
        assert!(loop_src.contains("continue;"), "{loop_src}");
        assert!(loop_src.contains("return Flow::Next(0x00402003);"), "{loop_src}");
        assert!(loop_src.contains("Flow::Next(0x00402000)"), "{loop_src}");
    }

    #[test]
    fn non_rep_movsb_preserves_ecx_helper() {
        let pe = Pe {
            machine: 0x014c,
            image_base: 0x0040_0000,
            entry_rva: 0x1000,
            size_of_image: 0x2000,
            sections: Vec::new(),
            imports: Vec::new(),
        };
        let mut emitter = Emitter {
            pe: &pe,
            imports: HashMap::new(),
            unsupported: Vec::new(),
        };
        let single = emitter
            .emit_insn(&Insn {
                addr: 0x0040_1000,
                len: 1,
                mnemonic: "movsb".into(),
                op_str: String::new(),
                ops: Vec::new(),
            })
            .unwrap();
        let repeated = emitter
            .emit_insn(&Insn {
                addr: 0x0040_1001,
                len: 2,
                mnemonic: "rep movsb".into(),
                op_str: String::new(),
                ops: Vec::new(),
            })
            .unwrap();
        match single {
            Stmt::Code(lines) => assert_eq!(lines, vec!["cpu.string_move_one(1);"]),
            _ => panic!("expected Code stmt for movsb"),
        }
        match repeated {
            Stmt::Code(lines) => assert_eq!(lines, vec!["cpu.string_move(1, cpu.r(Reg::Ecx));"]),
            _ => panic!("expected Code stmt for rep movsb"),
        }
    }

    #[test]
    fn emits_newly_supported_user_mode_instructions() {
        let pe = Pe {
            machine: 0x014c,
            image_base: 0x0040_0000,
            entry_rva: 0x1000,
            size_of_image: 0x2000,
            sections: Vec::new(),
            imports: Vec::new(),
        };
        let mut emitter = Emitter {
            pe: &pe,
            imports: HashMap::new(),
            unsupported: Vec::new(),
        };
        let emit = |emitter: &mut Emitter, mnemonic: &str, ops: Vec<Op>| -> Vec<String> {
            match emitter
                .emit_insn(&Insn {
                    addr: 0x0040_1000,
                    len: 1,
                    mnemonic: mnemonic.into(),
                    op_str: String::new(),
                    ops,
                })
                .unwrap_or_else(|e| panic!("{mnemonic} failed: {e}"))
            {
                Stmt::Code(lines) => lines,
                _ => panic!("expected Code stmt for {mnemonic}"),
            }
        };

        let pop_fs0 = emit(
            &mut emitter,
            "pop",
            vec![Op {
                kind: OpKind::Mem {
                    base: None,
                    index: None,
                    scale: 1,
                    disp: 0,
                    segment: Some("fs".into()),
                },
                size: 4,
            }],
        );
        assert!(pop_fs0[0].starts_with("let __v = cpu.pop_u32();"));
        assert!(pop_fs0[0].contains("cpu.store_at(cpu.tib()"));

        let shld = emit(
            &mut emitter,
            "shld",
            vec![
                Op { kind: OpKind::Reg("eax".into()), size: 4 },
                Op { kind: OpKind::Reg("ecx".into()), size: 4 },
                Op { kind: OpKind::Imm(0xb), size: 1 },
            ],
        );
        assert_eq!(shld[0], "let __v = cpu.alu_shld(cpu.r(Reg::Eax), cpu.r(Reg::Ecx), 11u32, 4);");

        assert_eq!(emit(&mut emitter, "fldpi", vec![]), vec!["cpu.fpu.push(std::f64::consts::PI);"]);
        assert_eq!(emit(&mut emitter, "fyl2x", vec![]), vec!["cpu.fpu.fyl2x();"]);
        assert_eq!(emit(&mut emitter, "f2xm1", vec![]), vec!["cpu.fpu.f2xm1();"]);
        assert_eq!(emit(&mut emitter, "fscale", vec![]), vec!["cpu.fpu.fscale();"]);
        assert!(emit(&mut emitter, "fnop", vec![]).is_empty());
        assert!(emit(&mut emitter, "emms", vec![]).is_empty());

        let mem_op = vec![Op {
            kind: OpKind::Mem {
                base: Some("ecx".into()),
                index: None,
                scale: 1,
                disp: 8,
                segment: None,
            },
            size: 4,
        }];
        assert_eq!(
            emit(&mut emitter, "fnsave", mem_op.clone()),
            vec!["cpu.fpu_save(cpu.addr(Some(Reg::Ecx), None, 1, 8i64));"]
        );
        assert_eq!(
            emit(&mut emitter, "frstor", mem_op),
            vec!["cpu.fpu_restore(cpu.addr(Some(Reg::Ecx), None, 1, 8i64));"]
        );

        let pcmpgtd = emit(
            &mut emitter,
            "pcmpgtd",
            vec![
                Op { kind: OpKind::Reg("mm3".into()), size: 8 },
                Op {
                    kind: OpKind::Mem {
                        base: Some("eax".into()),
                        index: None,
                        scale: 1,
                        disp: -0x15,
                        segment: None,
                    },
                    size: 8,
                },
            ],
        );
        assert_eq!(
            pcmpgtd,
            vec!["cpu.mmx_pcmpgtd(3, cpu.mem.read_u64(cpu.addr(Some(Reg::Eax), None, 1, -21i64)));"]
        );

        assert_eq!(
            emit(&mut emitter, "lodsd", vec![]),
            vec!["cpu.string_load(4, 1u32, false);"]
        );
        assert_eq!(emit(&mut emitter, "pushal", vec![]).len(), 9);
        assert_eq!(emit(&mut emitter, "popal", vec![]).len(), 8);
    }
}
