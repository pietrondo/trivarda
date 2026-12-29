//! The launcher of The Settlers 3 recomp.
//!
//! It finds the copy of the game the player owns, checks it and builds the
//! translated game from it. Nothing of the game is shipped with it.
//!
//! Without a command the window of the launcher opens. The setup step
//! ("prepare") is the windowless mode the RecompLauncher runs: it prints
//! the lines of its progress and ends with a code.

mod audio;
mod bench;
mod config;
mod copy;
mod game_menu;
mod gamepad;
mod gfx;
mod gui;
mod home;
mod i18n;
mod installer;
mod news;
mod setup;
mod toolchain;

use std::path::{Path, PathBuf};
use std::process::Command;

/// How many functions the translation takes on. More takes longer.
const MAX_FUNCTIONS: usize = 40000;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("");
    if command == "bench" {
        let code = match bench::run(&args[2..], &config::data_dir()) {
            Ok(code) => code,
            Err(error) => {
                eprintln!("{error}");
                1
            }
        };
        std::process::exit(code);
    }
    let mut folder: Option<PathBuf> = None;
    let mut language: Option<String> = None;
    let mut max_functions = MAX_FUNCTIONS;
    for arg in args.iter().skip(2) {
        if let Some(path) = arg.strip_prefix("--game=") {
            folder = Some(PathBuf::from(path));
            continue;
        }
        // How many functions the translation takes on: fewer is faster.
        if let Some(value) = arg.strip_prefix("--max-functions=") {
            max_functions = value.parse().unwrap_or(MAX_FUNCTIONS);
            continue;
        }
        if arg.starts_with("--") {
            continue;
        }
        if folder.is_none() {
            folder = Some(PathBuf::from(arg));
        } else if language.is_none() && is_ui_language(arg) {
            language = Some(arg.clone());
        }
    }

    let data_dir = config::data_dir();
    for folder in ["saves", "logs"] {
        let _ = std::fs::create_dir_all(data_dir.join(folder));
    }
    let settings_path = data_dir.join("settings.toml");
    let mut settings = config::Settings::load(&settings_path);
    if let Some(language) = language {
        settings.ui_language = language;
    }
    // The game may come from an installer: it is laid out first, and the
    // folder of the game is then the folder it was laid out in.
    let folder = match folder.as_deref() {
        Some(path) if installer::is_installer(path) => {
            let root = installer::folder_of(path, &data_dir);
            match installer::extract(path, &root) {
                Ok(report) => {
                    println!(
                        "{} {} ({} MiB, {} named) {}",
                        i18n::t(&settings.ui_language, "installed"),
                        report.files,
                        report.bytes / 1048576,
                        report.named,
                        report.root.display()
                    );
                    Some(root)
                }
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(1);
                }
            }
        }
        _ => folder,
    };
    if let Some(path) = &folder {
        settings.game_folder = path.display().to_string();
    }
    if let Err(error) = settings.save(&settings_path) {
        eprintln!("{error}");
    }

    let result = match command {
        // Without a command the window of the launcher opens.
        "" => {
            gui::run(settings, data_dir, false);
            Ok(())
        }
        "prepare" | "setup" => {
            prepare_step(folder.as_deref(), &settings, &data_dir, &args, max_functions)
        }
        "detect" | "info" => describe(folder.as_deref(), &settings),
        "install" => {
            // The installer was laid out above.
            match folder.as_deref() {
                Some(path) => {
                    println!("{}", path.display());
                    Ok(())
                }
                None => Err("give the installer to lay out".to_string()),
            }
        }
        "run" => start(folder.as_deref(), &settings, &data_dir),
        "play" => {
            gui::run(settings, data_dir, true);
            Ok(())
        }
        "home" => show_home(folder.as_deref(), &settings, &data_dir),
        _ => {
            print_help();
            Ok(())
        }
    };

    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

