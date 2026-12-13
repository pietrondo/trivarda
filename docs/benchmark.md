# Benchmark: how far this project is from ReSettlered IV and ReSettlered II

The two projects of fthomys are the measure of what a finished static
recompilation of a Blue Byte game looks like. This file says where we
are against them, module by module and feature by feature, and what is
missing.

The three projects are not the same game, so the comparison is about
shape, not about lines of code:

| | This project | ReSettlered IV | ReSettlered II |
|---|---|---|---|
| Game | The Settlers 3, Ultimate Collection (GOG 1207659185, v1.60) | The Settlers IV Gold (GOG, 2.50.1516) | Die Siedler II Gold (DOS, 1.51) |
| Guest | One PE, `S3.EXE`, Win95, 32 bit | 22 PE modules, Win95, 32 bit | One LE, `S2.EXE`, DOS/4GW |
| Output of the recompiler | Rust | C | C |
| Compiler on the player's machine | rustc, one crate | TinyCC, with gcc for the hot functions | TinyCC, with gcc for the hot functions |
| Runtime | Rust, answers Win32 | C, answers Win32, `runtime/win32/*.c` | C, answers DOS, DOS/4GW, BIOS |
| Graphics | DirectDraw on the CPU | DirectDraw 7, Direct3D 7 through SDL_GPU, plus the game's own software renderer | DOS, the game's own renderer |
| Sound | not there | Miles, DirectSound on SDL audio, Bink with sound | Miles, OPL, DOS sound |
| Exceptions | not there | SEH and C++ exceptions through the translated MSVCRT | not needed |
| Where the game stops | at the start-up, on the registry | in the main menu | in a game, with campaigns |
| Platforms | Windows, Linux | Windows, Linux, macOS | Windows, Linux, macOS, Android |

Sources for the two columns:
https://github.com/fthomys/ReSettlered4/ (README, `docs/coverage.md`,
`docs/roadmap.md`, `docs/architecture.md`, `runtime/win32/advapi32.c`,
`runtime/win32/seh.c`) and
https://github.com/fthomys/ReSettlered2/ (README, `docs/roadmap.md`,
`docs/architecture.md`, the tree of the repository).

## The measure of the two projects

ReSettlered IV translates 22 modules of the game, 28,898 functions,
1,049,257 instructions, with a coverage of 96.4% of the code bytes. The
games are in the main menu and are played, saved, loaded and finished.
ReSettlered II translates one DOS executable of 1994 and reaches the
campaigns, with the map editor, the patches page and the Android build.

Both are, in one line: **the game runs and is played**, and everything
around it that a player expects exists.

## Where we are

| What | State | Against the two |
|---|---|---|
| The translation of the guest code | done for `S3.EXE`: 29,040 functions, 103,136 blocks, 12,118,296 instructions, 350 not translated | Same idea as both. They cover 22 modules because their game has 22 modules; ours has one. |
| The runtime of Win32 | partial: files, memory, threads, locale, windows, DirectDraw, FPU, the registry | Theirs is the whole surface the guest touches: `kernel32.c`, `user32.c`, `gdi32.c`, `advapi32.c`, `com.c`, `d3d.c`, `ddraw.c`, `dsound.c`, `oleaut32.c`, `seh.c`, `shell32.c`, `winmm.c`. Ours answers what the game asked so far and stops loudly on the rest. |
| The exceptions of C++ | missing | **Biggest single gap.** `RaiseException` is a no-op, so any throw of the game ends the run. Both projects solve it: ReSettlered IV walks the `fs:[0]` chain and calls the handlers of the translated MSVCRT. |
| The registry | done now: the keys of the game in memory, with the values it reads and writes | ReSettlered IV has the same idea for its own key (`runtime/win32/advapi32.c`). |
| The window and the drawing | DirectDraw on the CPU, the picture in the window of the launcher | ReSettlered IV puts the game on the card with Direct3D 12, Vulkan or Metal, and offers every size of the monitor. |
| The sound and the music | missing | Both play the sound of the game. |
| The patches on the game code | missing | Both have a folder of patches on the game code (`patches/s2/*.c`, `patches/s4/*.c`) and a page for them in the launcher. |
| The launcher | a window in Rust, finds the copy, translates it, builds it, starts it | Both have a launcher of their own with a settings page, a patches page, Discord, an installer and the packages of every system. |
| The packages | the manifest for RecompLauncher, a Lutris entry, the release workflow | Both ship Windows, Linux and macOS packages, and ReSettlered II an Android build. |
| The tests of the game | 24 unit tests of the runtime | ReSettlered II has 15 scripts that drive the game headless (`tests/scripts/*.txt`). |
| The documents | architecture, roadmap, graphics, compatibility, improvements | Both have `docs/coverage.md` with the numbers of every module, `docs/game-notes.md`, `docs/development.md` and a performance report. |
| The games of other versions | one build only | ReSettlered IV and II carry a config per version and language (`config/*.json`), and the languages of the copy. |
| The map editor, the campaigns, the multiplayer | missing | ReSettlered II has the map editor and the campaigns; the multiplayer of Settlers 3 is aLobby, a separate project. |

## What is missing, in the order that gets the game played

1. **The exceptions of C++.** Without them the game dies at the first
   throw. ReSettlered IV solved this in `runtime/win32/seh.c`: the
   `RaiseException` builds the record of the exception, walks the chain
   of `fs:[0]` and calls the handler of the translated MSVCRT, which
   finds the `catch` of the game. This is the next piece of work.
2. **The sound.** The game asks for DirectSound and for Miles; the
   sound of the music and of the effects is a big part of the game.
3. **The formats of the files of the game.** The pictures in `GFX`, the
   maps and the data in `S3` and `S3QOTA`: the game reads them with
   its own code, so they come with the translation, but the editor of the
   maps needs the format understood from the outside.
4. **The patches on the game code**, which is what both projects use for
   the things the original does badly: the resolution, the mouse, the
   scrolling, the speed of the game.
5. **The hardware path of the drawing**, so the frame does not cost the
   processor.
6. **The campaigns of Settlers 3 and of Quest of the Amazons**, played
   from the beginning to the end.
7. **The map editor.**
8. **The multiplayer**, the aLobby.
9. **The Android build**, which ReSettlered II has and we do not.
10. **The tests that drive the game**, and the numbers of the coverage
    per module, which ReSettlered IV publishes.

## The honest answer

**A lot is missing.** The translation of the guest code is the part
that is nearly done: the whole of `S3.EXE` is translated, and the
runtime answers the calls of the system one after the other. What is
missing is the part around it, and it is the bigger half of the work:
the exceptions of C++, the sound, the patches on the game code, the
hardware path of the drawing, the campaigns, the editor, the
multiplayer, the packages for every system and the tests that drive
the game.

Against ReSettlered IV, which is the closest of the two (same maker,
same era of Windows, same way of doing it), the distance is roughly:
we have the recompiler and a part of the runtime; they have the
recompiler, the whole runtime, the patches, the launcher, the packages
and a game that is played.

Against ReSettlered II, which started from a DOS executable of 1994 and
reached the campaigns, the distance is the same in kind: the guest code
is not the hard part, the game around it is.
