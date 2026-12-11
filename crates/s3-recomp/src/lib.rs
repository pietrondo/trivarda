//! The recompiler: it reads the game and writes Rust.
//!
//! The steps are: read the PE file, walk the code from the entry point and
//! write one Rust function per basic block.

pub mod analyze;
pub mod codegen;
pub mod decode;
pub mod pe;

pub struct Translation {
    /// The files of the generated code.
    pub parts: Vec<codegen::Part>,
    pub report: codegen::Report,
}

/// Translates the module in a PE file into Rust source.
pub fn translate(data: &[u8], max_functions: usize) -> Result<Translation, String> {
    let module = pe::Pe::parse(data)?;
    let analysis = analyze::analyze(&module, data, max_functions);
    let (parts, report) = codegen::generate(&module, &analysis);
    Ok(Translation { parts, report })
}
