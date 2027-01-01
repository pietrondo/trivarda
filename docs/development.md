# Development

## Building

Rust 1.93 or later and a C compiler, because Capstone is built from
source:

```
cargo build --release
cargo test
```

The launcher is `target/release/s3-launcher` (`s3-launcher.exe` on
Windows).

The translated game is compiled by the setup step with `opt-level = 3`
for every crate. On the test machine the whole build of the translated
game takes 1m04s from an empty folder; the launcher shows a note that the
first build compiles the translated game and can take several minutes, and
the result is cached in the data folder. The build profile and the cold
error paths are described in [architecture.md](architecture.md).

## Working with a copy of the game

Started without arguments, the launcher opens its window: the player
chooses the folder of the game, checks the copy, translates it, builds it
and starts it. The folder is looked for in the usual places of GOG and on
every drive of the machine, and it can also be given:

```
s3-launcher detect "C:\\GOG Galaxy\\Games\\Settlers 3 Ultimate"
s3-launcher prepare "C:\\GOG Galaxy\\Games\\Settlers 3 Ultimate"
s3-launcher run    "C:\\GOG Galaxy\\Games\\Settlers 3 Ultimate"
```

The setup step writes the translated game and a report in the data folder.

## The Rust toolchain

The translated game is Rust source, so it is compiled on the machine of
the player. When that machine has no Rust, the launcher installs the
toolchain there, with rustup, from the official servers of the Rust
project:

- nothing is bundled with the launcher: the toolchain is never shipped;
- Rust is MIT or Apache-2.0 and rustup is MIT: no right is asked and no
  licence has to be accepted;
- rustup installs in the profile of the user, never with rights of the
  administrator;
- on Windows the GNU toolchain is taken, because it carries its own
  linker and needs no Visual Studio, whose licence is a EULA.

In the setup screen of RecompLauncher there is a tick for it, off until
the player turns it on. From the command line the flag is
`--install-rust`.

## The parts of the code

| Where | What is in it |
|---|---|
| `crates/s3-runtime/src/lib.rs` | The guest state, the flags and the arithmetic of the processor |
| `crates/s3-runtime/src/win32.rs` | The Win32 calls the game makes |
| `crates/s3-recomp/src/pe.rs` | The reader of the PE file. Standalone, so it can be copied |
| `crates/s3-recomp/src/decode.rs` | The reading of the x86 code, with Capstone |
| `crates/s3-recomp/src/analyze.rs` | The walk of the code and the basic blocks |
| `crates/s3-recomp/src/codegen.rs` | The writing of the Rust |
| `crates/s3-launcher/src/copy.rs` | The finding and the checking of the copy |
| `crates/s3-launcher/src/gui.rs` | The window of the launcher |
| `crates/s3-launcher/src/gui/guide.rs` | The guide opened in the game view (F12) |
| `crates/s3-launcher/src/gpu_upscale.rs` | The GPU upscaler of the frame (FSR 1 EASU) |
| `crates/s3-launcher/src/setup.rs` | The setup step |
| `crates/s3-launcher/src/toolchain.rs` | The Rust toolchain, when the machine has none |
| `crates/s3-launcher/src/config.rs` | The settings |
| `crates/s3-launcher/src/i18n.rs` | The words of the launcher |
| `crates/s3-launcher/src/home.rs` | The home page for the browser |

## The releases

The script `tools/package.ps1` makes the folder of a release: the
launcher, the file `recomplauncher.json`, the readme and the licences.
The folder is the same on every system, and the archive of the release
holds it as it is.

```
powershell -ExecutionPolicy Bypass -File tools/package.ps1
```

The workflow `.github/workflows/release.yml` builds the packages when a
tag `v*` is pushed: a zip for Windows, a tarball and an AppImage for
Linux. It calls the same script, so the folder of the release is the
same in the archive and on the machine.

## The tests

```
cargo test
```

The tests do not need the game. The ones of the runtime check the
arithmetic of the processor and the stack; the ones of the launcher check
the hash and the settings.

## The work is tracked with beads

The open work is in the issue tracker of the project:

```
bd list
bd create "What to do" -t task
bd close <id>
```

## The tracker of the project

The open work is tracked with beads, in the tracker of the owner:

```
bd list
bd create "What to do" -t task -p 2
bd close <id>
```

The issues of this project are in `.beads/issues.jsonl`, the copy that
travels with the repository. They live at the moment in the shared tracker
of the owner, with the `pietr-` prefix his other projects use; a clone of
this repository starts its own tracker with the `s3` prefix. The database itself stays on the machine of
the owner and is never committed.

## The secrets

The repository is scanned with
[betterleaks](https://github.com/betterleaks/betterleaks) and
[gitleaks](https://github.com/gitleaks/gitleaks) before every commit and
in every build:

```
powershell -ExecutionPolicy Bypass -File tools/scan-secrets.ps1
```

The rules are in `.gitleaks.toml`, which both scanners read. The build of
GitHub runs the same two scans.


## Reusing a local build

The launcher preserves the timestamps of generated files when their bytes
are unchanged. Keep using the same build directory so Cargo can reuse
those files. For measurements, run `cargo build --release --offline --timings`
from the generated build directory and compare the warm build with the
first build. This measures compilation, not a game script's run time.
