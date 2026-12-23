# What a 2026 version can be

The game is from 2003, and in a recomp none of the old program is left:
the code is translated, the picture is a buffer of bytes, the sound is a
buffer, the texts are read by us, the input is what the machine has.
Every limit of 2003 can be dropped, and in a recomp each one costs less
than it did.

This file lists them, what each one gives to the player, and what it
costs to build. The order matters: the picture first, because without a
window nothing else can be seen.

## The picture

| What the game had | What a recomp can do | Cost |
|---|---|---|
| 1024x768, 4:3, changed with F1, F2, F3 | any size of the monitor, fullscreen or window, scaled | medium |
| The size of the screen fixed in the code | wide screen: the game is told it has a 16:9 screen and lays out the wider map itself | large |
| 16 bit colours | 32 bit colours, no banding | small |
| The picture drawn by the CPU | the same renderer, but the surface goes to the card as a texture, so the scaling is free | medium |
| The side panel of a fixed height | the panel and the small map grow with the screen, as in *ReSettlered IV* | medium |
| No frame rate, no VSync | frame rate, VSync, a frame limiter, a borderless window | small |
| The interface of 640x480 | an interface that follows the size of the window | medium |

The wide screen is the one worth the most, and the one a recomp can do
better than a patch. aLobby changes the numbers the program believes
about the screen; we change them while the code is translated, so the
game itself draws the wider map and the panel, and nothing is stretched.
The cost is that the layout of the interface has to be understood, piece
by piece, and no tool does that for us.

Where the picture travels matters for the cost. The game draws into a
DirectDraw surface; the runtime gives it a buffer, and the launcher shows
that buffer in the window. The guest is a program of its own, so the
frames travel through a shared buffer between the two.

## The sound

The game plays its sounds with the Miles Sound System, through `winmm`.
The system is translated too, as s4-native does, and then the sound of
2003 becomes the sound of the machine.

| What the game had | What a recomp can do | Cost |
|---|---|---|
| The mixer of Win95 | every device of the machine, with 5.1 and a resampler | medium |
| Music, effects and speech mixed by the game | a mixer with a volume for each, saved by the player | small |
| The audio of the CD | the sound comes from the files of the copy, at any sample rate | small |
| The films of the intro in Indeo | modern video, or no films at all | medium |
| The music of Miles, played as it was | a modern sound font, with the instruments of the machine | medium |

## The speed

The game was made for a processor of 2003 and it shows: the simulation
waits for the machine, the map is small, the citizens are few, the
pathfinding stutters. A recomp has all the room of 2026.

| What the game had | What a recomp can do | Cost |
|---|---|---|
| The simulation bound to the speed of the CPU | a faster game, with the speed chosen by the player | small |
| A map that fits in the memory of 2003 | a bigger map, with the same rules | large |
| A fixed number of citizens | more citizens, and more of them that work | large |
| Pathfinding that stutters | the same pathfinding, with the waiting gone | medium |
| The renderer of the CPU, at the size of the game | the same renderer on the card, as in *ReSettlered IV* | large |
| The files of the CD | the files of the copy, read once and indexed | small |
| Nothing to install | nothing to install | done |

The renderer is the one that decides everything else. If the surface
stays on the CPU, the game is fast enough as it is and the picture is
exactly the picture of 2003. If it goes to the card, the game gets the
scaling, the widescreen and the frame rate for free, at the price of
rewriting the renderer, which is the largest single piece of work of
the project.

## The texts

The game speaks the languages of the copy: GOG sells the English, the
German and the Polish texts. The texts are not in the code, they are in
the files of the copy, and the game reads them when it starts.

In a recomp we are the ones who read them, so the texts can be changed
without touching the copy of the player.

| What the game had | What a recomp can do | Cost |
|---|---|---|
| The three languages of GOG | any language, with a translation made for it (to be checked: where the game reads its texts) | medium |
| The fonts of the game | a font that fits every language, at any size: on Windows the host GDI renders the face, size and weight the game asks for; the bitmap strike is only the fallback elsewhere | medium, started |
| The texts of 2003 | texts written again, with the errors of 2003 fixed | large |
| An interface made for 640x480 | an interface that follows the size of the window | medium |

An Italian text is possible here, and it is the one thing the launcher
alone cannot do: the launcher speaks Italian today, the game does not,
because the texts of the game belong to the copy of the player. The
Italian of the game is work on the texts, not on the code.

## The machine

| What the game had | What a recomp can do | Cost |
|---|---|---|
| Keyboard and mouse | gamepad, remappable keys, a free cursor | medium |
| A monitor of 2003 | ultrawide, high refresh rate, high DPI | small, once the picture is on the card |
| The CD drive | nothing | done |
| DirectX 6 | nothing | done |
| Windows 95 to XP | every system, the handheld ones included | small |

## The order

| Step | What it gives | Size |
|---|---|---|
| The window and the surface | the game draws into a DirectDraw surface; the runtime gives it one and shows it in a window | large |
| The modes of the game | 640x480, 800x600 and 1024x768, chosen by the player | small, once the surface exists |
| Any size of the monitor | the window is the size the player wants; the picture is scaled into it | medium |
| The sound | the Miles sound system is translated too, as in s4-native | large |
| The texts | the texts of the copy are read by us, so they can be translated | medium |
| Widescreen | the resolution the game believes it has is changed while it is translated | large |
| The panel and the map | the side panel and the small map grow with the screen | medium |
| The films | the Indeo codec of the intro is translated | large |
| The picture on the card | the surface goes to the card as a texture, so the scaling is free | medium |

Every step is worth doing only after the game runs at all, which is
still the open work of the [roadmap](roadmap.md).

## The sources

- [PCGamingWiki: The Settlers III](https://www.pcgamingwiki.com/wiki/The_Settlers_III)
- [ReSettlered IV](https://github.com/fthomys/ReSettlered4)
- [s4-native](https://github.com/rengare/s4-native)
- [aLobby](https://lobby.siedler3.net/en)
- [Settlers United](https://settlers-united.com/en/)
- [MobyGames: The Settlers III - Ultimate Collection](http://www.mobygames.com/game/2688/the-settlers-iii-ultimate-collection/specs/)
