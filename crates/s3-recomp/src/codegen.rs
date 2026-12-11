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
        "jpe" | "setpe" => "cpu.flags.pf",
        "jpo" | "setpo" => "!cpu.flags.pf",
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

    fn emit_insn(&mut self, insn: &Insn) -> Result<Stmt, String> {
        let mnemonic = insn.mnemonic.as_str();
        let ops = &insn.ops;

        if let Some(rest) = mnemonic.strip_prefix("rep ") {
            return self.emit_string(rest, ops, true);
        }
        if let Some(rest) = mnemonic.strip_prefix("repe ") {
            return self.emit_string(rest, ops, true);
        }
        if let Some(rest) = mnemonic.strip_prefix("repne ") {
            return self.emit_string(rest, ops, true);
        }
        if matches!(
            mnemonic,
            "movsb" | "movsw" | "movsd" | "stosb" | "stosw" | "stosd" | "scasb" | "scasw"
                | "scasd"
        ) {
            return self.emit_string(mnemonic, ops, false);
        }

        match mnemonic {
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
                    1 => format!("(({value} as i8) as i32 as u32)"),
                    2 => format!("(({value} as i16) as i32 as u32)"),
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
                    Dest::Mem(..) => return Err("pop into memory".into()),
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
            "shl" | "shr" | "sar" => {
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
                    "shl" => "alu_shl",
                    "shr" => "alu_shr",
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
                let mut code = Vec::new();
                if let Some(immediate) = extra {
                    code.push(format!("let __v = {immediate}u32;"));
                    code.push(self.write_dest(&dest, "__v"));
                }
                code.push(format!(
                    "let __v = cpu.alu_imul({current}, {value}, {size});"
                ));
                code.push(self.write_dest(&dest, "__v"));
                Ok(Stmt::Code(code))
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
            "xchg" => {
                // the exchange of the two bytes of the accumulator
                let first = match &ops[0].kind {
                    OpKind::Reg(name) => name.to_ascii_lowercase(),
                    _ => return Err(format!("xchg {}", insn.op_str)),
                };
                let second = match &ops[1].kind {
                    OpKind::Reg(name) => name.to_ascii_lowercase(),
                    _ => return Err(format!("xchg {}", insn.op_str)),
                };
                if (first == "al" && second == "ah") || (first == "ah" && second == "al") {
                    Ok(Stmt::Code(vec![
                        "let __lo = cpu.r8(Reg::Eax);".into(),
                        "let __hi = cpu.r8h(Reg::Eax);".into(),
                        "cpu.sr8(Reg::Eax, __hi);".into(),
                        "cpu.sr8h(Reg::Eax, __lo);".into(),
                    ]))
                } else {
                    Err(format!("xchg {}", insn.op_str))
                }
            }
            "jecxz" => match &ops[0].kind {
                OpKind::Imm(target) => Ok(Stmt::CondJump {
                    condition: "cpu.r(Reg::Ecx) == 0".to_string(),
                    target: *target as u32,
                }),
                _ => Err(format!("jecxz {}", insn.op_str)),
            },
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
            "ret" => Ok(Stmt::Return),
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
    fn emit_string(&mut self, mnemonic: &str, _ops: &[Op], repeat: bool) -> Result<Stmt, String> {
        let size = match mnemonic.chars().last() {
            Some('b') => 1,
            Some('w') => 2,
            Some('d') => 4,
            _ => return Err(format!("{mnemonic} is not known")),
        };
        let count = if repeat {
            "cpu.r(Reg::Ecx)".to_string()
        } else {
            "1u32".to_string()
        };
        let kind = &mnemonic[..mnemonic.len() - 1];
        match kind {
            "movs" => Ok(Stmt::Code(vec![format!(
                "cpu.string_move({size}, {count});"
            )])),
            "stos" => {
                let value = accumulator(size);
                Ok(Stmt::Code(vec![format!(
                    "cpu.string_store({size}, {count}, {value});"
                )]))
            }
            "scas" => {
                let value = accumulator(size);
                Ok(Stmt::Code(vec![format!(
                    "cpu.string_compare({size}, {count}, {value});"
                )]))
            }
            "cmps" => Ok(Stmt::Code(vec![format!(
                "cpu.string_compare_repeat({size}, {count});"
            )])),
            other => Err(format!("{other} is not known")),
        }
    }

    fn emit_block(&mut self, block: &Block) -> String {
        let mut lines: Vec<String> = Vec::new();
        let mut fallthrough = block.addr;
        let mut terminated = false;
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
                    lines.push(format!("return Flow::Next(0x{target:08X});"));
                    fallthrough = next;
                    terminated = true;
                }
                Ok(Stmt::CondJump { condition, target }) => {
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
                Ok(Stmt::Call { target, next }) => {
                    lines.push(format!("cpu.push_u32(0x{next:08X});"));
                    lines.push(format!("crate::guest::run_from(cpu, 0x{target:08X});"));
                    fallthrough = next;
                }
                Ok(Stmt::IndirectCall { target, next }) => {
                    lines.push(format!("cpu.push_u32(0x{next:08X});"));
                    lines.push(format!("crate::guest::run_from(cpu, {target});"));
                    fallthrough = next;
                }
                Ok(Stmt::IndirectJump { target }) => {
                    lines.push(format!("return Flow::Next({target});"));
                    fallthrough = next;
                    terminated = true;
                }
                Ok(Stmt::ImportCall { dll, name }) => {
                    // The call of the system leaves the address the game
                    // continues at on the stack, like the call it replaces.
                    lines.push(format!("cpu.push_u32(0x{next:08X});"));
                    lines.push(format!(
                        "crate::win32::call_import(cpu, \"{dll}\", \"{name}\");"
                    ));
                    fallthrough = next;
                }
                Ok(Stmt::ImportJump { dll, name }) => {
                    lines.push(format!("cpu.push_u32(0x{next:08X});"));
                    lines.push(format!(
                        "let continuation = crate::win32::call_import(cpu, \"{dll}\", \"{name}\");"
                    ));
                    lines.push("return Flow::Return(continuation);".into());
                    fallthrough = next;
                    terminated = true;
                }
                Err(text) => {
                    lines.push(format!("crate::unsupported(0x{:08X}u32);", insn.addr));
                    self.unsupported
                        .push(format!("0x{:08X}: {}", insn.addr, text));
                    fallthrough = next;
                }
            }
        }
        if !terminated {
            lines.push(format!("Flow::Next(0x{fallthrough:08X})"));
        }
        let body = lines
            .iter()
            .map(|line| format!("    {line}"))
            .collect::<Vec<_>>()
            .join("\n");
        format!(
            "#[allow(dead_code, unused_variables)]\npub fn bb_{:08X}(cpu: &mut Cpu) -> Flow {{\n{body}\n}}\n",
            block.addr
        )
    }
}

