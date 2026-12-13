use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let want: u32 = u32::from_str_radix(&args[2], 16).unwrap();
    let data = std::fs::read(path).unwrap();
    let pe = s3_recomp::pe::Pe::parse(&data).unwrap();
    let analysis = s3_recomp::analyze::analyze(&pe, &data, 40000);
    let mut found_start = false;
    let mut found_block = false;
    for function in &analysis.functions {
        if function.start == want {
            found_start = true;
        }
        for block in &function.blocks {
            if block.addr == want {
                found_block = true;
            }
        }
    }
    println!("functions {}", analysis.functions.len());
    println!("{want:#x} is a function: {found_start}, is a block: {found_block}");
}
