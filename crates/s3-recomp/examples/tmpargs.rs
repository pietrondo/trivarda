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
            let call_addr = base + call as u32;
            // walk backwards: an instruction ends where the next one starts
            let mut chain: Vec<(usize, u32, String)> = Vec::new();
            let mut end = call;
            for _ in 0..40 {
                let mut best: Option<(usize, u32, String)> = None;
                let from = end.saturating_sub(12);
                for off in from..end {
                    let insns = s3_recomp::decode::disassemble(&image[off..off + 16], base + off as u32).unwrap();
                    let Some(insn) = insns.first() else { continue };
                    if insn.addr as usize + insn.len as usize != end {
                        continue;
                    }
                    let text = format!("{} {}", insn.mnemonic, insn.op_str);
                    if best.is_none() {
                        best = Some((off, insn.len as u32, text));
                    }
                }
                match best {
                    Some((off, len, text)) => {
                        chain.push((off, len, text));
                        end = off;
                    }
                    None => break,
                }
            }
            chain.reverse();
            println!("--- {name} at {call_addr:08X} ---");
            for (off, len, text) in chain.iter().take(30) {
                println!("  {:08X} {:>20}  (+{})", base + *off as u32, text, len);
            }
            at = call + 6;
        }
    }
}
