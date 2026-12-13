use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let data = std::fs::read(path).unwrap();
    let pe = s3_recomp::pe::Pe::parse(&data).unwrap();
    let image = pe.image(&data);
    let base = pe.image_base;
    let sites: Vec<(&str, u32)> = vec![
        ("RegOpenKeyExA", 0x655018),
        ("RegCreateKeyExA", 0x655010),
        ("RegQueryValueExA", 0x655024),
        ("RegSetValueExA", 0x655004),
        ("RegQueryInfoKeyA", 0x655000),
        ("RegEnumKeyExA", 0x65501C),
        ("RegEnumValueA", 0x655020),
        ("RegDeleteKeyA", 0x655014),
        ("RegCloseKey", 0x655008),
    ];
    for (name, iat) in sites {
        let mut pattern: Vec<u8> = vec![0xFF, 0x15];
        pattern.extend_from_slice(&iat.to_le_bytes());
        let mut at = 0usize;
        while let Some(found) = image[at..].windows(6).position(|w| w == pattern.as_slice()) {
            let call = at + found;
            let mut start = call;
            while start > call.saturating_sub(0x3000) {
                if image[start] == 0x6A && image[start + 1] == 0xFF && image[start + 2] == 0x68 {
                    break;
                }
                start -= 1;
            }
            let insns = s3_recomp::decode::disassemble(&image[start..call], base + start as u32).unwrap();
            // the last "sub esp" before the call marks the start of the block of arguments
            let block = match insns.iter().rposition(|i| i.mnemonic == "sub" && i.op_str.contains("esp")) {
                Some(index) => &insns[index..],
                None => &insns[..],
            };
            println!("--- {name} call {:08X} ---", base + call as u32);
            let mut pushes = Vec::new();
            for insn in block {
                if insn.mnemonic == "push" {
                    pushes.push((insn.addr, insn.op_str.clone()));
                } else {
                    println!("      | {:08X} {}", insn.addr, format!("{} {}", insn.mnemonic, insn.op_str));
                }
            }
            println!("      pushes (in order):");
            for (addr, op) in &pushes {
                println!("        {:08X} push {}", addr, op);
            }
            at = call + 6;
        }
    }
}
