use std::env;

// Replicates the walk of the analyzer to see where a function is lost.

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let want: u32 = u32::from_str_radix(args[2].trim_start_matches("0x"), 16).unwrap();
    let data = std::fs::read(path).unwrap();
    let pe = s3_recomp::pe::Pe::parse(&data).unwrap();
    let base = pe.image_base;

    // The same decoding the analyzer does.
    let decode_at = |addr: u32| -> Option<s3_recomp::decode::Insn> {
        let rva = addr.wrapping_sub(base);
        let section = pe.section_of(rva)?;
        let offset_in_section = rva - section.virtual_address;
        let available = (section.virtual_size.max(section.raw_size) - offset_in_section) as usize;
        let bytes = pe.bytes_at_rva(&data, rva, available.min(80))?;
        let decoded = s3_recomp::decode::disassemble(bytes, addr).ok()?;
        decoded.into_iter().find(|i| i.addr == addr)
    };

    let mut leaders = vec![want];
    let mut seen: Vec<u32> = Vec::new();
    let mut queue: Vec<u32> = Vec::new();
    while let Some(leader) = leaders.pop() {
        if seen.contains(&leader) {
            continue;
        }
        seen.push(leader);
        println!("--- block {leader:08X} ---");
        let mut current = leader;
        let mut count = 0;
        loop {
            let insn = match decode_at(current) {
                Some(insn) => insn,
                None => {
                    println!("  DECODE FAILS at {current:08X}");
                    break;
                }
            };
            println!("  {:08X} {} {}", insn.addr, insn.mnemonic, insn.op_str);
            count += 1;
            let next = insn.addr + insn.len as u32;
            match insn.mnemonic.as_str() {
                "jmp" => {
                    if let Some(op) = insn.ops.first() {
                        if let s3_recomp::decode::OpKind::Imm(value) = op.kind {
                            leaders.push(value as u32);
                        } else {
                            println!("  indirect jmp");
                        }
                    }
                    break;
                }
                "ret" => break,
                "call" => {
                    if let Some(op) = insn.ops.first() {
                        if let s3_recomp::decode::OpKind::Imm(value) = op.kind {
                            queue.push(value as u32);
                        }
                    }
                }
                _ => {}
            }
            if insn.mnemonic.starts_with("j") && insn.mnemonic != "jmp" {
                if let Some(op) = insn.ops.first() {
                    if let s3_recomp::decode::OpKind::Imm(value) = op.kind {
                        leaders.push(value as u32);
                    }
                }
                leaders.push(next);
                break;
            }
            current = next;
            if count > 300 {
                break;
            }
        }
    }
    println!("--- calls found: {queue:?} ---");
}