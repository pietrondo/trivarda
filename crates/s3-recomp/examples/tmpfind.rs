use std::env;

// Finds the calls of the game to a place of the program: the game calls the
// wrappers of the C library of Windows, and they live in one range.
fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let from = u32::from_str_radix(args[2].trim_start_matches("0x"), 16).unwrap();
    let to = u32::from_str_radix(args[3].trim_start_matches("0x"), 16).unwrap();
    let data = std::fs::read(path).unwrap();
    let pe = s3_recomp::pe::Pe::parse(&data).unwrap();
    let image = pe.image(&data);
    let base = pe.image_base;
    let mut at = 0usize;
    while at + 5 <= image.len() {
        if image[at] == 0xE8 {
            let rel = i32::from_le_bytes([
                image[at + 1],
                image[at + 2],
                image[at + 3],
                image[at + 4],
            ]);
            let target = (base as i64 + at as i64 + 5 + rel as i64) as u32;
            if target >= from && target <= to {
                println!("call at {:08X} -> {:08X}", base + at as u32, target);
            }
        }
        at += 1;
    }
}
