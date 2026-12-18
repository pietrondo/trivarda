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

## Tutorial text

The tutorial draws its captions into a top-down monochrome DIB selected into
a compatible GDI device context. The game composites that mask onto the
map itself. The runtime keeps the DIB alive across `DeleteDC`, draws the
text into the selected bitmap, and returns the laid-out height from
`DrawTextA`. `GdiFlush` succeeds because drawing is synchronous.

The DirectDraw text path used by the menu is separate. A local Windows
diagnostic run showed the English welcome caption and advanced once, to
the F1 screen-mode instruction. Finishing the first in-game objective is
not yet verified.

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
