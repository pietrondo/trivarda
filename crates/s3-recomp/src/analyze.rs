//! Finds the functions of the game and the blocks they are made of.
//!
//! The walk starts at the entry point and follows the calls. Every block
//! ends at a jump, a return or the end of the code section.

mod blocks;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use crate::decode::Insn;
use crate::pe::Pe;

use self::blocks::{data_pointers, exception_prologues, Analyzer};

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
    "jna", "jnae", "jnb", "jnbe", "jng", "jnge", "jnl", "jnle", "jpo", "jpe", "jc", "jnc", "jo", "jp", "jnp",
    "jcxz", "jecxz", "loop", "loope", "loopne",
];

pub fn is_conditional_jump(mnemonic: &str) -> bool {
    JCC.contains(&mnemonic)
}

/// Walks the game from its entry point.
pub fn analyze(pe: &Pe, data: &[u8], max_functions: usize) -> Analysis {
    let mut definite_queue = exception_prologues(pe, data);
    definite_queue.push(pe.entry_address());
    let mut analyzer = Analyzer {
        pe,
        data,
        cache: HashMap::new(),
        functions: Vec::new(),
        definite_starts: HashSet::new(),
        rejected_speculative: HashSet::new(),
        blocks: HashSet::new(),
        definite_queue,
        // The functions the data points to are walked after definite
        // code starts (entry point, direct calls, exception handlers).
        speculative_queue: data_pointers(pe, data),
        unsupported: Vec::new(),
        instructions: 0,
    };
    let mut seen_speculative: HashSet<u32> = HashSet::new();
    while analyzer.functions.len() < max_functions {
        let (start, speculative) = if let Some(start) = analyzer.definite_queue.pop() {
            if !analyzer.definite_starts.insert(start) {
                continue;
            }
            (start, false)
        } else if let Some(start) = analyzer.speculative_queue.pop() {
            if analyzer.definite_starts.contains(&start)
                || analyzer.rejected_speculative.contains(&start)
                || !seen_speculative.insert(start)
            {
                continue;
            }
            (start, true)
        } else {
            break;
        };
        match analyzer.walk(start, speculative) {
            Some(function) => {
                analyzer.functions.push(function);
            }
            None if speculative => {
                analyzer.rejected_speculative.insert(start);
            }
            None => {}
        }
    }
    analyzer.functions.sort_by_key(|function| function.start);
    Analysis {
        functions: analyzer.functions,
        unsupported: analyzer.unsupported,
        instructions: analyzer.instructions,
    }
}
