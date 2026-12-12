# The Settlers 3 Recomp

**The Settlers 3 - Ultimate Collection** (the GOG release, patch 1.6) for
Windows and Linux, written in Rust. The game's own code is translated to
Rust on the player's machine and runs without Wine and without an emulator.

<p align="center">
<a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>
</p>

<p align="center">
<a href="https://github.com/pietrondo/the-settlers-3-recomp/releases/latest"></a>
<img alt="Platform: Windows 10 and 11" src="https://img.shields.io/badge/platform-Windows%2010%2F11-FBC433?labelColor=341804">
<img alt="Platform: Linux on x86-64" src="https://img.shields.io/badge/platform-Linux%20x86--64-FBC433?labelColor=341804&logo=linux&logoColor=white">
<img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-FBC433?labelColor=341804">
</p>


> [!IMPORTANT]
> **No game files are included.** You need your own copy of *The Settlers 3 -
> Ultimate Collection* from GOG. The packages hold the launcher and the
> recompiler; the launcher translates your copy on your machine.

## Status

This is the first milestone. The whole pipeline is in place and works:

- the window of the launcher finds the copy of the game, checks it,
  translates it, builds it and starts it,
- the recompiler reads the game, walks its code from the entry point and
  writes Rust,
- the runtime carries the guest state and the Win32 calls the game makes,
- the translated game is built on the player's machine and started.

**The game does not run yet.** Every instruction the translator walks
through is translated, and the runtime answers the calls of Windows one
after the other: the heap, the memory of the program, the locale, the
environment, the threads. The translated game starts the program of
Windows and goes on with the game itself.

What stops it now is a jump whose target is only known at run time, the
tables of the switch of the compiler:

```
unsupported instruction at 0x0061EF6A
```

With `RECOMP_TRACE=1` the guest says every call of the system it makes,
with its arguments, so the next one is easy to find.

That is the rule of the project: what is not known stops the game loudly
and says what it was. The [roadmap](docs/roadmap.md) says what is still
open, and the [translation report](docs/roadmap.md#how-far-the-translation-gets)
says how far the translation gets with the current build.

## Keeping this README current

Update this README in the same commit as each verified milestone or change
to installation, building, or running the game. Keep the tested revision,
known limitations, and the difference between launching and playing clear.
Do not publish local paths, private logs, or files from the original game.

## Languages

- The launcher's own words are in English and Italian. Choose the language
  in the settings, or with `s3-launcher detect <folder> it`.
- The game speaks the languages of your copy. GOG sells the English, the
  German and the Polish texts of *The Settlers 3 - Ultimate Collection*, so
  the game runs in the language your copy was installed with. The launcher
  reads that from the copy and writes it in its settings.

## Quick start

### RecompLauncher

In RecompLauncher's **Easy Setup**, choose the folder GOG installed the game
in. After the setup, press **Play**. See
[docs/recomplauncher.md](docs/recomplauncher.md) for the details.

### By hand

1. Build the launcher (see [Building](#building)).
2. Start it without arguments: the window opens. Choose the folder GOG
   installed the game in, press **Check the copy**, then **Translate and
   build**, then **Play**.
3. Or point it at the game from the command line:

   ```
   s3-launcher detect "C:\GOG Galaxy\Games\Settlers 3 Ultimate"
   s3-launcher setup  "C:\GOG Galaxy\Games\Settlers 3 Ultimate"
   s3-launcher run   "C:\GOG Galaxy\Games\Settlers 3 Ultimate"
   ```

The setup step translates your copy and builds it. The translated
game is Rust source, so it is compiled on your machine: it needs a Rust
toolchain (`cargo`). If the machine has none, the window offers to
install it, with rustup, from the official servers of the Rust project.
Rust is MIT or Apache-2.0, nothing is bundled with the launcher and no
right is asked. Nothing of the game leaves the machine.

## Where the launcher writes

| System | Data folder |
|---|---|
| Windows | `%APPDATA%\the-settlers-3-recomp` |
| Linux | `~/.local/share/the-settlers-3-recomp` |
| macOS | `~/Library/Application Support/the-settlers-3-recomp` |

Under RecompLauncher the data folder is the one it gives the game
(`RECOMPLAUNCHER_DATA`), so everything stays with the game.

| What | Where in it |
|---|---|
| The settings | `settings.toml` |
| The translated game | `build/` (the Rust source and the built program) |
| The translation report | `build/report.md` |

Your game folder is only read. The launcher never writes into it.

## Building

Rust 1.81 or later and a C compiler (Capstone is built from source):

```
cargo build --release
cargo test
```

The launcher is in `target/release/s3-launcher` (`s3-launcher.exe` on
Windows). See [docs/development.md](docs/development.md).

## Documentation

- [docs/README.md](docs/README.md): what the parts are
- [docs/architecture.md](docs/architecture.md): how the translation works
- [docs/gog.md](docs/gog.md): the GOG release, its files and its versions
- [docs/graphics.md](docs/graphics.md): the picture of the game, and what
  can be done with it
- [docs/improvements.md](docs/improvements.md): what a 2026 version can be,
  for the picture, the sound, the speed and the texts
- [docs/compatibility.md](docs/compatibility.md): the launcher ecosystems a
  recomp can plug into
- [docs/languages.md](docs/languages.md): the languages of the game
- [docs/recomplauncher.md](docs/recomplauncher.md): the launcher file
- [docs/roadmap.md](docs/roadmap.md): what is open
- [LEGAL.md](LEGAL.md): what must never be shared
- [CONTRIBUTING.md](CONTRIBUTING.md): how to help

## Legal

This project is not affiliated with or endorsed by Ubisoft, Blue Byte or
GOG. The game and its contents belong to their owners. See
[LEGAL.md](LEGAL.md) for what this project ships and what it does not.
