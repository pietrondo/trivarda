use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let source = std::fs::read_to_string(
        "C:/Users/pietr/progetti/thesettler3/crates/s3-runtime/src/win32.rs",
    )
    .unwrap();
    let mut known: Vec<String> = Vec::new();
    for table in ["SUPPORTED", "ANSWERS"] {
        let start = source.find(&format!("const {table}")).unwrap();
        let end = source[start..].find("];\n").unwrap() + start;
        for line in source[start..end].lines() {
            let line = line.trim();
            if !line.starts_with("(") {
                continue;
            }
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() < 4 {
                continue;
            }
            known.push(format!("{}!{}", parts[1].to_lowercase(), parts[3]));
        }
    }
    let data = std::fs::read(path).unwrap();
    let pe = s3_recomp::pe::Pe::parse(&data).unwrap();
    let mut missing = Vec::new();
    for import in &pe.imports {
        let name = format!("{}!{}", import.dll.to_lowercase(), import.name);
        if !known.contains(&name) {
            missing.push(name);
        }
    }
    println!("imports {}, known {}, missing {}", pe.imports.len(), known.len(), missing.len());
    for name in &missing {
        println!("  {name}");
    }
}
