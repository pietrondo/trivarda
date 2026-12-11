//! Finds the functions of the game and the blocks they are made of.
//!
//! The walk starts at the entry point and follows the calls. Every block
//! ends at a jump, a return or the end of the code section.

use std::collections::{HashMap, HashSet};

use crate::decode::{Insn, OpKind};
use crate::pe::Pe;

pub struct Block {
    pub addr: u32,
    pub insns: Vec<Insn>,
}

pub struct Function {
    pub start: u32,
    pub blocks: Vec<Block>,
}

pub struct Unsupported {
    pub addr: u32,
    pub text: String,
}

pub struct Analysis {
    pub functions: Vec<Function>,
    pub unsupported: Vec<Unsupported>,
    pub instructions: usize,
}

const JCC: &[&str] = &[
    "je", "jne", "jz", "jnz", "jl", "jle", "jg", "jge", "js", "jns", "ja", "jae", "jb", "jbe",
    "jna", "jnae", "jnb", "jnbe", "jng", "jnge", "jnl", "jnle", "jpo", "jpe", "jc", "jnc",
];

pub fn is_conditional_jump(mnemonic: &str) -> bool {
    JCC.contains(&mnemonic)
}

fn direct_target(insn: &Insn) -> Option<u32> {
    match insn.ops.first()?.kind {
        OpKind::Imm(value) => Some(value as u32),
        _ => None,
    }
}

struct Analyzer<'a> {
    pe: &'a Pe,
    data: &'a [u8],
    cache: HashMap<u32, Insn>,
    functions: Vec<Function>,
    starts: HashSet<u32>,
    queue: Vec<u32>,
    unsupported: Vec<Unsupported>,
    instructions: usize,
}

impl<'a> Analyzer<'a> {
    fn in_code(&self, addr: u32) -> bool {
        let rva = addr.wrapping_sub(self.pe.image_base);
        match self.pe.section_of(rva) {
            Some(section) => section.is_code(),
            None => false,
        }
    }

    fn decode_at(&mut self, addr: u32) -> Option<Insn> {
        if let Some(insn) = self.cache.get(&addr) {
            return Some(insn.clone());
        }
        let rva = addr.wrapping_sub(self.pe.image_base);
        let section = self.pe.section_of(rva)?;
        let offset_in_section = rva - section.virtual_address;
        let available = (section.virtual_size.max(section.raw_size) - offset_in_section) as usize;
        let bytes = self
            .pe
            .bytes_at_rva(self.data, rva, available.min(64))?;
        let decoded = crate::decode::disassemble(bytes, addr).ok()?;
        let insn = decoded.into_iter().find(|i| i.addr == addr)?;
        self.cache.insert(addr, insn.clone());
        Some(insn)
    }

    fn walk(&mut self, start: u32) -> Option<Function> {
        let mut leaders = vec![start];
        let mut seen: HashSet<u32> = HashSet::new();
        let mut blocks: Vec<Block> = Vec::new();
        while let Some(leader) = leaders.pop() {
            if !seen.insert(leader) {
                continue;
            }
            let mut insns: Vec<Insn> = Vec::new();
            let mut current = leader;
            loop {
                let insn = self.decode_at(current)?;
                self.instructions += 1;
                let next = current + insn.len as u32;
                let mnemonic = insn.mnemonic.clone();
                let mnemonic = mnemonic.as_str();
                if mnemonic == "jmp" {
                    insns.push(insn);
                    match direct_target(&insns[insns.len() - 1]) {
                        Some(target) => leaders.push(target),
                        None => self.unsupported.push(Unsupported {
                            addr: current,
                            text: format!("jmp {}", insns[insns.len() - 1].op_str),
                        }),
                    }
                    break;
                }
                if is_conditional_jump(mnemonic) {
                    insns.push(insn);
                    match direct_target(&insns[insns.len() - 1]) {
                        Some(target) => leaders.push(target),
                        None => self.unsupported.push(Unsupported {
                            addr: current,
                            text: format!("{mnemonic} {}", insns[insns.len() - 1].op_str),
                        }),
                    }
                    leaders.push(next);
                    break;
                }
                if mnemonic == "ret" {
                    insns.push(insn);
                    break;
                }
                if mnemonic == "call" {
                    insns.push(insn);
                    let last = insns[insns.len() - 1].clone();
                    if let Some(target) = direct_target(&last) {
                        if self.in_code(target) && !self.starts.contains(&target) {
                            self.queue.push(target);
                        }
                    }
                    current = next;
                    continue;
                }
                insns.push(insn);
                current = next;
                if !self.in_code(current) {
                    break;
                }
            }
            blocks.push(Block { addr: leader, insns });
        }
        blocks.sort_by_key(|block| block.addr);
        Some(Function { start, blocks })
    }
}

/// Walks the game from its entry point.
pub fn analyze(pe: &Pe, data: &[u8], max_functions: usize) -> Analysis {
    let mut analyzer = Analyzer {
        pe,
        data,
        cache: HashMap::new(),
        functions: Vec::new(),
        starts: HashSet::new(),
        queue: vec![pe.entry_address()],
        unsupported: Vec::new(),
        instructions: 0,
    };
    while let Some(start) = analyzer.queue.pop() {
        if analyzer.functions.len() >= max_functions {
            break;
        }
        if !analyzer.starts.insert(start) {
            continue;
        }
        if let Some(function) = analyzer.walk(start) {
            analyzer.functions.push(function);
        }
    }
    analyzer.functions.sort_by_key(|function| function.start);
    Analysis {
        functions: analyzer.functions,
        unsupported: analyzer.unsupported,
        instructions: analyzer.instructions,
    }
}
