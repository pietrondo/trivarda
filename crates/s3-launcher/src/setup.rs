//! The setup step: the player's copy is translated and built here.
//!
//! Nothing of the game is shipped. The translation is made on the player's
//! machine, from the copy the player owns, and stays there.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::copy::GameCopy;
use s3_recomp::codegen::Part;

/// The files of the runtime, the crate the translated game is built
/// against: a change in them does not make the whole game be built
/// again.
const RUNTIME_FILES: &[(&str, &str)] = &[
    ("lib.rs", include_str!("../../s3-runtime/src/lib.rs")),
    ("audio_mixer.rs", include_str!("../../s3-runtime/src/audio_mixer.rs")),
    ("audio_output.rs", include_str!("../../s3-runtime/src/audio_output.rs")),
    ("audio.rs", include_str!("../../s3-runtime/src/audio.rs")),
    ("bench_dots.rs", include_str!("../../s3-runtime/src/bench_dots.rs")),
    ("bench_report.rs", include_str!("../../s3-runtime/src/bench_report.rs")),
    ("bench_run.rs", include_str!("../../s3-runtime/src/bench_run.rs")),
    ("bench_script.rs", include_str!("../../s3-runtime/src/bench_script.rs")),
    ("bench.rs", include_str!("../../s3-runtime/src/bench.rs")),
    ("cpu_alu.rs", include_str!("../../s3-runtime/src/cpu_alu.rs")),
    ("cpu_flags.rs", include_str!("../../s3-runtime/src/cpu_flags.rs")),
    ("cpu.rs", include_str!("../../s3-runtime/src/cpu.rs")),
    ("ddraw_blit.rs", include_str!("../../s3-runtime/src/ddraw_blit.rs")),
    ("ddraw_frame.rs", include_str!("../../s3-runtime/src/ddraw_frame.rs")),
    ("ddraw_surface.rs", include_str!("../../s3-runtime/src/ddraw_surface.rs")),
    ("ddraw_table.rs", include_str!("../../s3-runtime/src/ddraw_table.rs")),
    ("ddraw_text.rs", include_str!("../../s3-runtime/src/ddraw_text.rs")),
    ("ddraw_vtable.rs", include_str!("../../s3-runtime/src/ddraw_vtable.rs")),
    ("ddraw_wide.rs", include_str!("../../s3-runtime/src/ddraw_wide.rs")),
    ("ddraw_words.rs", include_str!("../../s3-runtime/src/ddraw_words.rs")),
    ("ddraw.rs", include_str!("../../s3-runtime/src/ddraw.rs")),
    ("dinput_data.rs", include_str!("../../s3-runtime/src/dinput_data.rs")),
    ("dinput_device.rs", include_str!("../../s3-runtime/src/dinput_device.rs")),
    ("dinput_table.rs", include_str!("../../s3-runtime/src/dinput_table.rs")),
    ("dinput.rs", include_str!("../../s3-runtime/src/dinput.rs")),
    ("dplay_table.rs", include_str!("../../s3-runtime/src/dplay_table.rs")),
    ("dplay.rs", include_str!("../../s3-runtime/src/dplay.rs")),
    ("dsound_buffer.rs", include_str!("../../s3-runtime/src/dsound_buffer.rs")),
    ("dsound_play.rs", include_str!("../../s3-runtime/src/dsound_play.rs")),
    ("dsound_table.rs", include_str!("../../s3-runtime/src/dsound_table.rs")),
    ("dsound.rs", include_str!("../../s3-runtime/src/dsound.rs")),
    ("font_bitmap.rs", include_str!("../../s3-runtime/src/font_bitmap.rs")),
    ("font_gdi.rs", include_str!("../../s3-runtime/src/font_gdi.rs")),
    ("font.rs", include_str!("../../s3-runtime/src/font.rs")),
    ("fpu.rs", include_str!("../../s3-runtime/src/fpu.rs")),
    ("frame_shm.rs", include_str!("../../s3-runtime/src/frame_shm.rs")),
    ("gfx_text.rs", include_str!("../../s3-runtime/src/gfx_text.rs")),
    ("history.rs", include_str!("../../s3-runtime/src/history.rs")),
    ("memory.rs", include_str!("../../s3-runtime/src/memory.rs")),
    ("music_worker.rs", include_str!("../../s3-runtime/src/music_worker.rs")),
    ("music.rs", include_str!("../../s3-runtime/src/music.rs")),
    ("registry.rs", include_str!("../../s3-runtime/src/registry.rs")),
    ("seh.rs", include_str!("../../s3-runtime/src/seh.rs")),
    ("symbols.rs", include_str!("../../s3-runtime/src/symbols.rs")),
    ("threads_run.rs", include_str!("../../s3-runtime/src/threads_run.rs")),
    ("threads.rs", include_str!("../../s3-runtime/src/threads.rs")),
    ("timers.rs", include_str!("../../s3-runtime/src/timers.rs")),
    ("win32_files.rs", include_str!("../../s3-runtime/src/win32_files.rs")),
    ("win32_find.rs", include_str!("../../s3-runtime/src/win32_find.rs")),
    ("win32_gdi32.rs", include_str!("../../s3-runtime/src/win32_gdi32.rs")),
    ("win32_kernel.rs", include_str!("../../s3-runtime/src/win32_kernel.rs")),
    ("win32_library.rs", include_str!("../../s3-runtime/src/win32_library.rs")),
    ("win32_locale.rs", include_str!("../../s3-runtime/src/win32_locale.rs")),
    ("win32_misc.rs", include_str!("../../s3-runtime/src/win32_misc.rs")),
    ("win32_ole32.rs", include_str!("../../s3-runtime/src/win32_ole32.rs")),
    ("win32_paths.rs", include_str!("../../s3-runtime/src/win32_paths.rs")),
    ("win32_process.rs", include_str!("../../s3-runtime/src/win32_process.rs")),
    ("win32_registry.rs", include_str!("../../s3-runtime/src/win32_registry.rs")),
    ("win32_trace.rs", include_str!("../../s3-runtime/src/win32_trace.rs")),
    ("win32_user32.rs", include_str!("../../s3-runtime/src/win32_user32.rs")),
    ("win32_window.rs", include_str!("../../s3-runtime/src/win32_window.rs")),
    ("win32.rs", include_str!("../../s3-runtime/src/win32.rs")),
    ("window.rs", include_str!("../../s3-runtime/src/window.rs")),
];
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

