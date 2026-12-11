# Development

## Building

Rust 1.80 or later and a C compiler, because Capstone is built from
source:

```
cargo build --release
cargo test
```

The launcher is `target/release/s3-launcher` (`s3-launcher.exe` on
Windows).

## Working with a copy of the game

The launcher looks for the game in the usual places of GOG. The folder can
also be given:

```
s3-launcher detect "C:\\GOG Galaxy\\Games\\Settlers 3 Ultimate"
s3-launcher setup  "C:\\GOG Galaxy\\Games\\Settlers 3 Ultimate"
s3-launcher run   "C:\\GOG Galaxy\\Games\\Settlers 3 Ultimate"
```

The setup step writes the translated game and a report in the data folder.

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
| `crates/s3-launcher/src/setup.rs` | The setup step |
| `crates/s3-launcher/src/config.rs` | The settings |
| `crates/s3-launcher/src/i18n.rs` | The words of the launcher |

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

