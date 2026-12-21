use std::env;

// Writes the translated parts into the build folder of the bench, the way
// the setup step does.

fn main() {
    let args: Vec<String> = env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let build = std::path::Path::new(&args[2]);
    let translation = s3_recomp::translate(&data, 40000).unwrap();
    println!(
        "functions {} blocks {} instructions {} not translated {}",
        translation.report.functions,
        translation.report.blocks,
        translation.report.instructions,
        translation.report.unsupported.len()
    );
    let mut changed = Vec::new();
    for part in &translation.parts {
        let path = if part.is_crate {
            build.join(&part.name).join("src").join("lib.rs")
        } else {
            build.join("src").join(format!("{}.rs", part.name))
        };
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        if old != part.source {
            std::fs::write(&path, &part.source).unwrap();
            changed.push(part.name.clone());
        }
    }
    println!("changed: {}", changed.join(", "));
}
