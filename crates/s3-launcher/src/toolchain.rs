//! The Rust toolchain the build needs.
//!
//! The translated game is Rust source, so it is compiled on the machine of
//! the player. When that machine has no Rust, the toolchain is downloaded
//! and installed there, as the other recomps bring their own compiler.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The name of the program of the toolchain on this system.
fn program(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// Looks for a program in the path of the system.
fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for folder in std::env::split_paths(&path) {
        let candidate = folder.join(program(name));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// The folder of the portable toolchain inside the data folder.
pub fn root() -> PathBuf {
    crate::config::data_dir().join("toolchain")
}

/// The cargo home of the portable toolchain.
pub fn cargo_home() -> PathBuf {
    root().join("cargo")
}

/// The rustup home of the portable toolchain.
pub fn rustup_home() -> PathBuf {
    root().join("rustup")
}

/// Where cargo is, when the machine has the Rust toolchain.
pub fn cargo() -> Option<PathBuf> {
    let portable = cargo_home().join("bin").join(program("cargo"));
    if portable.is_file() {
        return Some(portable);
    }
    if let Ok(path) = std::env::var("CARGO") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let home = home_folder()?;
    let path = home.join(".cargo/bin").join(program("cargo"));
    if path.is_file() {
        return Some(path);
    }
    which("cargo")
}

/// Gives a command the folders of the portable toolchain, when it uses it.
pub fn configure(command: &mut Command, cargo: &Path) {
    if cargo.starts_with(root()) {
        command.env("CARGO_HOME", cargo_home());
        command.env("RUSTUP_HOME", rustup_home());
    }
}

/// The folder of the user.
fn home_folder() -> Option<PathBuf> {
    for name in ["USERPROFILE", "HOME"] {
        if let Ok(home) = std::env::var(name) {
            if !home.trim().is_empty() {
                return Some(PathBuf::from(home));
            }
        }
    }
    None
}

/// Downloads and installs the Rust toolchain, and says where cargo is.
///
/// The toolchain is the one of rustup, the installer of Rust. On Windows
/// the GNU one is taken, because it carries its own linker and needs no
/// Visual Studio.
pub fn install(progress: &mut dyn FnMut(&str)) -> Result<PathBuf, String> {
    let _ = std::fs::create_dir_all(cargo_home());
    let _ = std::fs::create_dir_all(rustup_home());
    let temp = root().join("tmp");
    std::fs::create_dir_all(&temp)
        .map_err(|error| format!("cannot create {}: {error}", temp.display()))?;
    if cfg!(windows) {
        let installer = temp.join("rustup-init.exe");
        let url = "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe";
        progress("Downloading the Rust toolchain");
        download(url, &installer)?;
        progress("Installing the Rust toolchain");
        let result = Command::new(&installer)
            .args([
                "-y",
                "--profile",
                "minimal",
                "--default-toolchain",
                "stable",
                "--default-host",
                "x86_64-pc-windows-gnu",
                "--no-modify-path",
            ])
            .env("CARGO_HOME", cargo_home())
            .env("RUSTUP_HOME", rustup_home())
            .status();
        let _ = std::fs::remove_file(&installer);
        match result {
            Ok(status) if status.success() => {}
            Ok(status) => return Err(format!("the installer of Rust ended with {status}")),
            Err(error) => return Err(format!("the installer of Rust could not be started: {error}")),
        }
    } else {
        let installer = temp.join("rustup-init.sh");
        let url = "https://sh.rustup.rs";
        progress("Downloading the Rust toolchain");
        download(url, &installer)?;
        progress("Installing the Rust toolchain");
        let result = Command::new("sh")
            .arg(&installer)
            .args([
                "-y",
                "--profile",
                "minimal",
                "--default-toolchain",
                "stable",
                "--no-modify-path",
            ])
            .env("CARGO_HOME", cargo_home())
            .env("RUSTUP_HOME", rustup_home())
            .status();
        let _ = std::fs::remove_file(&installer);
        match result {
            Ok(status) if status.success() => {}
            Ok(status) => return Err(format!("the installer of Rust ended with {status}")),
            Err(error) => return Err(format!("the installer of Rust could not be started: {error}")),
        }
    }
    cargo().ok_or_else(|| "Rust is installed, but cargo is not where it should be".to_string())
}

/// Puts a file on the disk, from what a link gives.
fn download(url: &str, path: &Path) -> Result<(), String> {
    let response = ureq_get(url)?;
    std::fs::write(path, response).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// The simplest way to fetch a file: the program of the system.
fn ureq_get(url: &str) -> Result<Vec<u8>, String> {
    let (program, args): (&str, Vec<String>) = if cfg!(windows) {
        (
            "powershell",
            vec![
                "-NoProfile".to_string(),
                "-Command".to_string(),
                format!(
                    "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
                     (New-Object Net.WebClient).DownloadData('{}')",
                    url
                ),
            ],
        )
    } else {
        (
            "curl",
            vec!["-sSfL".to_string(), "--output".to_string(), "-".to_string(), url.to_string()],
        )
    };
    let output = Command::new(program)
        .args(&args)
        .output()
        .map_err(|error| format!("{program} could not be started: {error}"))?;
    if !output.status.success() {
        return Err(format!("{url} could not be downloaded"));
    }
    Ok(output.stdout)
}