/// Where the trampolines of the imports live.
///
/// They are above the image of the game, so they never collide with it,
/// and the memory of the guest does not have to hold them.
const TRAMPOLINE_BASE: u32 = 0x7000_0000;

/// How many files the generated code is split into.
///
/// The blocks are the functions of the game, and there are thousands of
/// them. In one file the compiler makes one unit of code and works on it
/// alone, which takes a minute. In many files it works on them in
/// parallel, and the build is a few times faster.
const PARTS: usize = 16;

/// A file of the generated code.
pub struct Part {
    /// The name of the file, without the extension.
    pub name: String,
    pub source: String,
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
        let _ = writeln!(source, "use crate::{{Cpu, Flow, Reg}};");
        let _ = writeln!(source);
        for block in group {
            source.push_str(&emitter.emit_block(block));
            source.push('\n');
        }
        parts.push(Part {
            name: format!("part_{index:02}"),
            source,
        });
    }

    // The file that sends the guest to the right block.
    let mut out = String::new();
    let _ = writeln!(
        out,
        "// Generated by s3-recomp. Do not edit: every change is lost on the next build."
    );
    let _ = writeln!(out, "use crate::{{Cpu, Flow}};");
    for part in &parts {
        // The path is said, because the parts are next to this file and
        // not in a folder of their own.
        let _ = writeln!(out, "#[path = \"{}.rs\"] mod {};", part.name, part.name);
    }
    let _ = writeln!(out);
    for part in &parts {
        let _ = writeln!(out, "pub use {}::*;", part.name);
    }
    let _ = writeln!(out);

    // The blocks of the game, by address. The target of a jump that is
    // only known at run time is looked up here.
    let _ = writeln!(out, "/// The blocks of the game, by address, and the trampolines.");
    let _ = writeln!(out, "static BLOCKS: &[(u32, fn(&mut Cpu) -> Flow)] = &[");
    for block in &all {
        let _ = writeln!(out, "    (0x{:08X}, bb_{:08X}),", block.addr, block.addr);
    }
    for (index, _import) in pe.imports.iter().enumerate() {
        let _ = writeln!(
            out,
            "    (0x{:08X}, tramp_{}),",
            TRAMPOLINE_BASE + index as u32,
            index
        );
    }
    let _ = writeln!(out, "];");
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
            "    Flow::Return(crate::win32::call_import(cpu, \"{}\", \"{}\"))",
            import.dll, import.name
        );
        let _ = writeln!(out, "}}");
        let _ = writeln!(out);
    }
    let _ = writeln!(out, "/// The block of an address.");
    let _ = writeln!(out, "fn block_at(cpu: &mut Cpu, ip: u32) -> fn(&mut Cpu) -> Flow {{");
    let _ = writeln!(out, "    match BLOCKS.binary_search_by_key(&ip, |(addr, _)| *addr) {{");
    let _ = writeln!(out, "        Ok(index) => BLOCKS[index].1,");
    let _ = writeln!(out, "        Err(_) => crate::unsupported_at(cpu, ip),");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);
    let _ = writeln!(out, "/// Runs the guest code from an address until it returns.");
    let _ = writeln!(out, "pub fn run_from(cpu: &mut Cpu, start: u32) -> u32 {{");
    let _ = writeln!(out, "    let mut ip = start;");
    let _ = writeln!(out, "    loop {{");
    let _ = writeln!(out, "        crate::set_eip(ip);");
    let _ = writeln!(out, "        let block = block_at(cpu, ip);");
    let _ = writeln!(out, "        match block(cpu) {{");
    let _ = writeln!(out, "            Flow::Next(next) => ip = next,");
    let _ = writeln!(out, "            Flow::Return(ret) => return ret,");
    let _ = writeln!(out, "        }}");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    parts.push(Part {
        name: "guest".to_string(),
        source: out,
    });

    let report = Report {
        functions: analysis.functions.len(),
        blocks,
        instructions: analysis.instructions,
        unsupported: emitter.unsupported,
    };
    (parts, report)
}