/// The setup step: it translates the copy of the game and builds it.
///
/// It asks nothing and shows no window: everything it needs comes from its
/// arguments. It prints the lines of its progress and ends with a code.
fn prepare_step(
    folder: Option<&Path>,
    settings: &config::Settings,
    data_dir: &Path,
    args: &[String],
    max_functions: usize,
) -> Result<(), String> {
    let language = &settings.ui_language;
    let version = env!("CARGO_PKG_VERSION");
    let build = data_dir.join("build");
    let version_file = setup::version_file(data_dir);
    let guest = setup::guest(data_dir);

    let copy = match folder {
        Some(path) => match copy::locate(Some(path)) {
            Ok(game) => Some(game),
            Err(_error) => {
                println!(
                    "wrong-input game {}",
                    i18n::t(language, "wrong_copy")
                );
                std::process::exit(1);
            }
        },
        None => None,
    };

    // The pictures of the game: bigger, when the player asks for them.
    // They are written in the data folder: the game reads them first.
    if let Some(game) = &copy {
        match gfx::apply(&game.root, data_dir, settings.bigger_pictures) {
            Ok(report) => {
                if report.pictures > 0 {
                    println!(
                        "{}",
                        i18n::t(language, "pictures_bigger")
                            .replace("{}", &report.pictures.to_string())
                    );
                }
                if report.removed > 0 {
                    println!(
                        "{}",
                        i18n::t(language, "pictures_removed")
                            .replace("{}", &report.removed.to_string())
                    );
                }
            }
            Err(error) => eprintln!("{error}"),
        }
    }

    // The build of this copy is already there: nothing to do.
    if let Some(game) = &copy {
        let wanted = format!("{version} {}", game.sha256);
        let current = std::fs::read_to_string(&version_file).unwrap_or_default();
        if current.trim() == wanted && !setup::needs_build(data_dir, &guest) {
            println!("progress 1 {}", i18n::t(language, "already_built"));
            return Ok(());
        }
    } else if !build.join("src/lib.rs").is_file() {
        // There is nothing to build again and no copy to build from.
        eprintln!("{}", i18n::t(language, "no_build"));
        std::process::exit(1);
    }

    // The build needs Rust. When the machine has none, the toolchain is
    // installed there, if the launcher was told to.
    let cargo = match toolchain::cargo() {
        Some(path) => path,
        None => {
            if !args.iter().any(|arg| arg == "--install-rust") {
                eprintln!("{}", i18n::t(language, "no_rust"));
                std::process::exit(1);
            }
            let mut say = |text: &str| println!("progress 0 {text}");
            match toolchain::install(&mut say) {
                Ok(path) => path,
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(1);
                }
            }
        }
    };

    // A build that was cut short must never look finished.
    let old_version = std::fs::read_to_string(&version_file).unwrap_or_default();
    let _ = std::fs::remove_file(&version_file);

    let mut progress = |step: setup::Step| match step {
        setup::Step::Phase(phase) => println!("progress 0 {}", phase.caption(language)),
        setup::Step::Line(line) => println!("{line}"),
    };
    let outcome = match &copy {
        Some(game) => setup::run(game, data_dir, max_functions, &cargo, &mut progress)?,
        None => setup::rebuild(data_dir, &cargo, &mut progress)?,
    };

    if !outcome.built {
        eprintln!("{}", i18n::t(language, "build_failed"));
        if let Some(error) = &outcome.build_error {
            eprintln!("{error}");
        }
        std::process::exit(1);
    }

    let stamp = match &copy {
        Some(game) => format!("{version} {}\n", game.sha256),
        None if !old_version.trim().is_empty() => old_version,
        None => format!("{version}\n"),
    };
    std::fs::write(&version_file, stamp)
        .map_err(|error| format!("cannot record the completed build: {error}"))?;
    println!("progress 1 {}", i18n::t(language, "prepared"));
    Ok(())
}

/// The language of the words of the launcher: "en" or "it".
///
/// A second word on the command line is the language only when it is
/// one of these: a path of the game that was not put in quotes has
/// spaces in it, and those spaces are not a language.
fn is_ui_language(arg: &str) -> bool {
    matches!(arg.trim().to_lowercase().as_str(), "en" | "it")
}

