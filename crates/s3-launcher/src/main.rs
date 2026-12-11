//! The launcher of The Settlers 3 recomp.
//!
//! It finds the copy of the game the player owns, checks it and builds the
//! translated game from it. Nothing of the game is shipped with it.

mod config;
mod copy;
mod home;
mod i18n;
mod setup;

use std::path::Path;
use std::process::Command;

/// How many functions the translation takes on. More takes longer.
const MAX_FUNCTIONS: usize = 2000;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("help");
    let folder = args.get(2).map(Path::new);
    let data_dir = config::data_dir();
    let mut settings = config::Settings::load(&data_dir.join("settings.toml"));
    if let Some(language) = args.get(3) {
        settings.ui_language = language.clone();
        if let Err(error) = settings.save(&data_dir.join("settings.toml")) {
            eprintln!("{error}");
        }
    }

    let result = match command {
        "detect" | "info" => describe(folder, &settings),
        "setup" => prepare(folder, &settings, &data_dir),
        "run" => start(folder, &settings, &data_dir),
        "home" => show_home(folder, &settings, &data_dir),
        _ => {
            print_help();
            print_home();
            Ok(())
        }
    };

    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

/// The home screen of the launcher.
fn print_home() {
    println!();
    println!("  ╔══════════════════════════════════════════════════════════════╗");
    println!("  ║  The Settlers III - Ultimate Collection                      ║");
    println!("  ║  the recomp, written in Rust                                 ║");
    println!("  ╚══════════════════════════════════════════════════════════════╝");
    println!();
    println!("  s3-launcher detect <game folder>   find the copy and check it");
    println!("  s3-launcher setup  <game folder>   translate it and build it");
    println!("  s3-launcher run    <game folder>   start the translated game");
    println!("  s3-launcher home   <game folder>   open the home page");
    println!();
}

fn print_help() {
    println!(
        "s3-launcher <command> [game folder] [language]

commands:
  detect    show the copy of the game the launcher found
  setup     translate the copy and build the translated game
  run       start the translated game
  help      this text

The game folder is the folder GOG installed the game in. Without it the
launcher looks in the usual places. The language is en or it and applies to
the launcher's own words."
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

fn prepare(
    folder: Option<&Path>,
    settings: &config::Settings,
    data_dir: &Path,
) -> Result<(), String> {
    let game = copy::locate(folder)?;
    let language = &settings.ui_language;
    let outcome = setup::run(&game, data_dir, MAX_FUNCTIONS)?;
    println!(
        "{}",
        i18n::t(language, "translated")
            .replacen("{}", &outcome.functions.to_string(), 1)
            .replacen("{}", &outcome.instructions.to_string(), 1)
            .replacen("{}", &outcome.unsupported.len().to_string(), 1)
    );
    println!(
        "{}",
        i18n::t(language, "blocks").replace("{}", &outcome.blocks.to_string())
    );
    if outcome.built {
        println!(
            "{}",
            i18n::t(language, "built").replace("{}", &outcome.guest.display().to_string())
        );
    } else {
        println!("{}", i18n::t(language, "build_failed"));
        if let Some(error) = &outcome.build_error {
            eprintln!("{error}");
        }
    }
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
    let guest = data_dir.join("build/target/release/s3-guest");
    if !guest.is_file() {
        return Err(i18n::t(&settings.ui_language, "build_failed").to_string());
    }
    println!("{}", i18n::t(&settings.ui_language, "running"));
    let status = Command::new(&guest)
        .arg(&game.exe)
        .current_dir(&game.root)
        .env("RECOMP_DATA_DIR", data_dir)
        .status()
        .map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(format!("the translated game stopped with {status}"));
    }
    Ok(())
}
