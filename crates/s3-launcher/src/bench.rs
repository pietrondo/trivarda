//! The command that runs the translated game with a bench script.
//!
//! The game is started without a window of its own: the runtime keeps the
//! screen of DirectDraw in the memory of the guest. The script gives the
//! input, takes the screenshots and stops the game; the summary of the
//! run is printed when the game leaves.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{copy, setup, toolchain};

pub fn run(args: &[String], data_dir: &Path) -> Result<i32, String> {
    let mut script: Option<PathBuf> = None;
    let mut game_folder: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut rebuild = false;
    for arg in args {
        if let Some(value) = arg.strip_prefix("--out=") {
            out = Some(PathBuf::from(value));
            continue;
        }
        if let Some(value) = arg.strip_prefix("--game=") {
            game_folder = Some(PathBuf::from(value));
            continue;
        }
        if arg == "--rebuild" {
            rebuild = true;
            continue;
        }
        if arg.starts_with("--") {
            continue;
        }
        if script.is_none() {
            script = Some(PathBuf::from(arg));
        } else if game_folder.is_none() {
            game_folder = Some(PathBuf::from(arg));
        }
    }
    let script = script.ok_or(
        "usage: s3-launcher bench <script> [game folder] [--game=<folder>] [--out=<dir>] [--rebuild]",
    )?;
    if let Err(error) = std::fs::read_to_string(&script) {
        return Err(format!("cannot read script {}: {error}", script.display()));
    }
    let script = absolute(&script);

    std::fs::create_dir_all(data_dir).map_err(|error| error.to_string())?;
    let data_dir = absolute(data_dir);
    let game = copy::locate(game_folder.as_deref())?;
    let game_root = absolute(&game.root);
    let game_exe = absolute(&game.exe);

    let guest = setup::guest(&data_dir);
    if rebuild || setup::needs_build(&data_dir, &guest) {
        let cargo = toolchain::cargo().ok_or("no cargo found to build the translated game")?;
        let mut progress = |step: setup::Step| match step {
            setup::Step::Phase(phase) => println!("{}", phase.caption("en")),
            setup::Step::Line(line) => println!("{line}"),
        };
        let outcome = setup::run(&game, &data_dir, crate::MAX_FUNCTIONS, &cargo, &mut progress)?;
        if !outcome.built {
            return Err(outcome
                .build_error
                .unwrap_or_else(|| "the translated game did not build".to_string()));
        }
        let _ = std::fs::write(
            setup::version_file(&data_dir),
            format!("{} {}\n", env!("CARGO_PKG_VERSION"), game.sha256),
        );
    }

    let out = out.unwrap_or_else(|| {
        let name = script
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_else(|| "bench".to_string());
        data_dir.join("bench-out").join(name)
    });
    std::fs::create_dir_all(&out).map_err(|error| error.to_string())?;
    let out = absolute(&out);
    // The folder belongs to the bench: the old results of a run go away.
    if let Ok(entries) = std::fs::read_dir(&out) {
        for entry in entries.flatten() {
            let path = entry.path();
            let summary = path.file_name().map(|name| name == "summary.txt").unwrap_or(false);
            let picture = path
                .extension()
                .map(|extension| extension.eq_ignore_ascii_case("png"))
                .unwrap_or(false);
            if summary || picture {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    // The launcher tells the guest that it paints the words of the game:
    // the bench wants them too, to see the words of the screen.
    let _ = std::fs::write(data_dir.join("input.txt"), "o\n");

    let mut command = Command::new(&guest);
    command
        .arg(&game_exe)
        .current_dir(&game_root)
        .env("RECOMP_DATA_DIR", &data_dir)
        .env("RECOMP_BENCH_SCRIPT", &script)
        .env("RECOMP_BENCH_OUT", &out)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window opens for the headless game.
        command.creation_flags(0x0800_0000);
    }
    // The trace of the guest is huge: it is only asked for with
    // RECOMP_BENCH_TRACE, and it goes to a file of its own.
    let trace = std::env::var_os("RECOMP_BENCH_TRACE").is_some();
    if trace {
        command.env("RECOMP_TRACE", "1");
    } else {
        command.env_remove("RECOMP_TRACE");
    }
    let output = command
        .output()
        .map_err(|error| format!("cannot start {}: {error}", guest.display()))?;
    if trace {
        let path = out.join("trace.log");
        let _ = std::fs::write(&path, &output.stderr);
        println!("trace: {}", path.display());
    }

    // The words of the game, as the launcher paints them on the screen.
    let words = data_dir.join("overlay.txt");
    if words.is_file() {
        let _ = std::fs::copy(&words, out.join("overlay.txt"));
    }

    let summary_path = out.join("summary.txt");
    match std::fs::read_to_string(&summary_path) {
        Ok(text) => {
            print!("{text}");
            println!("summary: {}", summary_path.display());
            println!("output: {}", out.display());
        }
        Err(_) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stdout.trim().is_empty() {
                println!("{}", stdout.trim_end());
            }
            eprintln!(
                "the guest left no summary (exit {:?})",
                output.status.code()
            );
            if !stderr.trim().is_empty() {
                eprintln!("{}", stderr.trim_end());
            }
        }
    }
    Ok(match output.status.code() {
        Some(0) => 0,
        Some(1) => 1,
        _ => 2,
    })
}

/// A path the process can use whatever its working directory is.
fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}
