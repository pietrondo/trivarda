# Changelog

## 0.1.0, first milestone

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
