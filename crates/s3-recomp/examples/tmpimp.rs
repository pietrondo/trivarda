use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let data = std::fs::read(path).unwrap();
    let pe = s3_recomp::pe::Pe::parse(&data).unwrap();
    println!("base {:08X} size {:X}", pe.image_base, pe.size_of_image);
    for import in &pe.imports {
        println!(
            "{} {:?} iat {:08X}",
            import.dll, import.name, pe.image_base + import.iat_rva
        );
    }
}