/// Completed milestones are counted, not estimated by duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Read,
    Translate,
    Write,
    Build,
    Rebuild,
}

impl Phase {
    pub fn completed(self) -> u8 {
        match self {
            Self::Read => 0,
            Self::Translate => 1,
            Self::Write => 2,
            Self::Build | Self::Rebuild => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Read => "setup_read",
            Self::Translate => "setup_translate",
            Self::Write => "setup_write",
            Self::Build => "setup_build",
            Self::Rebuild => "setup_rebuild",
        }
    }

    pub fn caption(self, language: &str) -> String {
        let phase = crate::i18n::t(language, "setup_step");
        let label = crate::i18n::t(language, self.label());
        format!("{phase} {}/4: {label}", self.completed() + 1)
    }

}

/// What the setup says while it works.
pub enum Step {
    Phase(Phase),
    /// A line of the output of the tools.
    Line(String),
}

/// How the setup says what it is doing.
pub type Progress<'a> = &'a mut dyn FnMut(Step);

/// Translates the copy and builds the result.
pub fn run(
    copy: &GameCopy,
    data_dir: &Path,
    max_functions: usize,
    cargo: &Path,
    progress: Progress,
) -> Result<Outcome, String> {
    let build = data_dir.join("build");
    let src = build.join("src");
    std::fs::create_dir_all(&src).map_err(|error| error.to_string())?;

    progress(Step::Phase(Phase::Read));
    let exe = std::fs::read(&copy.exe)
        .map_err(|error| format!("cannot read {}: {error}", copy.exe.display()))?;
    progress(Step::Phase(Phase::Translate));
    let translation = s3_recomp::translate(&exe, max_functions)?;

    progress(Step::Phase(Phase::Write));
    // The runtime is a crate of its own.
    write_runtime(&build)?;
    write(
        &src.join("lib.rs"),
        // The names of the blocks are the addresses of the game: they are
        // not in snake case, and the warning of every one of them would
        // cost the build more than the code itself.
        "#![allow(non_snake_case, unreachable_code, unused_parens, unused_variables, unused_mut)]\npub use s3_runtime::*;\npub mod pe;\npub mod guest;\n",
    )?;
    write(&src.join("pe.rs"), PE_SRC)?;
    // The blocks are written in many crates, so the compiler works on
    // all of them at the same time.
    for part in &translation.parts {
        if part.is_crate {
            let dir = build.join(&part.name);
            std::fs::create_dir_all(dir.join("src")).map_err(|error| error.to_string())?;
            let manifest = if part.name == "core" {
                CORE_CARGO_TOML.to_string()
            } else {
                PART_CARGO_TOML.replace("PART_NAME", &part.name)
            };
            write(&dir.join("Cargo.toml"), &manifest)?;
            write(&dir.join("src").join("lib.rs"), &part.source)?;
        } else {
            write(&src.join(format!("{}.rs", part.name)), &part.source)?;
        }
    }
    write(&src.join("main.rs"), MAIN_SRC)?;
    write(&build.join("Cargo.toml"), &cargo_toml(&translation.parts))?;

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

    progress(Step::Phase(Phase::Build));
    let (built, build_error) = build_crate(&build, cargo, progress);
    // The music of the game: the tracks are in the format Ogg Vorbis, and
    // the runtime reads samples of PCM.
    progress(Step::Line("Decoding the music of the game".to_string()));
    match crate::audio::decode_tracks(&copy.root, data_dir) {
        Ok(0) => progress(Step::Line(
            "the copy of the game has no music in it".to_string(),
        )),
        Ok(count) => progress(Step::Line(format!("{count} tracks of music decoded"))),
        Err(error) => progress(Step::Line(format!(
            "the music of the game is not decoded: {error}"
        ))),
    }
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
pub fn rebuild(data_dir: &Path, cargo: &Path, progress: Progress) -> Result<Outcome, String> {
    let build = data_dir.join("build");
    if !build.join("src/lib.rs").is_file() {
        return Err("there is no build to make again".to_string());
    }
    write_runtime(&build)?;
    progress(Step::Phase(Phase::Rebuild));
    let (built, build_error) = build_crate(&build, cargo, progress);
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

fn build_crate(build: &Path, cargo: &Path, progress: Progress) -> (bool, Option<String>) {
    let mut command = Command::new(cargo);
    command
        .args(["build", "--release", "--offline"])
        .current_dir(build)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    crate::toolchain::configure(&mut command, cargo);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window opens while the translated game builds.
        command.creation_flags(0x0800_0000);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return (
                false,
                Some(format!("cargo could not be started: {error}")),
            )
        }
    };
    // What cargo says while it works is shown as it comes: the build takes
    // minutes and the player must see that it is alive.
    let mut tail: Vec<String> = Vec::new();
    if let Some(stderr) = child.stderr.take() {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if tail.len() >= 40 {
                tail.remove(0);
            }
            tail.push(line.clone());
            progress(Step::Line(line));
        }
    }
    match child.wait() {
        Ok(status) if status.success() => (true, None),
        Ok(_) => (false, Some(tail.join("\n"))),
        Err(error) => (false, Some(error.to_string())),
    }
}

