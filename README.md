# Trivarda

<p align="center"><img src="https://raw.githubusercontent.com/pietrondo/trivarda/main/assets/branding/trivarda.png" width="280" alt="Trivarda: three gates around a hearth"></p>

An unofficial Rust recompilation project for the GOG edition of The Settlers III.

**The game is playable.** The menu of the game opens, the maps of the
copy load, the tutorial runs and the games save and reload. What is
still missing is listed below.

**The Settlers 3 - Ultimate Collection** (the GOG release, patch 1.6) for
Windows and Linux, written in Rust. The game's own code is translated to
Rust on the player's machine and runs without Wine and without an emulator.

<p align="center">
<a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>
</p>

<p align="center">Also listed on <a href="https://recomp.fyi/">recomp.fyi</a>.</p>

<p align="center">
<a href="https://github.com/pietrondo/trivarda/releases/latest"></a>
<img alt="Platform: Windows 10 and 11" src="https://img.shields.io/badge/platform-Windows%2010%2F11-FBC433?labelColor=341804">
<img alt="Platform: Linux on x86-64" src="https://img.shields.io/badge/platform-Linux%20x86--64-FBC433?labelColor=341804&logo=linux&logoColor=white">
<img alt="License: GPL-2.0-or-later" src="https://img.shields.io/badge/license-GPL--2.0--or--later-FBC433?labelColor=341804">
</p>

## Recompilation snapshot

![Trivarda: 29,838 candidate function starts, 160,763 discovered basic blocks, 0 untranslated entries, release 0.1.30](assets/progress.svg)

Local built translation report: **29,838 candidate function starts**, **160,763 discovered basic blocks**, **11,220,937 decoder visits**, and **0 untranslated report entries**. Decoder visits may include overlap. These are counts from this run, not unique recovered functions or a percentage of the original program. The native build reaches the original menu, lists the single-player scenarios, loads the tutorial map and runs the tutorial to message 57 (the battle instructions at the enemy Guard Tower), loads the Beginner scenario maps, and saves/reloads games in `{data}/saves`. The game is playable: the menu, the maps, the tutorial and the save games all work. The battle at the enemy Guard Tower is the last step of the tutorial that is not verified yet.

**What is still open**

1. Win the tutorial's battle at the enemy Guard Tower and verify its end sequence.
2. Complete a first objective in a single-player scenario and the campaigns, with saving, loading, controls and graphics against the original.
3. ~~Validate installation and launch from a clean setup on Windows and
   Linux~~ — **Done** (`docs/roadmap.md` entries 143 and 145): Windows
   clean setup + portable zip launch verified, and Linux clean setup +
   build + 800x600 first-frame launch verified on WSL Ubuntu x86-64.
4. Write a true 16:9 mode of the game, with its own layout and the bigger
   pictures derived from the copy of the player: the launcher has the 16:9
   setting and now uses the widest mode (1024x768) while keeping the 4:3
   aspect ratio and filling the side bars with the frame edge colour, so
   there is no black band and no distorted UI. The launcher option "Bigger
   pictures" upscales and sharpens the frame on the graphics card with the
   AMD FidelityFX FSR 1 pipeline (EASU + RCAS).

The game is playable today; what is open is the last battle of the
tutorial, the campaigns from the beginning to the end, and the graphics
work.

> [!IMPORTANT]
> **No game files are included.** You need your own copy of *The Settlers 3 -
> Ultimate Collection* from GOG. The packages hold the launcher and the
> recompiler; the launcher translates your copy on your machine. If you
> have only the installer of GOG, the launcher can lay the game out from it
> without installing anything: give it the setup, the separate patch, or the
> folder that holds them.

## What is new in this release

The launcher says the same thing in the panel "What is new in this release".

- The launcher accepts a separate GOG patch with the setup, or the folder
  holding both, and writes its v3 metadata over the copy it laid out from
  the setup.
- A new Guide (`F12`, or the Guide button of the toolbar and of the corner
  tab) shows the keys, the zoom, the current bindings, the options, the
  save, backup, log and settings paths, the LAN steps and troubleshooting
  while playing.
- "Bigger pictures" runs the whole AMD FidelityFX FSR 1 pipeline on the
  graphics card: EASU upscales the frame into an offscreen texture of the
  viewport and RCAS sharpens it onto the screen, so straight edges stay
  sharp and diagonals stay smooth at any window size and with the camera
  zoom (on the game menu the FSR frame has 1.33x the edge energy of the
  plain linear stretch).
- LAN sessions support the password of `DPSESSIONDESC2`: joining with the
  wrong password returns `DPERR_INVALIDPASSWORD` and sessions without a
  password keep the old flow.
