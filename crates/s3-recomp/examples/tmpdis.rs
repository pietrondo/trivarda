use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let from: u32 = u32::from_str_radix(&args[2], 16).unwrap();
    let count: usize = args[3].parse().unwrap();
    let data = std::fs::read(path).unwrap();
    let pe = s3_recomp::pe::Pe::parse(&data).unwrap();
    let image = pe.image(&data);
    let base = 0x400000u32;
    let rva = from - base;
    let off = pe.rva_to_offset(rva).unwrap();
    let code = &image[off..];
    let insns = s3_recomp::decode::disassemble(code, from).unwrap();
    for insn in insns.iter().take(count) {
        let ops: Vec<String> = insn
            .ops
            .iter()
            .map(|op| format!("{:?}", op.kind))
            .collect();
        println!("0x{:08X} {} {}", insn.addr, insn.mnemonic, ops.join(", "));
    }
}
