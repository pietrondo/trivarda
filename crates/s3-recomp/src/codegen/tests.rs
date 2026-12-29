use super::*;

use crate::decode::{Insn, Op, OpKind};

use super::calls::call_lines;
use super::emitter::Emitter;
use super::stmt::{imul_operands, Stmt};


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

#[test]
fn the_name_of_an_import_cannot_break_the_generated_code() {
    // A name with a quote in it would end the string of the generated code,
    // and a name with a newline in it would end the comment that names it:
    // the code that is generated must stay the code it was.
    let pe_with = |dll: &str, name: &str| Pe {
        machine: 0x014c,
        image_base: 0x0040_0000,
        entry_rva: 0x1000,
        size_of_image: 0x2000,
        sections: Vec::new(),
        imports: vec![crate::pe::Import {
            dll: dll.to_string(),
            name: name.to_string(),
            iat_rva: 0x2000,
        }],
    };
    let analysis = Analysis {
        functions: Vec::new(),
        unsupported: Vec::new(),
        instructions: 0,
    };
    let guest_of = |pe: &Pe| {
        let (parts, _) = generate(pe, &analysis);
        parts
            .iter()
            .find(|part| part.name == "guest")
            .expect("the guest part is missing")
            .source
            .clone()
    };
    let guest = guest_of(&pe_with("KERNEL32.dll\".fn main() { /*", "ExitProcess\"\n"));
    assert!(
        guest.contains(r#"call_import(cpu, "KERNEL32.dll\".fn main() { /*", "ExitProcess\"\n")"#),
        "{guest}"
    );
    // The name must not put a line of its own into the program.
    let clean = guest_of(&pe_with("KERNEL32.dll", "ExitProcess"));
    assert_eq!(guest.lines().count(), clean.lines().count());
}