- Still open: Internet multiplayer and `S3_multi.EXE`, the native 16:9
  layout, the battle at the enemy Guard Tower and the first objective of
  the scenarios.

## Status

The current release is 0.1.30; see [CHANGELOG.md](CHANGELOG.md).

The whole game is translated: 29838 functions, 160763 basic blocks and
11220937 instructions, in the build measured on 1 January 2027. The
numbers change with every change of the translator; the report of the
last run is in `build/report.md`. 0 instructions are untranslated; the
generated code has all 160763 blocks and none calls `unsupported`, and all
219 imports of `S3.EXE` have an entry in the runtime tables. The
workspace has 309 tests: 56 of the launcher, 29 of the recompiler, 223
runtime unit tests and one integration test.

**Where the game stands**, in the order the bench verified it:

- the menu of the game opens, and a click on it no longer stops the
  runtime,
- the Game Setup dialog opens and the single-player list shows the
  maps of the copy, with Beginner I, II and III at the top,
- the tutorial map loads and the scripted tutorial reaches message 57
  ("Are you in enemy territory yet? Then get ready for battle! Make sure
  your entire army has arrived (archers move slower) and all soldiers are
  selected. Click the RMB on the enemy guard tower and enjoy the battle.").
  Message 48 places a Small Residence on a green dot of the east view, and
  messages 55 and 56 reach score 172 with three Guard Towers placed on the
  green dots of the real tutorial state; the battle at the enemy Guard
  Tower is the next step,
- the markers of the building places are white, as in the original: the green
  sprite of the art of the game is shown in white by the runtime,
- the single-player scenario starts: the briefing of Beginner I is drawn
  with the preview of the island, and its OK button at (731,564) loads
  the map of Beginner I (the Cancel button at (610,565) returns to the
  main menu),
- saving and loading work in the launcher data directory (`{data}/saves`),
  leaving the GOG `Save` folder untouched: `tools/bench/save-game.txt`
  writes a checksummed `slot 1.sav` and `tools/bench/load-game.txt`
  reloads it to the same map (the Load Game clock text still has minor
  formatting glitches),
- the game is playable: the menu, the scenarios and the tutorial run, and
  the games save and reload. The battle at the enemy Guard Tower, the
  last step of the tutorial, is not verified yet.

The runtime answers the calls of Windows as Windows does:

- the heap, the memory of the program, the environment and the threads,
- the locale of Windows, all of it, with the values of en-US,
- the registry of the game: the key of Blue Byte, with the settings the
  game reads and the ones it writes,
- the files of the game: the folder of the game for the reads, the data
  folder of the launcher for the writes,
- the exceptions of C++: the chain of the handlers of the thread, the
  record of the exception and the context of the thread.

The translator finds the handlers of the exceptions, and the functions
that set the chain, by their shape: the game reaches them only by
throwing.

DirectDraw is in the runtime too: the tables of the methods of the
version 1.0, the surfaces, the blit and the flip. Under the launcher,
live frames travel over zero-copy shared memory directly into a
persistent GPU texture (`frame.raw` remains a standalone fallback); the
mouse and the keys of the player go to the game. The translated game is
compiled with optimized blocks (`opt-level = 3`) and an optimized
runtime crate; on the test machine the active tutorial probe rose from
about 12 to 40 fps and then to about 67 fps after presentation and blit
optimizations (`docs/roadmap.md` entries 86 and 93). The size of the binary
of the guest is of no use to the player: the bench says 41 frames a second
at 1024x768 and 84 at 640x480.

DirectSound is in the runtime as well: a zero-dependency software PCM
mixer (8/16-bit, mono/stereo, resampling to 44.1 kHz stereo, volume and
pan, independent duplicate voices, circular `Lock`/`Unlock`) with
Windows `winmm` `waveOut` output (`docs/roadmap.md` entry 94). The GOG
release has no `mss32.dll`; sound effects use DirectSound and CD music
uses `_inmm.dll` with OGG tracks in `MUSIC/`. The CD audio of MCI is in
the runtime too (`docs/roadmap.md` entry 115): the device plays the
tracks of `MUSIC/`, which the launcher decodes from the copy of the
player when it prepares the game, and on Linux the samples go to the sound
server through `paplay` or `aplay`.

The launcher finds the copy of the game, checks it, translates it, builds
it and starts it. It speaks English and Italian, persists window mode
(fullscreen or windowed), scaling (original, fit or stretched fill),
filter (sharp/smooth) and GPU upscaling and sharpening with FSR 1 (EASU + RCAS, "Bigger pictures"), the
language of the game (English, German, French, Italian, Spanish, Polish)
and the resolution of the game (640x480, 800x600, 1024x768 and 16:9 as the
widest mode stretched to fill the screen), live
sound volume/mute (`RECOMP_AUDIO_VOLUME` +
live `input.txt` updates), remappable key bindings (with a WASD camera
preset), and optional zero-dependency Windows XInput gamepad support in
`settings.toml`. The folder of the copy that the player types is kept for
the next time the launcher opens, and the browser of the folders closes
with the escape key. The words of the game are painted by the launcher,
with its own font, at the size of the window: the guest writes them down
instead of drawing them in the picture, so the text of the menu is sharp
and not a block of pixels. It also prints where the translated program is
built so it can be started by hand too.

**The game is playable.** The translated game displays its own 800×600
menu, the list of the single-player maps opens, the Beginner maps load,
the scripted tutorial runs to message 57, the battle instructions at the
enemy Guard Tower, and games save and reload in `{data}/saves`: the
player can start the game, pick a map, play and save. What is still
unfinished is listed below. See the
[menu test](docs/bench.md#menu-click), the
[scenario test](docs/bench.md#standalone-scenario-smoke-test) and the
[tutorial script](docs/bench.md#scripts-in-the-repository).

What is still missing:

- the music is in the runtime (the CD audio of MCI plays the tracks of
  `MUSIC/` that the launcher decodes into 301 MB of samples in the data
  folder, and on Linux the samples go to `paplay` or `aplay`), but the
  game has not been heard playing the tracks yet,
- Internet multiplayer and the `S3_multi.EXE` serial shortcut (LAN play
  between Trivarda instances works through the TCP/IP DirectPlay provider),
- DirectInput: the devices are built in the memory of the guest, but
  nothing is ever pressed by them yet,
- the formats of the files of the game are written down and checked
  (`docs/formats.md`, `tools/check-formats.py`), but the pictures of
  `GFX` and the bodies of the maps are not decoded yet,
- the campaigns of *The Settlers III* and of *Quest of the Amazons* from
  the beginning to the end,
- the map editor,
- Internet multiplayer and a lobby outside the LAN,
- the widescreen: the three modes of the game (640x480, 800x600,
  1024x768) and the table of their layout are read and written down
  (`docs/graphics.md`), and the launcher sets the resolution of the game
  with the pictures of the copy; the launcher fills the screen, stretched,
  but a true 16:9, with pictures of its own, is not written yet.

The stack of the guest is watched: when it leaves the place where it
belongs, the game stops there and says how it got there.

That is the rule of the project: what is not known stops the game loudly
and says what it was. With `RECOMP_TRACE=1` the guest says every call
of the system it makes, with its arguments, so the next one is easy to
find. The [roadmap](docs/roadmap.md) says what is still open, and the
[translation report](docs/roadmap.md#how-far-the-translation-gets) says
how far the translation gets with the current build.

## If your antivirus warns

Some antivirus programs mark the Linux AppImage of a release with the
machine learning of Microsoft Defender (Trojan:Script/Wacatac.C!ml). It
is a false positive: the AppImage is the self-extracting folder of the
launcher, built by the workflow of the release, and it holds no file of
the game. The tarball of the same release has the same launcher without
the self-extracting part and is not marked. Check the digest of the file
against the checksums of the release before you run it, and
[docs/antivirus.md](docs/antivirus.md) says how to report the false
positive.

## The test bench

The translated game also runs headless from a script of input, without
opening a window: the bench moves the mouse, clicks, drags, turns the
wheel and presses keys, waits in seconds or in frames, takes screenshots
as PNG and stops after the script or a timeout. It writes a short summary
of the run in place of the whole trace.

```
powershell -ExecutionPolicy Bypass -File tools/bench.ps1 boot
```

The summary and the screenshots are in `target/bench/out/<script>/`. See
[docs/bench.md](docs/bench.md) for the script commands, the result files
and the exit codes: `0` is a run that ended as planned, `2` a game the
runtime stopped.

## Keeping this README current

Update this README in the same commit as each verified milestone or change
to installation, building, or running the game. Keep the tested revision,
known limitations, and the difference between launching and playing clear.
Do not publish local paths, private logs, or files from the original game.

## Languages

- The launcher's own words are in English and Italian. Choose the language
  in the settings, or with `s3-launcher detect <folder> it`.
- GOG sells the English, the German and the Polish texts of *The Settlers 3 -
  Ultimate Collection*, and the launcher reads the language of your copy to
  write it in its settings.
- The game speaks the language you choose in the settings
  (`game_language`: English, German, French, Italian, Spanish or Polish):
  the menu, the briefings of the missions and the texts of the tutorial.
  The game follows the language of the launcher by default
  (`game_language_follows`), and the options can give the game another one.
  `docs/languages.md` says the scope.

## Quick start

### RecompLauncher

In RecompLauncher's **Easy Setup**, choose your installed GOG folder (the
one with `S3.EXE` and `GFX`). Setup verifies the folder and compiles the
game locally. If Rust is not installed, enable **Install the Rust toolchain**
when prompted. Keep the GOG folder: the game reads assets from it. After
setup, press **Play** to open the game window. See
[docs/recomplauncher.md](docs/recomplauncher.md) for the details.

### By hand

1. Unzip the portable release for Windows, or unpack the Linux tarball
   or AppImage, when available; or build the launcher
   (see [Building](#building)). No separate installer or administrator
   access is needed.
2. Start it without arguments: the window opens. Choose the folder GOG
   installed the game in, press **Check the copy**, then **Translate and
   build**, then **Play**.
3. Or point it at the game from the command line. On Windows:

   ```
   s3-launcher detect "C:\GOG Galaxy\Games\Settlers 3 Ultimate"
   s3-launcher setup  "C:\GOG Galaxy\Games\Settlers 3 Ultimate"
   s3-launcher play  "C:\GOG Galaxy\Games\Settlers 3 Ultimate"
   ```

   On Linux (`s3-launcher` in the tarball or `./the-settlers-3-recomp-*.AppImage`):

   ```
   ./s3-launcher detect "$HOME/GOG Games/Settlers 3 Ultimate"
   ./s3-launcher setup  "$HOME/GOG Games/Settlers 3 Ultimate"
   ./s3-launcher play   "$HOME/GOG Games/Settlers 3 Ultimate"
   ```

The launcher compiles the translated game itself, so the first build
can take several minutes; the launcher shows the time and a note while it
works. The translated game is Rust source, so it is compiled on your
machine: it needs a Rust toolchain (`cargo`). If the machine has none, the
window offers to install a portable toolchain inside the launcher's data
folder, using the official rustup installer from the official servers of
the Rust project. Nothing is written to your user profile or system.
Rust is MIT or Apache-2.0, nothing is bundled with the launcher and no
right is asked. Nothing of the game leaves the machine.

The launcher shows the original Trivarda artwork at startup and without
modifying the guest frame. Use **Play** to open your prepared build: the
window switches to borderless fullscreen and scales the picture to fill the
screen while keeping its aspect ratio. **F11** toggles fullscreen and
windowed mode; **Stop the game**, **Back to the launcher** and **Options**
stay reachable from the floating controls in fullscreen, and the menu of
the game has its own button of the options, in the column of the buttons of
the game. `screen_scale`
defaults to `fit`, and fullscreen always fits the picture even when the
windowed setting is `original`. Logs and local paths are under **Details**.

On Windows the game's text is rendered with the system GDI fonts the game
asks for (height, weight, italic, character set and face), so menus,
labels and mission text are legible at their requested sizes. `DrawTextA`
wraps words, aligns and clips text to its rectangle, including the
tutorial's monochrome mask. No font file from the game is used; other
builds fall back to the built-in bitmap face.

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
| The picture of the game | shared memory (`frame.raw` standalone fallback) |
| What the player does | `input.txt` |
| The log of the launcher | `logs/trivarda.log` |

Your game folder is only read. The launcher never writes into it.

## Building

Rust 1.93 or later and a C compiler (Capstone is built from source):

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
- [docs/formats.md](docs/formats.md): the files of the game: the pictures, the maps, the voices
- [docs/graphics.md](docs/graphics.md): the picture of the game, and what
  can be done with it
- [docs/antivirus.md](docs/antivirus.md): when the antivirus marks the release, and
  what to do about it
- [docs/improvements.md](docs/improvements.md): what a 2026 version can be,
  for the picture, the sound, the speed and the texts
- [docs/compatibility.md](docs/compatibility.md): the launcher ecosystems a
  recomp can plug into
- [docs/languages.md](docs/languages.md): the languages of the game
- [docs/recomplauncher.md](docs/recomplauncher.md): the launcher file
- [docs/roadmap.md](docs/roadmap.md): what is open
- [docs/bench.md](docs/bench.md): the headless test bench, its scripts and its summary
- [LEGAL.md](LEGAL.md): what must never be shared
- [CONTRIBUTING.md](CONTRIBUTING.md): how to help

## Credits

The method and the shape of this project follow
[ReSettlered IV](https://github.com/fthomys/ReSettlered4) and
[ReSettlered II](https://github.com/fthomys/ReSettlered2) by fthomys:
recompilers that translate the code of the game on the player's machine.
The code of this project is new. See [CREDITS.md](CREDITS.md).

## Legal

This project is not affiliated with or endorsed by Ubisoft, Blue Byte or
GOG. The game and its contents belong to their owners. See
[LEGAL.md](LEGAL.md) for what this project ships and what it does not.

