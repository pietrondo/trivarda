//! Packs the sources the launcher carries into its binary.
//!
//! The launcher writes the sources of the runtime on the player's
//! machine, so they sit in the binary of the player. Compressed, they
//! take a fifth of the space.

use std::io::Write;
use std::path::PathBuf;

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let runtime = PathBuf::from("../s3-runtime/src");
    let pe = PathBuf::from("../s3-recomp/src/pe.rs");

    // Every source of the runtime goes with the launcher: the crate of
    // the guest is built from them on the machine of the player.
    println!("cargo:rerun-if-changed={}", runtime.display());
    let mut names: Vec<String> = std::fs::read_dir(&runtime)
        .expect("the sources of the runtime")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(!names.is_empty(), "the runtime has no source");

    let mut blob: Vec<u8> = Vec::new();
    let mut table: Vec<(String, usize, usize)> = Vec::new();
    for name in &names {
        let path = runtime.join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        let raw = std::fs::read(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        pack(&mut blob, &mut table, name, &raw);
    }

    // The parser of the PE goes with the guest too.
    println!("cargo:rerun-if-changed={}", pe.display());
    let raw = std::fs::read(&pe)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", pe.display()));
    let mut pe_table = Vec::new();
    pack(&mut blob, &mut pe_table, "pe.rs", &raw);
    let pe_start = pe_table[0].1;
    let pe_len = pe_table[0].2;

    std::fs::write(out.join("embedded.bin"), &blob).expect("cannot write the packed sources");
    let mut code =
        String::from("// The sources the launcher carries, packed by the build script.\n");
    code.push_str("pub const FILES: &[(&str, usize, usize)] = &[\n");
    for (name, start, len) in &table {
        code.push_str(&format!("    ({name:?}, {start}, {len}),\n"));
    }
    code.push_str("];\n");
    code.push_str(&format!("pub const PE: (usize, usize) = ({pe_start}, {pe_len});\n"));
    code.push_str("pub const BLOB: &[u8] = include_bytes!(\"embedded.bin\");\n");
    std::fs::write(out.join("embedded.rs"), code).expect("cannot write the table of the sources");
}

/// Packs one source and keeps where it is in the blob.
fn pack(blob: &mut Vec<u8>, table: &mut Vec<(String, usize, usize)>, name: &str, raw: &[u8]) {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    encoder.write_all(raw).expect("cannot compress a source");
    let packed = encoder.finish().expect("cannot compress a source");
    let start = blob.len();
    blob.extend_from_slice(&packed);
    table.push((name.to_string(), start, packed.len()));
}
