# Credits

The Settlers 3 Recomp is written by Pietro Capriata and by the people who
help in the issues and in the pull requests.

## The model

The method and the shape of the project follow
[ReSettlered IV](https://github.com/fthomys/ReSettlered4) and
[ReSettlered II](https://github.com/fthomys/ReSettlered2) by fthomys,
under GPL-3.0-or-later: recompilers that translate the code of the game
on the player's machine, with a runtime that answers the calls of the
platform. The code here is new.

## Third party code

| What | License | What it does |
|---|---|---|
| [Capstone](https://www.capstone-engine.org/) (through the `capstone` crate) | MIT | Reads the x86 code of the game |
| [sha2](https://github.com/RustCrypto/hashes) (through the `sha2` crate) | MIT OR Apache-2.0 | Checks the copy of the game |
| [eframe](https://github.com/emilk/egui) and [egui](https://github.com/emilk/egui) (through the `eframe` crate) | MIT OR Apache-2.0 | The window of the launcher |
| [glow](https://github.com/glow-rs/glow) and [winit](https://github.com/rust-windowing/winit) (through `eframe`) | MIT OR Apache-2.0 OR Zlib, Apache-2.0 | The drawing of the window |
| [lewton](https://github.com/catdad/lewton) (through the `lewton` crate) | MIT OR Apache-2.0 | Decodes the OGG tracks of the music of the copy |
| [toml_edit](https://github.com/toml-rs/toml) (through the `toml_edit` crate) | MIT OR Apache-2.0 | Reads and writes the settings of the launcher |
| [inno](https://github.com/kxxt/inno) (through the `inno` crate) | MIT OR Apache-2.0 | Reads the installer of the game |
| [flate2](https://github.com/rust-lang/flate2-rs) (through the `flate2` crate) | MIT OR Apache-2.0 | Unpacks the layers of the files of the installer |
| [lzma-rust2](https://github.com/AaronErhardt/lzma-rust) (through the `lzma-rust2` crate) | Apache-2.0 | Reads the header of the installer |
| [AMD FidelityFX Super Resolution 1](https://github.com/GPUOpen-Effects/FidelityFX-FSR) | MIT | The EASU upsampling and RCAS sharpening filters, ported to GLSL for the "Bigger pictures" option of the launcher (`crates/s3-launcher/src/gpu_upscale.rs`) |
| [Rust](https://www.rust-lang.org/) and its crates | MIT OR Apache-2.0 | The language the project is written in |

The licenses of the crates are in their own repositories and in the
`Cargo.lock` of this project. The crates of the translated game are
built on the machine of the player with no crate from crates.io at all:
the guest depends only on the runtime crate of this repository.

## The game

*The Settlers III* and *Quest of the Amazons* were made by Blue Byte, now
part of Ubisoft. The GOG release is sold by GOG.com. The game, its name,
its logo and its contents belong to their owners. Nothing of them is part
of this project.

The manual of the game, the pictures of the manual and the files of the
copy of the player stay on the machine of the player: the project ships
none of them.
