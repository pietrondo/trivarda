//! The instructions of the processor, one by one.

use crate::analyze::is_conditional_jump;
use crate::decode::{Insn, Op, OpKind};

use super::emitter::Emitter;
use super::stmt::{condition, imul_operands, Dest, Stmt};

impl<'a> Emitter<'a> {
    pub(super) fn emit_insn(&mut self, insn: &Insn) -> Result<Stmt, String> {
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
}
