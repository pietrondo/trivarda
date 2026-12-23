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
    "jna", "jnae", "jnb", "jnbe", "jng", "jnge", "jnl", "jnle", "jpo", "jpe", "jc", "jnc", "jo", "jp", "jnp",
    "jcxz", "jecxz", "loop", "loope", "loopne",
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

/// The address that a move keeps, when it is one.
///
/// The game keeps the address of a function in a register and calls it
/// later: the address is a code address and it is followed like the
/// ones that are pushed.
fn kept_address(insn: &Insn) -> Option<u32> {
    match insn.ops.get(1)?.kind {
        OpKind::Imm(value) => Some(value as u32),
        _ => None,
    }
}

/// Returns true for instructions that cannot appear in 1998 32-bit Win32
/// user-mode code (privileged, real-mode/16-bit, far control, BCD, or
/// misaligned data bytes decoded as instructions).
fn is_impossible_win32_user_insn(insn: &Insn) -> bool {
    let m = insn.mnemonic.as_str();
    if matches!(
        m,
        "in" | "out"
            | "insb"
            | "insw"
            | "insd"
            | "outsb"
            | "outsw"
            | "outsd"
            | "cli"
            | "sti"
            | "hlt"
            | "iretd"
            | "iret"
            | "arpl"
            | "int1"
            | "into"
            | "int"
            | "ljmp"
            | "lcall"
            | "retf"
            | "les"
            | "lds"
            | "bound"
            | "aaa"
            | "aas"
            | "daa"
            | "das"
            | "aam"
            | "aad"
            | "fisttp"
            | "orps"
    ) || m.starts_with("bnd ")
    {
        return true;
    }
    for op in &insn.ops {
        match &op.kind {
            OpKind::Reg(name) => {
                if matches!(
                    name.to_ascii_lowercase().as_str(),
                    "es" | "cs" | "ss" | "ds" | "fs" | "gs"
                ) {
                    return true;
                }
            }
            OpKind::Mem { base, index, .. } => {
                let is_16 = |r: &Option<String>| {
                    r.as_deref().is_some_and(|n| {
                        matches!(n.to_ascii_lowercase().as_str(), "bx" | "bp" | "si" | "di")
                    })
                };
                if is_16(base) || is_16(index) {
                    return true;
                }
            }
            OpKind::Imm(_) => {}
        }
    }
    false
}