fn write_runtime(build: &Path) -> Result<(), String> {
    let runtime = build.join("runtime");
    std::fs::create_dir_all(runtime.join("src")).map_err(|error| error.to_string())?;
    for (name, text) in RUNTIME_FILES {
        write(&runtime.join("src").join(name), text)?;
    }
    write(&runtime.join("Cargo.toml"), RUNTIME_CARGO_TOML)
}

/// True when the build of the data folder has to be made again: the
/// guest is missing, or the runtime in the build is not the one of the
/// launcher.
pub fn needs_build(data_dir: &Path, guest: &Path) -> bool {
    !guest.is_file() || runtime_is_stale(data_dir)
}

/// True when the runtime in the build is not the one the launcher carries.
/// A launcher that changes the runtime must reach the build of the player,
/// or the game keeps running the runtime of before.
pub fn runtime_is_stale(data_dir: &Path) -> bool {
    let src = data_dir.join("build").join("runtime").join("src");
    RUNTIME_FILES.iter().any(|(name, text)| {
        std::fs::read(src.join(name))
            .map(|current| current != text.as_bytes())
            .unwrap_or(true)
    })
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    // Keep Cargo's cached build units fresh when the generator emits
    // exactly the same bytes as on its previous run.
    if std::fs::read(path).is_ok_and(|current| current == text.as_bytes()) {
        return Ok(());
    }
    std::fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// The manifest of the crate of the core, the one that runs the blocks.
const CORE_CARGO_TOML: &str = r#"[package]
name = "s3-core"
version = "0.1.0"
edition = "2021"

[lib]
path = "src/lib.rs"

[dependencies]
s3-runtime = { path = "../runtime" }
"#;

/// The manifest of a crate of blocks. The name of the crate is in it.
const PART_CARGO_TOML: &str = r#"[package]
name = "PART_NAME"
version = "0.1.0"
edition = "2021"

[lib]
path = "src/lib.rs"

[dependencies]
s3-runtime = { path = "../runtime" }
s3-core = { path = "../core" }
"#;

/// The manifest of the crate of the game.
///
/// The crates of the build are members of a workspace, so that the
/// profile is the same for all of them: the runtime keeps the one it has
/// today, the blocks of the game the one they had.
fn cargo_toml(parts: &[Part]) -> String {
    let mut members = vec!["\"runtime\"".to_string(), "\"core\"".to_string()];
    let mut deps = String::new();
    for part in parts {
        if part.is_crate && part.name != "core" {
            members.push(format!("\"{}\"", part.name));
            deps.push_str(&format!("\n{} = {{ path = \"{}\" }}", part.name, part.name));
        }
    }
    format!(
        r#"[workspace]
members = [{}]

[package]
name = "s3-guest"
version = "0.1.0"
edition = "2021"

[lib]
path = "src/lib.rs"

[[bin]]
name = "s3-guest"
path = "src/main.rs"

[dependencies]
s3-runtime = {{ path = "runtime" }}
s3-core = {{ path = "core" }}{}

[profile.release]
opt-level = 3
"#,
        members.join(", "),
        deps
    )
}

/// The manifest of the crate of the runtime, the one the translated
/// game is built against.
const RUNTIME_CARGO_TOML: &str = r#"[package]
name = "s3-runtime"
version = "0.1.0"
edition = "2021"

[lib]
path = "src/lib.rs"
"#;

const MAIN_SRC: &str = r#"
fn main() {
    s3_guest::bench::install();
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
    // The game maps the files of its graphics in the memory of the guest:
    // the whole archive is 233 MB. The sentinels of the runtime are at
    // 0x7FFF_xxxx, so the memory of the game stops under them.
    let top = 0x7F80_0000usize;
    let mut cpu = s3_guest::Cpu::new(module.image_base, top - module.image_base as usize);
    // The game asks where its program is, to find the folder of its
    // data.
    let game = std::fs::canonicalize(&exe).unwrap_or_else(|_| std::path::PathBuf::from(&exe));
    cpu.game_path = game.display().to_string();
    cpu.registry.load_installed_single_player_setting();
    let image = module.image(&data);
    cpu.mem.write_bytes(module.image_base, &image);
    // The import table of the file still holds the names of the functions
    // of the system. The game reads them as pointers, so every slot gets
    // the address of a trampoline that calls the function.
    for (index, import) in module.imports.iter().enumerate() {
        let address = s3_guest::guest::trampoline_address(index);
        cpu.mem.write_u32(module.image_base + import.iat_rva, address);
    }
    cpu.sr(s3_guest::Reg::Esp, cpu.mem.stack_top());
    // The game asks for the functions of DirectDraw at run time: they
    // are registered here, with the names the game knows.
    s3_guest::guest::register_blocks();
    s3_guest::guest::register_symbols();
    s3_guest::bench::attach(&mut cpu);
    let end = s3_guest::threads::run(&mut cpu, module.entry_address());
    s3_guest::bench::finish_normal(&cpu, end);
    println!("the guest stopped at 0x{end:08X}");
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn unchanged_generated_source_keeps_its_timestamp() {
        use std::time::{Duration, SystemTime};

        let nonce = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap();
        let path = std::env::temp_dir().join(format!(
            "s3-source-write-{}-{}.rs", std::process::id(), nonce.as_nanos()
        ));
        write(&path, "original").unwrap();
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        std::fs::OpenOptions::new().write(true).open(&path).unwrap()
            .set_modified(old).unwrap();
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();
        write(&path, "original").unwrap();
        let unchanged = std::fs::metadata(&path).unwrap().modified().unwrap();
        write(&path, "changed").unwrap();
        let changed = std::fs::metadata(&path).unwrap().modified().unwrap();
        let contents = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();

        assert_eq!(unchanged, before);
        assert!(changed > before);
        assert_eq!(contents, "changed");
    }

    #[test]
    fn a_build_with_another_runtime_is_stale() {
        use std::time::{SystemTime, UNIX_EPOCH};

        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let data_dir = std::env::temp_dir().join(format!(
            "s3-runtime-stale-{}-{nonce}",
            std::process::id()
        ));
        let src = data_dir.join("build").join("runtime").join("src");
        std::fs::create_dir_all(&src).unwrap();

        // A build without the runtime of the launcher is stale.
        assert!(runtime_is_stale(&data_dir));
        for (name, text) in RUNTIME_FILES {
            std::fs::write(src.join(name), text).unwrap();
        }
        assert!(!runtime_is_stale(&data_dir));

        // One file with other bytes is enough to be stale again.
        std::fs::write(src.join("win32.rs"), "other").unwrap();
        assert!(runtime_is_stale(&data_dir));

        std::fs::remove_dir_all(&data_dir).unwrap();
    }

    #[test]
    fn a_build_is_needed_when_the_guest_or_the_runtime_is_missing() {
        use std::time::{SystemTime, UNIX_EPOCH};

        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let data_dir = std::env::temp_dir().join(format!(
            "s3-needs-build-{}-{nonce}",
            std::process::id()
        ));
        let src = data_dir.join("build").join("runtime").join("src");
        std::fs::create_dir_all(&src).unwrap();
        let guest = data_dir.join("build").join("s3-guest.exe");

        // No guest: the build is needed.
        assert!(needs_build(&data_dir, &guest));
        std::fs::write(&guest, b"guest").unwrap();
        for (name, text) in RUNTIME_FILES {
            std::fs::write(src.join(name), text).unwrap();
        }
        assert!(!needs_build(&data_dir, &guest));

        // The runtime of before: the build is needed again.
        std::fs::write(src.join("win32.rs"), "other").unwrap();
        assert!(needs_build(&data_dir, &guest));

        std::fs::remove_dir_all(&data_dir).unwrap();
    }

    #[test]
    fn embedded_runtime_contains_every_source_file() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../s3-runtime/src");
        let files = std::fs::read_dir(source)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect::<BTreeSet<_>>();
        let embedded = RUNTIME_FILES.iter().map(|(name, _)| name.to_string()).collect::<BTreeSet<_>>();
        assert_eq!(files, embedded);
        assert_eq!(embedded.len(), RUNTIME_FILES.len(), "duplicate embedded files");
    }
}