fn print_help() {
    println!(
        "s3-launcher [command] [game folder] [language]

Without a command the window of the launcher opens: there the player
chooses the folder of the game, checks the copy, translates it and plays.

commands:
  detect    show the copy of the game the launcher found
  prepare   translate the copy and build the translated game
  install   lay the game out of an installer of GOG
  run       start the translated guest directly
  play      open the translated game in its window
  bench     run the game headless with a script and write its summary
  home      write the home page and open it in the browser
  help      this text

The game folder is the folder GOG installed the game in. Without it the
launcher looks in the usual places. It may also be the installer of the
game: it is then laid out in the data folder of the launcher, and the
game is used from there. The language is en or it and applies to the
launcher's own words."
    );
}

fn describe(folder: Option<&Path>, settings: &config::Settings) -> Result<(), String> {
    let game = match copy::locate(folder) {
        Ok(game) => game,
        Err(_error) => {
            return Err(i18n::t(&settings.ui_language, "not_found").to_string());
        }
    };
    let language = &settings.ui_language;
    println!(
        "{}",
        i18n::t(language, "copy_at").replace("{}", &game.root.display().to_string())
    );
    println!(
        "{}",
        i18n::t(language, "sha").replace("{}", &game.sha256)
    );
    println!(
        "{}",
        i18n::t(language, "size").replace("{}", &format!("{} KiB", game.bytes / 1024))
    );
    match copy::KNOWN_BUILDS.iter().find(|(hash, _)| *hash == game.sha256) {
        Some(_) => println!("{}", i18n::t(language, "known_build")),
        None => println!("{}", i18n::t(language, "unknown_build")),
    }
    if game.languages.is_empty() {
        println!("{}", i18n::t(language, "languages").replace("{}", "unknown"));
    } else {
        println!(
            "{}",
            i18n::t(language, "languages").replace("{}", &game.languages.join(", "))
        );
    }
    println!(
        "{}",
        i18n::t(language, "data_dir").replace("{}", &config::data_dir().display().to_string())
    );
    println!(
        "{}",
        i18n::t(language, "ui_language").replace("{}", &settings.ui_language)
    );
    Ok(())
}

/// Writes the home page with the data of the copy and opens it.
fn show_home(
    folder: Option<&Path>,
    settings: &config::Settings,
    data_dir: &Path,
) -> Result<(), String> {
    let copy = copy::locate(folder).ok();
    let folder_text = folder
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "<game folder>".to_string());
    let commands = vec![
        format!("s3-launcher detect \"{folder_text}\""),
        format!("s3-launcher setup \"{folder_text}\""),
        format!("s3-launcher run \"{folder_text}\""),
    ];
    let path = home::write(copy.as_ref(), data_dir, &commands)?;
    println!("{}", i18n::t(&settings.ui_language, "home").replace("{}", &path.display().to_string()));
    match home::open(&path) {
        Ok(()) => Ok(()),
        Err(error) => {
            println!("{error}");
            Ok(())
        }
    }
}

fn start(
    folder: Option<&Path>,
    settings: &config::Settings,
    data_dir: &Path,
) -> Result<(), String> {
    let game = copy::locate(folder)?;
    let guest = setup::guest(data_dir);
    if !guest.is_file() {
        return Err(i18n::t(&settings.ui_language, "gui_need_build").to_string());
    }
    println!("{}", i18n::t(&settings.ui_language, "running"));
    let status = Command::new(&guest)
        .arg(&game.exe)
        .current_dir(&game.root)
        .env("RECOMP_DATA_DIR", data_dir)
        .env("TRIVARDA_GAME_LANGUAGE", settings.effective_game_language())
        .env("TRIVARDA_GAME_RESOLUTION", &settings.game_resolution)
        .env("TRIVARDA_GAME_SPEED", &settings.game_speed.to_string())
        .env("RECOMP_AUDIO_VOLUME", settings.effective_audio_volume().to_string())
        .status()
        .map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(format!("the translated game stopped with {status}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_language_is_taken_for_the_language() {
        // The launcher speaks English and Italian: nothing else is a
        // language of it.
        assert!(is_ui_language("en"));
        assert!(is_ui_language("it"));
        assert!(is_ui_language("IT"));
        // A path of the game that was not put in quotes has spaces in
        // it: those spaces are not a language, and the settings of the
        // player keep the language they had.
        assert!(!is_ui_language("Galaxy\\Games\\Settlers 3 Ultimate"));
        assert!(!is_ui_language(""));
    }
}
