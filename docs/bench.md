# The test bench

The bench runs the translated game from the command line, headless, with a
script of input. It exists to check a fix in minutes instead of comparing
traces of 3 or 4 MB by hand.

The game of 1998 draws on a surface of DirectDraw. The runtime keeps that
surface in the memory of the guest: the game never opens a window and its
input comes from the runtime. The bench starts the guest process with no
console window, feeds it the script and writes the results to files.

## One command

From the root of the repository:

```
powershell -ExecutionPolicy Bypass -File tools/bench.ps1 boot
```

The script `tools/bench/boot.txt` is run. The command builds the
launcher, lets the bench translate and build the game when it is missing
(pass `-Rebuild` to force it after a change of the translator) and prints
the summary. The launcher carries the runtime inside it, so it is built
every time: a change of the runtime that is not built into it would be
measured with the runtime of before. The files are in `target/bench/out/<script>/`:

| File | What it is |
|---|---|
| `summary.txt` | the compact summary of the run |
| `stop.png` | the screen at the point where the bench stopped |
| other `*.png` | the screenshots the script asked for |

Options of `tools/bench.ps1`: `-Game <folder>` (the copy of the game;
without it the launcher looks in the usual places), `-Out <dir>`,
`-Data <dir>` (the data folder with the build, by default
`target/bench/data`), `-Rebuild`, `-SkipBuild`.

Under the hood the launcher has the command:

```
s3-launcher bench <script> [game folder] [--game=<folder>] [--out=<dir>] [--rebuild]
```

## Standalone scenario smoke test

Run `tools/bench.ps1 scenario-menu` to select **Single Player: Scenario**
instead of Tutorial. Inspect `scenario-menu.png` for the **Single Player Map**
list of the Game Setup dialog; exit 0 only says the bench stopped cleanly.
Starting a map and saving/reloading it require separate checks.
On the GOG English 1.6 test copy the fixed runtime reached the original
Game Setup screen and opened its map settings dialog. The run presented
five frames in 11.40 seconds and ended at `0x004631C9` without a runtime
stop. The previous run stopped at `0x00419876` on an invalid guest read
at `0x00010001`. This verifies the setup screen, not a loaded map.

## The trace of the guest

The bench removes `RECOMP_TRACE` from the guest to keep its output small.
With `RECOMP_BENCH_TRACE=1` the trace is kept and goes to `trace.log` in
the folder of the run:

```
$env:RECOMP_BENCH_TRACE = '1'
powershell -ExecutionPolicy Bypass -File tools/bench.ps1 scenario-map
```

The trace says every call of the system the guest makes, with its
arguments. `RECOMP_TRACE_ONLY` narrows it to the calls whose name holds
one of its words, separated by commas (`file`, `registry`, `surface`).
The trace of a run of the scenario is about 4 MB.

`RECOMP_HISTORY` makes the history of the blocks of the guest longer
than the last 32: `RECOMP_HISTORY=65536` keeps enough blocks to see what
the game did just before it stopped.

## The summary

The summary takes the place of the whole trace:

```
s3 bench summary
status: stopped-by-runtime
reason: unsupported instruction at 0x00623DEE
last_address: 0x00623DEE
frames: 0
elapsed: 0.31s
syscalls: 52061 total
  14320 KERNEL32.dll!GetLastError
  ...
screenshots:
  stop.png: 640x480 (blank, no frame presented yet)
log: unsupported instruction at 0x00623DEE, stack: ... (at runtime\src\lib.rs:1339)
```

- **last_address**: the last address of the game the dispatcher entered,
  which is where the runtime stopped.
- **reason**: why the run ended. A stop of the runtime gives the first
  part of the panic; an expected end says `script complete`,
  `timeout after Ns` or `timeout after N frames`.
- **frames**: how many frames the game presented (flip or blit onto the
  primary surface).
- **syscalls**: how many calls of the system the game made, and the most
  frequent ones.
- **log**: the significant line of the run: the panic message and its
  place when the runtime stops the game.
- **screenshots**: every picture written, with its size and where it came
  from: `primary surface`, `last presented frame`, or `blank, no frame
  presented yet` when the game has not drawn anything.

