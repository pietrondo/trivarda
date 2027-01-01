# The picture of the game

How the game draws, what the community did to make it wider, what
[ReSettlered IV](https://github.com/fthomys/ReSettlered4) does for *The
Settlers IV*, and what a recomp of *The Settlers 3* can do about it.

## What the game uses

| Thing | What it is |
|---|---|
| Graphics | DirectDraw 6, with its own software renderer on the CPU |
| Textures | 16 bit colour, 64,000 colours |
| Screen modes | 640x480, 800x600 and 1024x768, changed in the game with F1, F2 and F3 |
| Sound | The Miles Sound System, played through `winmm` |
| Video | An Indeo codec, for the films of the intro |

The renderer is the important part: the game draws its landscape into a
surface on the CPU, pixel by pixel. Nothing of it needs a graphics card.
That is good news for a recomp: the picture is a rectangle of bytes we can
take and show in any window, at any size.

## Tutorial text and fonts

The tutorial draws its captions into a top-down monochrome DIB selected into
a compatible GDI device context. The game composites that mask onto the
map itself. The runtime keeps the DIB alive across `DeleteDC`, draws the
text into the selected bitmap, and returns the laid-out height from
`DrawTextA`. `GdiFlush` succeeds because drawing is synchronous.

The game creates its fonts with `CreateFontIndirectA` or `CreateFontA`.
On Windows the runtime keeps each LOGFONT (height, weight, italic,
underline, strike-out, character set, quality and face) and hands the
selected face to the host GDI (`crates/s3-runtime/src/font_gdi.rs`).
`GetTextMetricsA`, `GetTextExtentPoint32A` and `GetTextExtentExPointA`
measure that selected font, and `TextOutA` and `DrawTextA` draw its
antialiased glyphs. Text is decoded as Windows-1252 so accented letters
reach GDI as Unicode.

`DrawTextA` now honours the rectangle: `DT_WORDBREAK` wraps at words (and
breaks a word longer than the line), newlines break lines, `DT_SINGLELINE`,
`DT_CENTER`, `DT_RIGHT`, `DT_VCENTER`, `DT_BOTTOM`, `DT_CALCRECT`,
`DT_NOCLIP`, `DT_NOPREFIX` and rectangle clipping are applied, and the
laid-out height is returned. This works both on the DirectDraw surface and
on the one-bit DIB. On builds without Windows GDI the runtime keeps the
bitmap strike (`crates/s3-runtime/src/font_bitmap.rs`) as a fallback; no
font file from the game is used.

### The words of the game

The game draws its words in the surface of the screen, with the font of
the game: enlarged in the window of the launcher that font becomes a
block of pixels. The guest writes the words down instead (the place, the
height of the font, the colour of the ink) and the launcher paints them
with its own font, at the size of the window, where they are sharp.

The words live on the surface they are drawn on, and the game
does not draw them on the surface of the screen: it draws them in a
place of its own and copies that place on the screen. The words travel
with the copy, and the words that were on the pixels the game paints
again are gone with them: that is the sign of a new screen. The word
that the game moves under the mouse, by two pixels, takes the place of
the old one. The file of the words is written and then renamed, so the
launcher never reads half of it.

## Window, fullscreen and scaling

When launched from `s3-launcher`, live frames travel from the guest to the
launcher over a zero-dependency shared-memory mapping (`RECOMP_FRAME_SHM`,
`crates/s3-runtime/src/frame_shm.rs`): a single-writer, single-reader
seqlock backed by `CreateFileMappingW` on Windows and `mmap` on Unix, with
no per-frame disk I/O. The launcher decodes the mapped RGB565 (or RGB24)
pixels directly into one persistent GPU texture (`egui::TextureHandle::set`).
The `frame.raw` file remains only as a standalone fallback when no mapping
is supplied.

Pressing **Play** (or running `s3-launcher play`) enters borderless
fullscreen and scales the frame with the largest fit that preserves the
4:3 aspect ratio, centred in the screen. **F11** toggles fullscreen and
windowed mode. In fullscreen the Stop, Back and Options controls float over
the picture; options stay reachable in both modes. Windowed scaling
defaults to `fit`; `original` still limits a window to 1:1 without scaling
up, while fullscreen always fits. The frame is filtered sharp by default or
smooth when chosen in Options. The option "Fill the whole screen" scales
the picture to the whole area, stretched, so a 4:3 game fills a 16:9
monitor. The option "Bigger pictures" doubles the picture with an
edge-aware filter (Scale2x / EPX) before the last GPU scaling: straight
edges stay sharp and diagonals become smooth, and the change applies at
once. A click outside the options panel closes it and reaches the game,
so a click on Campaign opens the campaign without closing the panel
first. The wide world of the game, with its own pictures, is still
work to do.

### DirectDraw GPU surface evaluation

The game renders its world on the CPU using per-frame `Lock`/`Unlock`
direct writes into guest RAM surfaces and GDI text masks, while
`s3-runtime` builds offline with zero external crates. Moving DirectDraw
surfaces into GPU-only VRAM would require a GPU-to-CPU readback on every
`Lock` and a re-upload on every `Unlock`, hurting frame times without
reducing the game's software rasterization cost. Surfaces therefore stay
in guest RAM with contiguous slice blits and zero-allocation fills, while
scaling, filtering and presentation run on the GPU via the launcher's
persistent texture.

### DirectDraw API coverage

`crates/s3-runtime/src/ddraw.rs` handles `IDirectDraw` query/sync calls
(`GetGDISurface`, `GetMonitorFrequency`, `GetScanLine`,
`GetVerticalBlankStatus`, `WaitForVerticalBlank`, `GetAvailableVidMem`),
`IDirectDrawSurface` metadata and status calls (`GetBltStatus`,
`GetFlipStatus`, `GetCaps`, `GetPixelFormat`, `GetColorKey`,
`SetColorKey`, `IsLost`, `Restore`), sub-rectangle `Lock` (`lpDestRect`),
`Blt` (`DDBLT_COLORFILL`, `DDBLT_ROP` including `SRCCOPY`/`BLACKNESS`/
`WHITENESS`, `DDBLT_KEYSRC`, `DDBLT_KEYSRCOVERRIDE`, and nearest-neighbor
scaling when source/destination sizes differ), and `BltFast`
(`DDBLTFAST_SRCCOLORKEY`). Live traces of menu and tutorial paths are
recorded in `docs/roadmap.md` entry 95.

## What the game believes its resolution is

The game of 1998 has three resolutions and a table of numbers for each of
them. The table is in FUN_004c7490 (S3.EXE, read with rea and Ghidra
12.1.2): it takes the index of the chosen item and writes the globals of
the layout.

| Mode | Screen | World area | Side panel | Minimap |
|---|---|---|---|---|
| 1 | 640x480 | 504 | 136 | 128 |
| 2 | 800x600 | 624 | 176 | 160 |
| 3 | 1024x768 | 808 | 216 | 208 |

The game reads the mode it starts with from its own registry: the
value `Resolution` of the key of Blue Byte. Its numbers are not the
indexes of the table above: one gives 800x600, two gives 1024x768 and
three gives 640x480; zero leaves the choice to the game. The launcher
writes that value from the setting `game_resolution`, so the player picks
the mode of the screen of the game: the pictures of the copy are already
there (`GFX\Siedler3_XX.f8007e01f.dat` hold the ones of the widest mode)
and the game draws the world with the pictures of the mode it was given.

The width of the screen is DAT_00730f0c, the height is DAT_00730f10,
the width of the world area is DAT_00730f18, the side panel is
DAT_00730f24, the minimap is DAT_00730f28 and the right edge of the
world area is DAT_00730f20.

The complete set of layout globals written by `FUN_004c7490` (read
directly from the translated `bb_004C7490`):

| Address | Role | Mode 1 (640x480) | Mode 2 (800x600) | Mode 3 (1024x768) |
|---|---|---|---|---|
| `0x00730F08` | mode index | 1 | 2 | 3 |
| `0x00730F0C` | screen width | 640 | 800 | 1024 |
| `0x00730F10` | screen height | 480 | 600 | 768 |
| `0x00730F14` | bits per pixel | 16 | 16 | 16 |
| `0x00730F18` | world area width | 504 | 624 | 808 |
| `0x00730F1C` | world area height | 480 | 600 | 768 |
| `0x00730F20` | right edge / offset | 437 | 540 | 697 |
| `0x00730F24` | side panel width | 136 | 176 | 216 |
| `0x00730F28` | minimap width | 128 | 160 | 208 |
| `0x00730F2C` | layout parameter | 4 | 8 | 6 |
| `0x00730F30` | layout parameter | 10 | 5 | 8 |
| `0x00730F34` | layout parameter | 142 | 170 | 224 |
| `0x00730F38` | layout parameter | 3 | 4 | 5 |
| `0x00730F3C` | layout parameter | 8 | 8 | 8 |
| `0x00730F40` | layout parameter | 152 | 171 | 228 |

In the translated `S3.EXE` code, `0x00730F08` (the mode index) is
referenced **459 times**, and `0x00730F0C..0x00730F28` are referenced
**177 times**.

### Experimental native 1280x720 (`TRIVARDA_NATIVE_WIDE=1`)

The launcher does NOT enable this layout: the 16:9 setting uses the
widest mode stretched, because the tutorial arrow crashes in the wide
layout (measured below). The switch stays in the runtime as an
experimental env switch only.

`crates/s3-runtime/src/ddraw_surface.rs` includes an opt-in
`TRIVARDA_NATIVE_WIDE=1` switch for Mode 3 (`1024x768`). It leaves
`0x00730F08 = 3` untouched (so all 453 reads of the mode index remain
within valid Mode 3 tables) and updates only the five dimension globals
(`0x00730F0C = 1280`, `0x00730F10 = 720`, `0x00730F18 = 1064`,
`0x00730F1C = 720`, `0x00730F20 = 825`), keeping the 216 px side panel
intact.

Verified headless on the menu-to-game start (`tools/bench/tutorial-start.txt`) with
`TRIVARDA_GAME_RESOLUTION=1024x768` and `TRIVARDA_NATIVE_WIDE=1`:
`status: completed`, 47 frames, 10.24 s, screenshots `c.png`, `d.png`
and `last.png` are **1280x720**. The extra right-hand strip
(`x = 1024..1280`) is filled with live terrain pixels rather than a
black bar (95.5% non-black at `1024..1088`, 88.2% at `1088..1152`,
76.6% at `1152..1216`, 54.1% at `1216..1280`; mean RGB `(77.2, 89.8,
21.4)` matching the central world `(72.7, 95.3, 11.3)`). On the side
panel (`x = 0..216`), rows `y = 708..719` remain filled (80-99.5%
non-black) with the horizontal border line visible at `y = 713`.

Interactive review and the tutorial message (1 January 2027): advancing
the first tutorial message with the arrow button at 1280x720 crashes the
guest at `0x005C1FCF` (`guest access out of range at 0x00071F04`): a
smart-pointer field of the tutorial message object reads a pixel buffer
instead of a vtable. The crash depends on `DAT_00730F18` (world area
width): with `W=1280, H=720` it is clean while the world area width stays
at `1048` or below (1040, 1041, 1044, 1048 OK; 1052, 1056, 1060, 1063,
1064 crash), and with `W=1024, H=720` it is clean. At `WORLD_W=808` the
right 256 columns stay a blank band, so the wide world is not usable yet.
`DAT_00730F20` is the right edge of a centred UI box (`2*f20 - screen_w`
is 234, 280 and 370 in the three modes): the wide branch keeps the 370
pixel box centred (`f20=825` for 1280). The launcher no longer turns the
native wide layout on for the 16:9 choice (that would crash the tutorial);
`TRIVARDA_NATIVE_WIDE=1` remains an experimental env switch only.

The switch to the screen of the game is FUN_0042ce90: it reads the
current mode, writes `GFX: Old display mode: %ux%ux%u` and, when the
mode asked is not the current one, sends the message 0x804 to the window
of the game. The message carries the index of the mode and not its size:
2 for 1024, 1 for 800, 0 for 640.

The layout follows the globals: the world area starts at the side panel
and ends at DAT_00730f20, the minimap is centred with DAT_00730f28, and
the mouse is clamped to the width and the height of the screen. The
index of the mode (DAT_00730f08) is the index of the tables of the
animations of that mode.

### The 16:9

The game has three modes of its own and writes their layout in the
globals of the guest: the index of the mode (DAT_00730f08), the width,
the height, the panel, the minimap and the other numbers. The runtime
can change those numbers, and it did (it gave the game a surface of
1024x768 and the layout of the widest mode), but the game kept drawing
the pictures of the mode it had chosen for itself: the surface was
wider than the picture, the black bars of the sides appeared and the
mouse did not reach the buttons of the menu. The mode comes from the
game, not from the runtime.

A fourth mode needs a fourth branch of the table (the width 1280, the
height 720, the side panel, the minimap and the other numbers), a
fourth value of the message 0x804 and a way to reach it (the cycle with
F1 or the item of the menu). The game is translated to Rust, so the
branch is ours to write in the translated code: that is where the wide
world has to be written.

The runtime tried to give the game the screen of 16:9: the setting of
the launcher asked the game for its widest mode (1024x768) and the
runtime put a screen of 1280x720 in its place. The game kept drawing its
4:3 layout on the left of that surface, with a black bar on the right:
the attempt was removed in 0.1.17. The choice 16:9 now asks the game for
its widest mode (1024x768) and the launcher stretches the picture to fill
the screen, so no black band appears until the fourth branch of the
table of the layout is written.

### The resolution the player chooses

The bench says what every mode costs, with the same script in the tutorial
of the copy, on the same machine:

| Mode | Frames in 16 seconds |
|---|---|
| 640x480 | 1351 |
| 1024x768 | 658 |

The 1024x768 mode draws the world with the bigger pictures of the copy:
the sprites and the tiles are the ones of the double size and they are
sharp. The menu of the game stays at 800x600 in every mode. The launcher
also offers "Bigger pictures": when the window is larger than the game
picture the frame goes to the graphics card as a texture and runs the
FSR 1 pipeline in two GLSL passes (`crates/s3-launcher/src/gpu_upscale.rs`,
MIT, credited in `CREDITS.md`): EASU upscales into an offscreen texture of
the viewport, then RCAS sharpens it onto the screen with its adaptive
noise guard. Straight edges stay sharp and diagonals stay smooth at any
window size and with the camera zoom, without changing the files of the
copy. On the game menu the FSR frame measured 1.33x the edge energy
(Laplacian RMS) of the plain linear stretch. Drivers without the shader
interface show the ordinary filtered picture; the CPU Scale2x filter was
removed with the GPU path. The old experiment that rewrote only one of the GFX containers
was removed because it did not change the picture on the screen.

The three levels of picture quality stay inside the rights and the
machine of the player: (1) the bigger 2x pictures of the copy used by the
game itself at 1024x768; (2) the FSR 1 pipeline of the launcher on the
graphics card (both done); (3) per-image enlargement written to the
player's data folder, which the runtime already prefers as an overlay
(`{data}/GFX/...` in `win32_paths.rs`). Level 3 is still open: it needs a
complete reader and writer for the GFX containers, and the images it
produces stay on the player's machine, never in the repository or in a
release.

### The build of the game

The translated game is compiled with `opt-level = 3`. Its code draws the
world pixel by pixel, and the size-optimized build was four times slower:
8.5 frames per second against 41 at 1024x768, and 18 against 84 at
640x480, with the script of the bench above. The build of the player takes
a little longer and the program of the game is bigger, but the game runs
at the speed of the original.

## What the community did

Two projects patch the original program, and both show what is possible:

- **aLobby** (lobby.siedler3.net): its `s3ce.exe` replaces the original
  program and offers the widescreen modes, with 1360x768 and 1366x768
  instead of the 1024x768 of the game, and a zoom. The author says the
  1080p mode is on the way. The patch works by changing the numbers the
  program believes about the screen.
- **Settlers United** (settlers-united.com): an unofficial patch with
  high widescreen resolutions for *The Settlers 3* and *The Settlers IV*.

Both patch the executable of the game. A recomp does not run that
executable, so their patches cannot be used as they are. The idea behind
them can be: the resolution is a number in the code, and a recomp can
change that number while it translates.

## What ReSettlered IV does

*ReSettlered IV* is the model of this project, and its picture is the
model to follow:

- the game is drawn by the graphics card through SDL_GPU (Direct3D 12,
  Vulkan or Metal), and the game's own software renderer takes over when
  there is no usable card;
- the graphics panel of the game offers every size the monitor has, as
  fullscreen, as a borderless window or as a window, and the size can be
  changed while the game runs;
- above 1024 lines the small map of the side panel reaches down to the
  bottom of the screen, so the panel grows with the screen;
- there is a frame rate display and VSync.

## What the other recomp of The Settlers 3 does

[s4-native](https://github.com/rengare/s4-native) lifts *The Settlers IV*
**and** *The Settlers 3* to Rust, with the same idea as this project: the
program is translated, a host layer answers what Windows would answer
(Win32, DirectDraw, GDI, Winsock, Miles, Bink), and a small SDL3 front
end gives the window, the input and the sound.

Its own notes say where *The Settlers 3* stands: the screen modes are the
game's own (640x480, 800x600, 1024x768, with a `--resolution` option),
the game draws on the CPU, and the sizes beyond 1024x768 are not done.
So the honest answer is: *The Settlers 3* was never made wide, and nobody
has made it wide in a recomp yet.

The whole list of what a modern version can be, for the picture, the
sound, the speed and the texts, is in
[improvements.md](improvements.md).

## What we can do, and how much it costs

| Step | What it gives | Size |
|---|---|---|
| The window and the surface | the game draws into a DirectDraw surface; the runtime gives it one and shows it in a window | large |
| The modes of the game | 640x480, 800x600 and 1024x768, chosen by the player | small, once the surface exists |
| Any size of the monitor | the window is the size the player wants; the picture is scaled into it | medium |
| Widescreen | the resolution the game believes it has is changed while it is translated, as aLobby does | large |
| The panel and the map | the side panel and the small map grow with the screen | medium |
| The sound | the Miles sound system is translated too, as in s4-native | large |
| The films | the Indeo codec of the intro is translated | large |

The order that costs the least: the window first, with the game's own
640x480, then the sizes of the monitor, then the widescreen modes. Every
step is worth doing only after the game runs at all, which is still the
open work of the [roadmap](roadmap.md).

## The sources

- [PCGamingWiki: The Settlers III](https://www.pcgamingwiki.com/wiki/The_Settlers_III)
- [ReSettlered IV](https://github.com/fthomys/ReSettlered4)
- [s4-native](https://github.com/rengare/s4-native)
- [aLobby](https://lobby.siedler3.net/en)
- [Settlers United](https://settlers-united.com/en/)
- [MobyGames: The Settlers III - Ultimate Collection](http://www.mobygames.com/game/2688/the-settlers-iii-ultimate-collection/specs/)
