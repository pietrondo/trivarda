use super::*;

use crate::pe::Section;

use super::blocks::Analyzer;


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