When the game stops before presenting a frame, `stop.png` is a valid
640x480 PNG of the empty screen and the summary says so: the bench does
not invent pixels the game did not draw. Once the game draws, the same
script captures the real picture.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | the bench left as planned: the script ended, its timeout passed, or the game returned from its entry |
| `1` | the bench could not run: bad arguments, unreadable script, bad line in the script |
| `2` | the runtime stopped the game: an unsupported instruction, a missing import, a fault |

## The script

One command for line, `#` starts a comment. Coordinates are pixels of the
game screen (640x480 at the start). Every command takes the wait written
before it.

| Command | What it does |
|---|---|
| `wait 500ms`, `wait 2s`, `wait 10f` | waits for the next command: seconds, milliseconds or presented frames |
| `timeout 20s`, `timeout 300f` | the hard limit of the whole run; when it passes the bench leaves with code 0 and says why |
| `move x y` | moves the mouse |
| `mouse_down x y`, `mouse_up x y` | presses or releases the left button, moving first; the coordinates can be omitted to stay where the mouse is |
| `click x y [left\|right\|middle]` | moves the mouse, presses the button 50 ms later and releases it 50 ms later (left by default); the press and the release wait for a moment and not for a frame, because the game can stop drawing while the button is down and a frame that never comes would leave the button pressed |
| `dot x0 y0 x1 y1 r g b [tolerance]` | clicks the leftmost small group of pixels of that colour inside the rectangle (the placement dots of a building mode); nothing when none is there or in a blank frame |
| `drag x1 y1 x2 y2 [left\|right\|middle] [steps]` | moves to the first point on one frame, presses on the next frame, moves in `steps` steps one frame apart (8 by default), and releases on the frame after the final move |
| `wheel delta` | turns the wheel: one notch is 120, positive away from the player, negative towards them |
| `key NAME`, `key_down NAME`, `key_up NAME` | presses a key, or only its down or up event |
| `screenshot name` | writes `name.png` in the output folder at that point of the script |
| `quit` | sends the close message to the windows of the game |

A key is a number (`13`, `0x0D`), a single letter or digit (`A`), or one
of `ENTER`, `ESC`, `SPACE`, `TAB`, `BACKSPACE`, `DELETE`, `HOME`,
`END`, `PAGEUP`, `PAGEDOWN`, `LEFT`, `UP`, `RIGHT`, `DOWN`, `SHIFT`,
`CTRL`, `ALT` and `F1` to `F12`.

A screenshot name takes only letters, digits, `-` and `_`; the bench
adds `.png`. The folder of the run is emptied of its old `*.png` and
`summary.txt` before every run.

Example:

```
timeout 30s
wait 1s
move 320 240
click 320 240
wait 10f
drag 100 100 400 300 left 12
wheel -120
key ENTER
screenshot after-menu
quit
```

