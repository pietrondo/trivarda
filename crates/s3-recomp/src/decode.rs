//! The x86 decoder: the game's code is read with Capstone.

use capstone::arch::x86::{X86OperandType, X86Reg};
use capstone::arch::DetailsArchInsn;
use capstone::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub enum OpKind {
    /// A register, by name, for example "eax".
    Reg(String),
    Imm(i64),
    Mem {
        base: Option<String>,
        index: Option<String>,
        scale: i32,
        disp: i64,
        segment: Option<String>,
    },
}

#[derive(Clone, Debug)]
pub struct Op {
    pub kind: OpKind,
    /// Size of the operand in bytes.
    pub size: u8,
}

#[derive(Clone, Debug)]
pub struct Insn {
    pub addr: u32,
    pub len: u8,
    pub mnemonic: String,
    pub op_str: String,
    pub ops: Vec<Op>,
}

fn reg_name(cs: &Capstone, reg: capstone::RegId) -> Option<String> {
    if reg.0 == X86Reg::X86_REG_INVALID as u16 {
        return None;
    }
    cs.reg_name(reg).map(|name| name.to_string())
}

/// Decodes a block of 32 bit x86 code.
pub fn disassemble(code: &[u8], base: u32) -> Result<Vec<Insn>, String> {
    let cs = Capstone::new()
        .x86()
        .mode(arch::x86::ArchMode::Mode32)
        .detail(true)
        .build()
        .map_err(|error| error.to_string())?;
    let insns = cs
        .disasm_all(code, base as u64)
        .map_err(|error| error.to_string())?;
    let mut out = Vec::new();
    for insn in insns.iter() {
        let detail = cs.insn_detail(insn).map_err(|error| error.to_string())?;
        let arch_detail = detail.arch_detail();
        let x86 = match arch_detail.x86() {
            Some(x86) => x86,
            None => return Err("not an x86 instruction".into()),
        };
        let mut ops = Vec::new();
        for operand in x86.operands() {
            let kind = match operand.op_type {
                X86OperandType::Reg(reg) => OpKind::Reg(reg_name(&cs, reg).unwrap_or_default()),
                X86OperandType::Imm(value) => OpKind::Imm(value),
                X86OperandType::Mem(memory) => OpKind::Mem {
                    base: reg_name(&cs, memory.base()),
                    index: reg_name(&cs, memory.index()),
                    scale: memory.scale(),
                    disp: memory.disp(),
                    segment: reg_name(&cs, memory.segment()),
                },
                X86OperandType::Invalid => OpKind::Imm(0),
            };
            ops.push(Op {
                kind,
                size: operand.size,
            });
        }
        out.push(Insn {
            addr: insn.address() as u32,
            len: insn.len() as u8,
            mnemonic: insn.mnemonic().unwrap_or_default().to_string(),
            op_str: insn.op_str().unwrap_or_default().to_string(),
            ops,
        });
    }
    Ok(out)
}
