use std::env;

// Reads the game and says how far the translation gets: the functions, the
// blocks, the instructions and the ones that are not translated. It also
// says if a block is in the translation.

fn main() {
    let args: Vec<String> = env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let translation = s3_recomp::translate(&data, 40000).unwrap();
    println!(
        "report:   functions {} blocks {} instructions {} not translated {}",
        translation.report.functions,
        translation.report.blocks,
        translation.report.instructions,
        translation.report.unsupported.len()
    );
    if let Some(want) = args.get(2) {
        let want = u32::from_str_radix(want.trim_start_matches("0x"), 16).unwrap();
        let found = translation
            .parts
            .iter()
            .any(|part| part.source.contains(&format!("bb_{want:08X}")));
        println!("block {want:08X}: {}", if found { "translated" } else { "missing" });
    }
}