Mouse messages use [Win32 button and modifier flags](https://learn.microsoft.com/en-us/windows/win32/learnwin32/mouse-clicks).
For example, an unmodified left click queues `WM_LBUTTONDOWN` with
`wParam=1` and `WM_LBUTTONUP` with `wParam=0`. These messages verify input
delivery, not that the menu changed. For the latter, compare the pictures
captured before and after the click.

On the GOG Ultimate Collection build, the Credits smoke test at
`(160, 496)` reached the button rectangle and delivered the corrected
release flag. It completed at `0x004631C9` with three presented frames.
The before/after images were identical to the baseline: Credits did not
open in this test. The mouse-state fix does not resolve that menu issue.

## Scripts in the repository

| Script | What it does |
|---|---|
| `tools/bench/boot.txt` | boots the game, lets it run for a second, captures the screen and leaves |
| `tools/bench/first-frame.txt` | waits for the first presented frame, captures it and leaves |
| `tools/bench/save-game.txt` | starts a single-player Beginner map, opens the in-game Save/Quit panel, saves to Slot 1 (`{data}/saves/slot 1.sav`), and captures `saved.png` |
| `tools/bench/load-game.txt` | opens Load Game from the 800x600 menu, lists saves from `{data}/saves/`, clicks Slot 1, waits for the map load, and captures `reloaded.png` |
| `tools/bench/tutorial-sem1.txt` | walks the whole tutorial of the game, from the menu to the battle at the enemy Guard Tower, and saves the game there |
| `tools/bench/battle-attack.txt` | loads the game saved at the battle and repeats the orders of the attack, so the orders can be tried in minutes instead of the hours of the whole tutorial |
| `tools/bench/bench-click.txt` | presses the button of the main menu with a `click` and captures the screen: the check that the click of a script does not wait for a frame |
| `tools/bench/diag-audio.txt` | opens the menu of the game and leaves it there, with the trace of the calls of DirectSound |
| `tools/bench/diag-music-mci.txt` | opens the menu of the game and lets it play, with the trace of the commands of MCI |

The tool `tools/bench/pixels.py` reads a capture of the bench and says
where a colour is, so a click is placed on the real thing and not on a
number of an old run:

```
python tools/bench/pixels.py target/bench/out/<script>/<capture>.png --rgb 56,252,136 --tolerance 14
```

Today the game opens its two windows, starts its two threads and runs
its message loop: the `boot` script ends with `completed`, `frames: 1`,
24404 calls of the system in 1.03s and the picture of the 800x600
primary surface at `last_address: 0x004631C9`. The picture is black:
it is the colour the game fills the screen with. The `first-frame`
script waits for a presented frame and ends with `completed`,
`frames: 1` and the same black picture. The bench writes the summary
and the picture at the point of the stop. The scripts that walk the
menu and a game come after that.

## Tests

`cargo test` runs the tests of the script parser, of the keys and of the
PNG writer (header, CRC and the checksum of zlib) with the rest of the
runtime.

## Menu click

Use the GOG Ultimate Collection revision listed in [gog.md](gog.md).
Wait for the menu, capture a baseline, click Credits, then capture again.
For the observed 800×600 menu the script is:

```
timeout 18s
wait 9s
screenshot before
click 160 496
wait 3s
screenshot after
```

Use the coordinates of the visible menu if the resolution changes. A
completed run with more frames is not proof of a screen change. The
baseline completes at `0x004631C9`; the captures before and after the
click are identical. The trace shows pressure and release reaching
both the visible game window and the CDAUDIO window. The CDAUDIO
procedure forwards mouse pressure/release to the default window
procedure rather than handling the menu.

The same test directed to the visible window alone still ends at
`0x004631C9` with identical before/after screenshots. In both runs
`PtInRect` accepts `(160, 496)` for the control rectangle
`(80, 480)–(252, 512)`. Delivery to the audio window is not sufficient
to explain the unresponsive button. The release was deliberately kept
unchanged (`wParam = 1`) to isolate window routing.

Next compare `WM_LBUTTONUP` and its callback against the same GOG
executable. The menu dispatch calls virtual slot `+0x3C` at
`0x0045CBC2`; the hit test alone cannot prove that the action runs.
Keep game captures and raw traces locally.

### Reference method

[Red Alert 2 Recomp](https://github.com/sp00nznet/redalert2-recomp/blob/main/docs/testing.md)
compares scripted input against the shipping machine code. The
[pcrecomp replay protocol](https://github.com/sp00nznet/pcrecomp) keys
input to game progress rather than elapsed wall-clock time; the same
principle avoids clicking during startup when a diagnostic build runs
slowly. For Settlers III, find the actual menu in both runs first, then
compare the same button press, release and resulting screen. Keep the
Windows message trace separate from the game's internal callback trace.


## Tutorial start regression

From the repository root, run:

```powershell
powershell -ExecutionPolicy Bypass -File tools/bench.ps1 tutorial-start -Rebuild
```

This clicks Tutorial in the 800x600 GOG menu and captures the resulting
screen several times. On the baseline at `b9a2ae4`, the click opens and
reads `Map/Tutorial/t1.map` without the earlier seek-related crash. The
first capture shows the pressed control; the later captures match the
initial menu. The run completes at `0x004631C9` with four presented
frames. None shows the terrain.

A passing gameplay check must show the tutorial terrain and a visible
response to an in-game input. A zero exit code, an opened map, or a
different screenshot of the pressed menu button does not pass that check.
For the next diagnostic, trace the return from the map loader and the
internal menu event at guest call site `0x004755ED` before changing the
mouse or renderer again. Keep raw traces and screen captures local.

### Translation coverage at setup

The launcher and `prepare` use the same default limit of 40,000
functions. The older graphical setup capped the same GOG English copy
at 25,000 and omitted guest block `0x00401000`; it built an executable
that stopped before the menu. A successful Cargo build alone does not
prove that the translated game starts. Use a fresh data folder when
checking translation changes so an existing guest is not reused.
