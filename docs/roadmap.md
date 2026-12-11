# Roadmap

The checklist of the project. `[x]` is done, `[ ]` is open. The section
that is being worked on comes first.

## The translation

- [x] Read the PE file of the game: headers, sections, imports.
- [x] Walk the code from the entry point and split it into basic blocks.
- [x] Write one Rust function per basic block.
- [x] The arithmetic of the processor on 8, 16 and 32 bits, with the flags.
- [x] The instructions with a memory target.
- [x] The string instructions, with and without `rep`.
- [x] The segments `fs` and `gs`.
- [ ] The remaining instructions. The list is in the translation report of
      the data folder; the biggest ones are the jumps and calls through a
      register and the instructions of the maths library of the compiler.
- [ ] The whole code of the game, not only what the entry point reaches.

## The game

- [ ] The window and the drawing. The game draws with DirectDraw, which
      has to be written again for the runtime.
- [ ] The sounds and the music.
- [ ] The files of the game: the pictures in `GFX`, the maps and the data
      in `S3` and `S3QOTA`.
- [ ] The campaigns of *The Settlers III* and of *Quest of the Amazons* from
      the beginning to the end.
- [ ] The map editor.
- [ ] The multiplayer.

## The launcher

- [x] Find the copy of the game and check it.
- [x] Read the languages of the copy.
- [x] Translate the copy and build it.
- [x] English and Italian for the launcher's own words.
- [x] The RecompLauncher file.
- [ ] A window for the launcher, so the player does not need the command
      line.
- [ ] The settings of the game in the launcher.

## The packages

- [ ] A package for Windows.
- [ ] A package for Linux.
- [ ] The release workflow that builds both.

## How far the translation gets

The numbers below are for the build the recompiler knows
(`S3.EXE`, sha256
`00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b`),
measured on 11 December 2026.

| What | How many |
|---|---|
| Functions found | 158 |
| Basic blocks | 1691 |
| Instructions | 11943 |
| Instructions not translated yet | 1121 |

The numbers change with every change of the translator. The report of the
last run is in `build/report.md` in the data folder of the player.
