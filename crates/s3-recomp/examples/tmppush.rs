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
    ];
    for (name, iat) in sites {
        let pattern: Vec<u8> = {
            let mut p = vec![0xFF, 0x15];
            p.extend_from_slice(&iat.to_le_bytes());
            p
        };
        let mut at = 0usize;
        while let Some(found) = image[at..].windows(6).position(|w| w == pattern.as_slice()) {
            let call = at + found;
            // find the MSVC SEH prologue: push -1 / push imm32
            let mut start = call;
            while start > call.saturating_sub(0x800) {
                if image[start] == 0x6A && image[start + 1] == 0xFF && image[start + 2] == 0x68 {
                    break;
                }
                start -= 1;
            }
            let insns = s3_recomp::decode::disassemble(&image[start..call], base + start as u32)
                .unwrap();
            // the arguments are pushed after the space of the frame is taken
            let mut body_start = 0usize;
            for (index, insn) in insns.iter().enumerate() {
                if insn.mnemonic == "sub" {
                    body_start = index + 1;
                }
            }
            let mut pushes = 0usize;
            let mut detail = Vec::new();
            for insn in insns.iter().skip(body_start) {
                if insn.mnemonic == "push" {
                    pushes += 1;
                    detail.push(insn.mnemonic.clone());
                }
            }
            println!("{name} call {:08X}: args = {pushes}", base + call as u32);
            at = call + 6;
        }
    }
}
