# Changelog

## 0.1.0, first milestone

- The launcher has a window: the player chooses the folder of the game,
  checks the copy, translates it, builds it and starts it, without the
  command line. The window speaks English and Italian.
- The setup step runs with no window for RecompLauncher: it prints the
  lines of its progress, keeps what it built, and builds again without the
  copy of the player.
- Everything the launcher writes is in one folder, the one RecompLauncher
  gives the game.
- The window and the setup step install the Rust toolchain when the
  machine has none, with rustup. Nothing is bundled with the launcher and
  no right is asked: Rust is MIT or Apache-2.0.
- The repository is scanned with betterleaks and gitleaks, in the build
  and before every commit.

- The launcher finds the player's copy of *The Settlers 3 - Ultimate
  Collection*, checks it and reads the languages it carries.
- The recompiler reads the game's PE file, walks its code from the entry
  point and writes Rust: one function per basic block.
- The runtime carries the guest state and answers the Win32 calls the game
  makes.
- The setup step translates the copy, builds the result on the player's
  machine and writes a translation report.
- The launcher speaks English and Italian.
- The RecompLauncher file lets the launcher set up and start the game.
- The runtime answers 43 of the Win32 calls the game makes; the others stop
  the game with the name of the call that is missing.
- The repository is scanned with gitleaks, in the build and before every
  commit.
- The open work is tracked with beads, the export is in
  `.beads/issues.jsonl`.
