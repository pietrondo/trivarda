//! The emitter: it turns the instructions of the game into Rust.

use std::collections::HashMap;

use crate::analyze::Block;
use crate::decode::{Op, OpKind};
use crate::pe::Pe;

use super::calls::{call_lines, REDIRECT};
use super::stmt::{accumulator, parse_reg, Dest, MemRef, Stmt};

pub(super) struct Emitter<'a> {
    pub(super) pe: &'a Pe,
    pub(super) imports: HashMap<u32, (String, String)>,
    pub(super) unsupported: Vec<String>,
}

impl<'a> Emitter<'a> {
    pub(super) fn mem_ref(&self, op: &Op) -> Result<MemRef, String> {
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

    pub(super) fn read_expr(&self, op: &Op) -> Result<String, String> {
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

    pub(super) fn dest(&self, op: &Op) -> Result<Dest, String> {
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

    pub(super) fn write_dest(&self, dest: &Dest, value: &str) -> String {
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

    pub(super) fn read_dest(&self, dest: &Dest) -> String {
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

    pub(super) fn import_of(&self, op: &Op) -> Option<(String, String)> {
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

    /// The string instructions: movs, stos and scas.
    pub(super) fn emit_string(&mut self, mnemonic: &str, _ops: &[Op], mode: u8) -> Result<Stmt, String> {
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

    pub(super) fn emit_block(&mut self, block: &Block) -> String {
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
