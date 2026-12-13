use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let addr: u32 = u32::from_str_radix(&args[2], 16).unwrap();
    let back: usize = args[3].parse().unwrap();
    let data = std::fs::read(path).unwrap();
    let pe = s3_recomp::pe::Pe::parse(&data).unwrap();
    let image = pe.image(&data);
    let base = pe.image_base;
    let off = (addr - base) as usize;
    let start = off - back;
    let hex: Vec<String> = image[start..off]
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect();
    println!("{}", hex.join(" "));
}
