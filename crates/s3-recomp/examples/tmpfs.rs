use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let data = std::fs::read(path).unwrap();
    let pe = s3_recomp::pe::Pe::parse(&data).unwrap();
    let image = pe.image(&data);
    let base = pe.image_base;
    // cerca le scritture a fs:[0] : 64 A3 00 00 00 00 (mov fs:[0], eax)
    let pat: Vec<u8> = vec![0x64, 0xA3, 0x00, 0x00, 0x00, 0x00];
    let mut at = 0usize;
    while let Some(found) = image[at..].windows(6).position(|w| w == pat.as_slice()) {
        let site = at + found;
        let start = site.saturating_sub(40);
        let insns = s3_recomp::decode::disassemble(&image[start..site + 24], base + start as u32).unwrap();
        println!("--- fs:[0] write at {:08X} ---", base + site as u32);
        for insn in &insns {
            println!("   {:08X}  {}", insn.addr, format!("{} {}", insn.mnemonic, insn.op_str));
        }
        at = site + 6;
        if at > 2_000_000 { break; }
    }
}