struct Analyzer<'a> {
    pe: &'a Pe,
    data: &'a [u8],
    cache: HashMap<u32, Insn>,
    functions: Vec<Function>,
    definite_starts: HashSet<u32>,
    rejected_speculative: HashSet<u32>,
    blocks: HashSet<u32>,
    definite_queue: Vec<u32>,
    speculative_queue: Vec<u32>,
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
            .bytes_at_rva(self.data, rva, available.min(80))?;
        let decoded = crate::decode::disassemble(bytes, addr).ok()?;
        // Every instruction of the window is kept: the walk goes from
        // one instruction to the next, and does not decode the same
        // bytes again and again. Only the ones that follow the first
        // without a gap are kept: after a byte that is not an
        // instruction the decoding starts again from the byte after
        // it, and the instructions that come out are not the ones the
        // game wrote.
        let mut expected = addr;
        for insn in &decoded {
            if insn.addr != expected {
                break;
            }
            self.cache.entry(insn.addr).or_insert_with(|| insn.clone());
            expected += insn.len as u32;
        }
        let insn = decoded.into_iter().find(|i| i.addr == addr)?;
        self.cache.insert(addr, insn.clone());
        Some(insn)
    }

    /// The addresses of a table of jumps.
    ///
    /// The game uses tables of addresses to make a switch: the jump
    /// reads one of them and goes there. The table ends when the
    /// addresses stop being code.
    ///
    /// The compiler sometimes puts the table next to the address the
    /// jump names, and reads it with an index that starts before it:
    /// the cases are then the words that are around it.
    fn jump_table(&self, disp: u32) -> Vec<u32> {
        let targets = self.cases_at(disp, 1024);
        if !targets.is_empty() {
            return targets;
        }
        // The longest run of words around the address that are code
        // is the table of the cases.
        let mut best: Vec<u32> = Vec::new();
        for step in 1..=4 {
            for start in [disp + 4 * step, disp.wrapping_sub(4 * step)] {
                let around = self.cases_at(start, 4);
                if around.len() > best.len() {
                    best = around;
                }
            }
        }
        best
    }

    /// The addresses of the table that starts at the address given.
    ///
    /// The table ends when the addresses stop being code.
    fn cases_at(&self, disp: u32, max: usize) -> Vec<u32> {
        let mut targets = Vec::new();
        let rva = disp.wrapping_sub(self.pe.image_base);
        for index in 0..max as u32 {
            let bytes = match self.pe.bytes_at_rva(self.data, rva.wrapping_add(index * 4), 4) {
                Some(bytes) => bytes,
                None => break,
            };
            let value = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            if !self.in_code(value) {
                break;
            }
            targets.push(value);
        }
        targets
    }

    fn walk(&mut self, start: u32, speculative: bool) -> Option<Function> {
        let mut leaders = vec![start];
        let mut seen: HashSet<u32> = HashSet::new();
        let mut blocks: Vec<Block> = Vec::new();
        let mut pending: Vec<(u32, bool)> = Vec::new();
        let mut local_unsupported: Vec<Unsupported> = Vec::new();
        let mut local_instructions = 0usize;
        while let Some(leader) = leaders.pop() {
            if !seen.insert(leader) {
                continue;
            }
            let mut insns: Vec<Insn> = Vec::new();
            let mut current = leader;
            // The address that was pushed just before, to know if it is
            // the handler of an exception.
            let mut pushed: Option<u32> = None;
            let mut invalid_block = false;
            loop {
                let Some(insn) = self.decode_at(current) else {
                    // The bytes that follow the code are not
                    // instructions: the block ends here, and the
                    // function is not lost.
                    break;
                };
                if is_impossible_win32_user_insn(&insn) {
                    if speculative {
                        return None;
                    }
                    // Trailing non-code bytes (such as jump tables after a
                    // noreturn call) inside a definite function: drop only
                    // this invalid block and keep the rest of the function.
                    invalid_block = true;
                    break;
                }
                local_instructions += 1;
                let next = current + insn.len as u32;
                let mnemonic = insn.mnemonic.clone();
                let mnemonic = mnemonic.as_str();
                if mnemonic == "jmp" {
                    insns.push(insn);
                    match direct_target(&insns[insns.len() - 1]) {
                        Some(target) => leaders.push(target),
                        None => {
                            // The jump reads a table of addresses: every
                            // address of it is a block of its own.
                            let table = insns[insns.len() - 1].ops.first().and_then(|op| {
                                match &op.kind {
                                    OpKind::Mem { base: None, index: Some(_), disp, .. } => {
                                        Some(self.jump_table(*disp as u32))
                                    }
                                    _ => None,
                                }
                            });
                            match table {
                                Some(targets) if !targets.is_empty() => {
                                    leaders.extend(targets);
                                }
                                _ => local_unsupported.push(Unsupported {
                                    addr: current,
                                    text: format!("jmp {}", insns[insns.len() - 1].op_str),
                                }),
                            }
                        }
                    }
                    break;
                }
                if is_conditional_jump(mnemonic) {
                    insns.push(insn);
                    match direct_target(&insns[insns.len() - 1]) {
                        Some(target) => leaders.push(target),
                        None => local_unsupported.push(Unsupported {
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
                if mnemonic == "push" {
                    // The tables of the objects are built with the
                    // addresses of their functions, pushed as they are.
                    // The functions of the C library do not always
                    // start on a word, so the address is followed
                    // whenever it is in the code.
                    if let Some(target) = direct_target(&insn) {
                        pushed = Some(target);
                        if self.in_code(target)
                            && !self.definite_starts.contains(&target)
                            && !self.blocks.contains(&target)
                        {
                            pending.push((target, true));
                        }
                    }
                } else {
                    let chain = is_thread_chain(&insn);
                    if chain {
                        // The chain of the handlers of the thread is set
                        // right after the handler is pushed: the handler
                        // is a function of the game, and it does not
                        // always start on a word.
                        if let Some(target) = pushed {
                            if self.in_code(target) && !self.definite_starts.contains(&target) {
                                pending.push((target, false));
                            }
                        }
                    }
                    if !chain {
                        pushed = None;
                    }
                }
                if mnemonic == "mov" {
                    // The game keeps the address of a function in a
                    // register and calls it later: the address is
                    // followed like the ones that are pushed.
                    if let Some(target) = kept_address(&insn) {
                        if self.in_code(target)
                            && !self.definite_starts.contains(&target)
                            && !self.blocks.contains(&target)
                        {
                            pending.push((target, true));
                        }
                    }
                }
                if mnemonic == "call" {
                    insns.push(insn);
                    let last = insns[insns.len() - 1].clone();
                    // A thread can stop inside the function the game calls
                    // and go on again at the address after the call: the
                    // game goes on there in a block of its own.
                    leaders.push(next);
                    if let Some(target) = direct_target(&last) {
                        if self.in_code(target) && !self.definite_starts.contains(&target) {
                            pending.push((target, false));
                        }
                    }
                    break;
                }
                insns.push(insn);
                current = next;
                if !self.in_code(current) || insns.len() > 1000 {
                    break;
                }
            }
            if invalid_block {
                continue;
            }
            // A block that holds no instruction is the data a jump
            // points to: it is not code, and it is not emitted.
            if !insns.is_empty() {
                blocks.push(Block { addr: leader, insns });
            }
        }
        if blocks.is_empty() {
            return None;
        }
        self.instructions += local_instructions;
        self.unsupported.extend(local_unsupported);
        for block in &blocks {
            self.blocks.insert(block.addr);
        }
        for (target, is_speculative) in pending {
            if is_speculative {
                self.speculative_queue.push(target);
            } else {
                self.definite_queue.push(target);
            }
        }
        blocks.sort_by_key(|block| block.addr);
        Some(Function { start, blocks })
    }
}

/// The functions that set the chain of the handlers of the thread.
///
/// The C library of the game sets the chain of the thread when it enters
/// a function that can throw. Those functions are only reached by the
/// exceptions themselves, so the walk of the game does not find them:
/// they are looked for by their shape.
fn exception_prologues(pe: &Pe, data: &[u8]) -> Vec<u32> {
    let mut found = Vec::new();
    for section in &pe.sections {
        if !section.is_code() {
            continue;
        }
        let Some(bytes) = pe.bytes_at_rva(data, section.virtual_address, section.raw_size as usize)
        else {
            continue;
        };
        let base = pe.image_base + section.virtual_address;
        // The chain of the thread is read with "mov eax, fs:[0]".
        for index in 0..bytes.len().saturating_sub(11) {
            if bytes[index..index + 6] != [0x64, 0xA1, 0x00, 0x00, 0x00, 0x00] {
                continue;
            }
            // The handler is pushed right before it.
            if index < 5 || bytes[index - 5] != 0x68 {
                continue;
            }
            // The function starts with the level of the exceptions, or
            // with the prologue of the compiler.
            let mut start = index - 5;
            if start >= 2 && bytes[start - 2] == 0x6A && bytes[start - 1] == 0xFF {
                start -= 2;
            }
            if start >= 3
                && bytes[start - 3] == 0x55
                && bytes[start - 2] == 0x8B
                && bytes[start - 1] == 0xEC
            {
                start -= 3;
            }
            found.push(base + start as u32);
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

/// Says if the instruction reads the chain of the handlers of the
/// thread of the game.
fn is_thread_chain(insn: &Insn) -> bool {
    if insn.mnemonic != "mov" {
        return false;
    }
    // The chain is the second operand of the move, when the first
    // one is the register it goes into.
    insn.ops.iter().any(|op| match &op.kind {
        OpKind::Mem { disp, segment, .. } => *disp == 0 && segment.as_deref() == Some("fs"),
        _ => false,
    })
}

/// The addresses of the functions of the game that the data holds.
///
/// The tables of the objects and the callbacks of the game are in its
/// data: they are called without a name, so the walk finds them here.
fn data_pointers(pe: &Pe, data: &[u8]) -> Vec<u32> {
    let mut found: Vec<u32> = Vec::new();
    for section in &pe.sections {
        let bytes = match pe.bytes_at_rva(data, section.virtual_address, section.raw_size as usize) {
            Some(bytes) => bytes,
            None => continue,
        };
        for word in bytes.chunks_exact(4) {
            let value = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
            let rva = value.wrapping_sub(pe.image_base);
            if let Some(other) = pe.section_of(rva) {
                if other.is_code() {
                    found.push(value);
                }
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    found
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::Section;

    /// A module with one section of code that holds the bytes given.
    fn module_with(code: &[u8]) -> (Pe, Vec<u8>) {
        let mut data = vec![0u8; 0x200];
        data.extend_from_slice(code);
        data.resize(0x400, 0);
        let pe = Pe {
            machine: 0x014c,
            image_base: 0x0040_0000,
            entry_rva: 0x1000,
            size_of_image: 0x2000,
            sections: vec![Section {
                name: ".text".into(),
                virtual_address: 0x1000,
                virtual_size: 0x1000,
                raw_offset: 0x200,
                raw_size: 0x200,
                characteristics: 0x6000_0020,
            }],
            imports: Vec::new(),
        };
        (pe, data)
    }

    #[test]
    fn a_pointer_in_the_last_word_of_a_section_is_followed() {
        let (mut pe, mut data) = module_with(&[0xC3, 0xC3]);
        pe.sections.push(Section {
            name: ".rdata".into(),
            virtual_address: 0x2000,
            virtual_size: 4,
            raw_offset: 0x400,
            raw_size: 4,
            characteristics: 0x4000_0040,
        });
        data.extend_from_slice(&0x0040_1001u32.to_le_bytes());
        let analysis = analyze(&pe, &data, 16);
        assert!(analysis
            .functions
            .iter()
            .any(|function| function.start == 0x0040_1001));
    }

    /// The bytes of a table of jumps of the game: they are data, and
    /// the decoder cannot read them as instructions.
    const TABLE: [u8; 4] = [0x65, 0xF0, 0x60, 0x00];

    #[test]
    fn the_function_is_kept_when_data_follows_it() {
        // The function of the entry point ends with two nops, and the
        // table of jumps comes right after it.
        let mut code = vec![0x90, 0x90];
        code.extend_from_slice(&TABLE);
        let (pe, data) = module_with(&code);
        let analysis = analyze(&pe, &data, 16);
        let function = analysis
            .functions
            .iter()
            .find(|function| function.start == 0x0040_1000)
            .expect("the function of the entry point is missing");
        assert_eq!(function.blocks.len(), 1);
        assert_eq!(function.blocks[0].insns.len(), 2);
    }

    #[test]
    fn the_call_of_the_system_ends_the_block() {
        // The runtime can stop the thread at the call of a function of
        // the system and come back to the address after it: the game
        // goes on in a block of its own.
        // call dword ptr [0x00403000] ; nop ; nop ; ret
        let code = vec![0xFF, 0x15, 0x00, 0x30, 0x40, 0x00, 0x90, 0x90, 0xC3];
        let (mut pe, data) = module_with(&code);
        pe.imports.push(crate::pe::Import {
            dll: "USER32.dll".into(),
            name: "GetMessageA".into(),
            iat_rva: 0x3000,
        });
        let analysis = analyze(&pe, &data, 16);
        let function = analysis
            .functions
            .iter()
            .find(|function| function.start == 0x0040_1000)
            .expect("the function of the entry point is missing");
        assert_eq!(function.blocks.len(), 2);
        assert_eq!(function.blocks[0].addr, 0x0040_1000);
        assert_eq!(function.blocks[0].insns.len(), 1);
        assert_eq!(function.blocks[1].addr, 0x0040_1006);
        assert_eq!(function.blocks[1].insns.len(), 3);
    }

    #[test]
    fn the_call_of_the_game_ends_the_block() {
        // A thread can stop inside the function the game calls: the
        // address after the call is where it goes on when it wakes up,
        // and the game goes on there in a block of its own.
        // call 0x00401020 ; nop ; nop ; ret
        let code = vec![0xE8, 0x1B, 0x00, 0x00, 0x00, 0x90, 0x90, 0xC3];
        let (pe, data) = module_with(&code);
        let analysis = analyze(&pe, &data, 16);
        let function = analysis
            .functions
            .iter()
            .find(|function| function.start == 0x0040_1000)
            .expect("the function of the entry point is missing");
        assert_eq!(function.blocks.len(), 2);
        assert_eq!(function.blocks[0].addr, 0x0040_1000);
        assert_eq!(function.blocks[0].insns.len(), 1);
        assert_eq!(function.blocks[1].addr, 0x0040_1005);
        assert_eq!(function.blocks[1].insns.len(), 3);
    }

    /// An analyzer over the module given.
    fn analyzer_of<'a>(pe: &'a Pe, data: &'a [u8]) -> Analyzer<'a> {
        Analyzer {
            pe,
            data,
            cache: HashMap::new(),
            functions: Vec::new(),
            definite_starts: HashSet::new(),
            rejected_speculative: HashSet::new(),
            blocks: HashSet::new(),
            definite_queue: Vec::new(),
            speculative_queue: Vec::new(),
            unsupported: Vec::new(),
            instructions: 0,
        }
    }

    #[test]
    fn the_cases_of_a_switch_are_after_the_address_of_the_table() {
        // The compiler puts the table of the cases next to the
        // address the jump names, and the first word of it is not a
        // case: the cases are the words that follow it.
        let mut code = vec![0x00; 0x14];
        code.extend_from_slice(&[0x20, 0x10, 0x40, 0x00]);
        code.extend_from_slice(&[0x30, 0x10, 0x40, 0x00]);
        code.extend_from_slice(&[0x40, 0x10, 0x40, 0x00]);
        let (pe, data) = module_with(&code);
        let analyzer = analyzer_of(&pe, &data);
        // The word at 0x00401010 is not a case: the cases are the
        // words that follow it.
        assert_eq!(
            analyzer.jump_table(0x0040_1010),
            vec![0x0040_1020, 0x0040_1030, 0x0040_1040]
        );
    }

    #[test]
    fn the_cases_of_a_switch_are_before_the_address_of_the_table() {
        // The other way round: the jump reads the table with an index
        // that starts before it.
        let mut code = vec![0x20, 0x10, 0x40, 0x00];
        code.extend_from_slice(&[0x30, 0x10, 0x40, 0x00]);
        code.extend_from_slice(&[0x40, 0x10, 0x40, 0x00]);
        code.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
        let (pe, data) = module_with(&code);
        let analyzer = analyzer_of(&pe, &data);
        // The table is at 0x00401000 and the jump names 0x00401010.
        assert_eq!(
            analyzer.jump_table(0x0040_1010),
            vec![0x0040_1020, 0x0040_1030, 0x0040_1040]
        );
    }

    #[test]
    fn the_address_of_a_function_pushed_by_the_game_is_found() {
        // The C library pushes the address of a handler of the exit,
        // and that function does not start on a word: the address is
        // followed anyway.
        let mut code = vec![0x68, 0xE2, 0x10, 0x40, 0x00, 0xC3];
        code.resize(0xE2, 0x00);
        code.push(0xC3);
        let (pe, data) = module_with(&code);
        let analysis = analyze(&pe, &data, 16);
        assert!(analysis
            .functions
            .iter()
            .flat_map(|function| &function.blocks)
            .any(|block| block.addr == 0x0040_10E2));
    }

    #[test]
    fn the_address_of_a_function_kept_by_the_game_is_found() {
        // The game keeps the address of a function in a register and
        // calls it later: the address is followed anyway.
        let mut code = vec![0xB8, 0xE2, 0x10, 0x40, 0x00, 0xC3];
        code.resize(0xE2, 0x00);
        code.push(0xC3);
        let (pe, data) = module_with(&code);
        let analysis = analyze(&pe, &data, 16);
        assert!(analysis
            .functions
            .iter()
            .flat_map(|function| &function.blocks)
            .any(|block| block.addr == 0x0040_10E2));
    }

    #[test]
    fn the_block_of_data_is_not_emitted() {
        // The entry point jumps to the table of jumps, that is data.
        let mut code = vec![0xEB, 0x00];
        code.extend_from_slice(&TABLE);
        let (pe, data) = module_with(&code);
        let analysis = analyze(&pe, &data, 16);
        let function = analysis
            .functions
            .iter()
            .find(|function| function.start == 0x0040_1000)
            .expect("the function of the entry point is missing");
        assert_eq!(function.blocks.len(), 1);
        assert_eq!(function.blocks[0].addr, 0x0040_1000);
    }

    #[test]
    fn the_short_count_jump_is_a_branch() {
        // jcxz tests cx, not ecx: the prefix 0x67 picks the short
        // register. The block ends at the jump and both sides follow.
        // jcxz +2 ; nop ; nop ; nop ; ret
        let code = vec![0x67, 0xE3, 0x02, 0x90, 0x90, 0x90, 0xC3];
        let (pe, data) = module_with(&code);
        let analysis = analyze(&pe, &data, 16);
        let function = analysis
            .functions
            .iter()
            .find(|function| function.start == 0x0040_1000)
            .expect("the function of the entry point is missing");
        assert_eq!(function.blocks.len(), 3);
        assert_eq!(function.blocks[0].insns.len(), 1);
        let (parts, report) = crate::codegen::generate(&pe, &analysis);
        assert!(report.unsupported.is_empty(), "{:?}", report.unsupported);
        let source: String = parts.iter().map(|part| part.source.clone()).collect();
        assert!(source.contains("if (cpu.r(Reg::Ecx) & 0xffff) == 0 {"));
    }

    #[test]
    fn the_loop_goes_back_to_a_block_of_its_own() {
        // loop +2 ; nop ; ret ; ret
        let code = vec![0xE2, 0x02, 0x90, 0xC3, 0xC3];
        let (pe, data) = module_with(&code);
        let analysis = analyze(&pe, &data, 16);
        let function = analysis
            .functions
            .iter()
            .find(|function| function.start == 0x0040_1000)
            .expect("the function of the entry point is missing");
        assert_eq!(function.blocks.len(), 3);
        assert!(function.blocks.iter().any(|block| block.addr == 0x0040_1004));
        let (parts, report) = crate::codegen::generate(&pe, &analysis);
        assert!(report.unsupported.is_empty(), "{:?}", report.unsupported);
        let source: String = parts.iter().map(|part| part.source.clone()).collect();
        assert!(source.contains("bb_00401004"));
    }

    #[test]
    fn speculative_data_pointers_with_privileged_opcodes_are_rejected() {
        // Entry point returns cleanly; .rdata points to valid ret (0x401001)
        // and to bogus bytes `cli ; ret` (0x401002).
        let (mut pe, mut data) = module_with(&[0xC3, 0xC3, 0xFA, 0xC3]);
        pe.sections.push(Section {
            name: ".rdata".into(),
            virtual_address: 0x2000,
            virtual_size: 8,
            raw_offset: 0x400,
            raw_size: 8,
            characteristics: 0x4000_0040,
        });
        data.extend_from_slice(&0x0040_1001u32.to_le_bytes());
        data.extend_from_slice(&0x0040_1002u32.to_le_bytes());
        let analysis = analyze(&pe, &data, 16);
        assert!(analysis.functions.iter().any(|f| f.start == 0x0040_1001));
        assert!(!analysis.functions.iter().any(|f| f.start == 0x0040_1002));
    }

    #[test]
    fn definite_function_keeps_valid_block_and_drops_trailing_data_block() {
        // call 0x00401008 ; cli ; ret  (at 0x401005 is trailing data block)
        let code = vec![0xE8, 0x03, 0x00, 0x00, 0x00, 0xFA, 0xC3, 0x90, 0xC3];
        let (pe, data) = module_with(&code);
        let analysis = analyze(&pe, &data, 16);
        let entry = analysis
            .functions
            .iter()
            .find(|f| f.start == 0x0040_1000)
            .expect("entry function missing");
        assert!(entry.blocks.iter().any(|b| b.addr == 0x0040_1000));
        assert!(!entry.blocks.iter().any(|b| b.addr == 0x0040_1005));
    }
}
