//! The setup step: the player's copy is translated and built here.
//!
//! Nothing of the game is shipped. The translation is made on the player's
//! machine, from the copy the player owns, and stays there.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::copy::GameCopy;

const RUNTIME_SRC: &str = include_str!("../../s3-runtime/src/lib.rs");
const WIN32_SRC: &str = include_str!("../../s3-runtime/src/win32.rs");
const PE_SRC: &str = include_str!("../../s3-recomp/src/pe.rs");

pub struct Outcome {
    pub functions: usize,
    pub blocks: usize,
    pub instructions: usize,
    pub unsupported: Vec<String>,
    pub built: bool,
    pub build_error: Option<String>,
    pub guest: PathBuf,
}

/// How the setup says what it is doing: a number from 0 to 1 and the text.
pub type Progress<'a> = &'a mut dyn FnMut(f32, &str);

/// Translates the copy and builds the result.
pub fn run(
    copy: &GameCopy,
    data_dir: &Path,
    max_functions: usize,
    progress: Progress,
) -> Result<Outcome, String> {
    let build = data_dir.join("build");
    let src = build.join("src");
    std::fs::create_dir_all(&src).map_err(|error| error.to_string())?;

    progress(0.1, "Reading the copy of the game");
    let exe = std::fs::read(&copy.exe)
        .map_err(|error| format!("cannot read {}: {error}", copy.exe.display()))?;
    progress(0.2, "Translating the code of the game");
    let translation = s3_recomp::translate(&exe, max_functions)?;

    progress(0.5, "Writing the translated code");
    write(
        &src.join("lib.rs"),
        &format!("{RUNTIME_SRC}\npub mod pe;\npub mod guest;\n"),
    )?;
    write(&src.join("win32.rs"), WIN32_SRC)?;
    write(&src.join("pe.rs"), PE_SRC)?;
    write(&src.join("guest.rs"), &translation.source)?;
    write(&src.join("main.rs"), MAIN_SRC)?;
    write(&build.join("Cargo.toml"), CARGO_TOML)?;

    let mut report = String::new();
    report.push_str("# Translation report\n\n");
    report.push_str(&format!(
        "- functions: {}\n- blocks: {}\n- instructions: {}\n- not translated: {}\n\n",
        translation.report.functions,
        translation.report.blocks,
        translation.report.instructions,
        translation.report.unsupported.len()
    ));
    report.push_str("## Not translated yet\n\n");
    if translation.report.unsupported.is_empty() {
        report.push_str("nothing\n");
    } else {
        for line in &translation.report.unsupported {
            report.push_str(&format!("- {line}\n"));
        }
    }
    write(&build.join("report.md"), &report)?;

    progress(0.6, "Building the translated game");
    let (built, build_error) = build_crate(&build);
    Ok(Outcome {
        functions: translation.report.functions,
        blocks: translation.report.blocks,
        instructions: translation.report.instructions,
        unsupported: translation.report.unsupported,
        built,
        build_error,
        guest: guest(data_dir),
    })
}

/// Builds again from what the last run wrote, without the copy.
pub fn rebuild(data_dir: &Path, progress: Progress) -> Result<Outcome, String> {
    let build = data_dir.join("build");
    if !build.join("src/lib.rs").is_file() {
        return Err("there is no build to make again".to_string());
    }
    progress(0.7, "Building the translated game again");
    let (built, build_error) = build_crate(&build);
    Ok(Outcome {
        functions: 0,
        blocks: 0,
        instructions: 0,
        unsupported: Vec::new(),
        built,
        build_error,
        guest: guest(data_dir),
    })
}

/// The file that says which build is in the data folder.
pub fn version_file(data_dir: &Path) -> PathBuf {
    data_dir.join("build/build.version")
}

/// The game program of the build.
pub fn guest(data_dir: &Path) -> PathBuf {
    let name = if cfg!(windows) { "s3-guest.exe" } else { "s3-guest" };
    data_dir.join("build/target/release").join(name)
}

fn build_crate(build: &Path) -> (bool, Option<String>) {
    let output = match Command::new("cargo")
        .args(["build", "--release", "--offline"])
        .current_dir(build)
        .output()
    {
        Ok(output) => output,
        Err(error) => {
            return (
                false,
                Some(format!("cargo could not be started: {error}")),
            )
        }
    };
    if output.status.success() {
        return (true, None);
    }
    let text = String::from_utf8_lossy(&output.stderr).to_string();
    let tail: Vec<&str> = text.lines().rev().take(40).collect();
    (false, Some(tail.into_iter().rev().collect::<Vec<_>>().join("\n")))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

const CARGO_TOML: &str = r#"[package]
name = "s3-guest"
version = "0.1.0"
edition = "2021"

[lib]
path = "src/lib.rs"

[[bin]]
name = "s3-guest"
path = "src/main.rs"

[profile.release]
opt-level = 2
"#;

const MAIN_SRC: &str = r#"
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(exe) = args.get(1).cloned() else {
        eprintln!("usage: s3-guest <path to S3.EXE>");
        std::process::exit(2);
    };
    let data = match std::fs::read(&exe) {
        Ok(data) => data,
        Err(error) => {
            eprintln!("cannot read {exe}: {error}");
            std::process::exit(2);
        }
    };
    let module = match s3_guest::pe::Pe::parse(&data) {
        Ok(module) => module,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    let mut cpu =
        s3_guest::Cpu::new(module.image_base, module.size_of_image as usize + 0x0400_0000);
    let image = module.image(&data);
    cpu.mem.write_bytes(module.image_base, &image);
    cpu.sr(
        s3_guest::Reg::Esp,
        module.image_base + module.size_of_image + 0x1000,
    );
    let end = s3_guest::guest::run_from(&mut cpu, module.entry_address());
    println!("the guest stopped at 0x{end:08X}");
}
"#;
