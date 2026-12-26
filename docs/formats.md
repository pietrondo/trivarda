# The formats of the files of the game

The game reads its pictures, its maps, its voices and its films from
files. This page says what those files look like, read from a copy of
the game on the player's machine.

Nothing is copied out of the copy: only the structure of the files is
written down here. The rules below are checked by
[tools/check-formats.py](../tools/check-formats.py), which only reads:

```
python tools/check-formats.py "C:\GOG Galaxy\Games\Settlers 3 Ultimate"
```

## The copy

| Folder | What is in it |
|---|---|
| `GFX` | 92 `.dat` files: the pictures of the game |
| `SND` | 2 `.dat` files: the sounds of the game |
| `MUSIC` | 13 `.ogg` files: the music, Track02 to Track14 |
| `S3` | the missions: 24 maps, 24 voices, 16 films |
| `S3QOTA` | the missions of the Amazons: 24 maps, 24 voices |
| `S3MCD` | the maps of the CD: 24 files, no voices |
| `Map` | 178 maps: single, tutorial, multi and user |

The maps of the missions are the same maps in three places: `S3`,
`S3MCD` and `S3QOTA` hold the ones the game plays, `Map` holds the
ones the player made.

## The pictures: GFX

Every file of `GFX` is a container of pictures. 91 of the 92 have the
same first 96 bytes; the 92nd is a program, and is told about below.

The header is 24 little endian 32 bit numbers:

| Field | Value | What it is |
|---|---|---|
| 0 | 267012 | the magic |
| 1 to 7 | 12, 0, 84, 32, 64, 0, 16 | the same in every file |
| 8 | 31744 or 63488 | the width of the set of pictures |
| 9 | 992 or 2016 | the height of the set of pictures |
| 10 | 31 | the number of the set |
| 11 | 0 | always 0 |
| 12 | the size of the file | the size of the file |
| 13 | 84 | the same in every file |
| 14 | varies | |
| 15 to 19 | offsets | five pointers inside the file |
| 20 | offset | the index of the file |
| 21 | 6404 | the same in every file |
| 22, 23 | varies | |

### The name carries the size

The suffix of the name is the width, the height and the number of the
set, in hexadecimal, one after the other:

```
Siedler3_00.7c003e01f.dat   ->  31744 x 992,  set 31
Siedler3_00.f8007e01f.dat   ->  63488 x 2016, set 31
```

91 files of the 92 follow the rule and the checker proves it.

### Two sets of the same size

Every number has two files, one for each set: the low one
(`7c003e01f`) and the high one (`f8007e01f`). The two have the same
size and the same header, but different pictures: 7 of the 45 pairs
are byte for byte the same, 7 differ in 1.3 % of their bytes and the
other 31 differ between 53 % and 97 %.

The numbers that are there: 00 to 18, 20 to 27, 30 to 38, 40 to 48,
60, 61 and 99. The number 99 only exists in the high set.

### One file of GFX is a program

`GFX/Siedler3_18.f8007e01f.dat` starts with `MZ` and has a PE header
with five sections: it is a 32 bit program, not a container of
pictures. The game names this path among the other GFX names
(`Gfx\Siedler3_18.f8007e01f.dat`), so a loader has to look at the
magic before it reads the file.

### What is not decoded yet

The body of the containers, the index and the pictures themselves are
not decoded. They are what the HD pictures need, so the loader of the
game is the source to read next.

## The sounds: SND

Two files: `Siedler3_00.dat` (11.9 MB) and `siedler3_01.dat`
(160 KB). The first 28 bytes are a header:

| Field | Value |
|---|---|
| 0 | 70980 (the magic) |
| 1 | 2 |
| 2 | 0 |
| 3 | 28 (the index starts there) |
| 4 | the size of the file |
| 5 | -1 or 1 |
| 6 | 28 |

The index that starts at 28 is a list of numbers. What they mean and
where the sound blocks are is not decoded yet.

## The maps: MAP

250 files: 178 in `Map` (single, tutorial, multi, user), 24 in `S3`,
24 in `S3QOTA` and 24 in `S3MCD`.

The first 12 bytes:

| Bytes | What it is |
|---|---|
| 0 to 3 | four bytes: 180 different values in the 250 files |
| 4 to 7 | the version: 10 (214 files) or 11 (36 files) |
| 8 to 11 | another number: 147 different values in the 250 files |

The rest of the file is neither text nor a zlib stream: it has 4.9 to
7.9 bits of entropy per byte, so it is compressed or encrypted. The
game checks it, and says so when it does not like it:
`DLG: Invalid map checksum. Map: %x  Expected: %x`.
The copy of the game has zlib 1.1.3 inside, but no zlib stream was
found in the body of any of the 250 maps.

The format of the body is not decoded yet. The loader of the game is
the source to read next.

## The voices: WAV

48 files, in `S3/MIS_V` and `S3QOTA/MIS_V`: RIFF/WAVE, uncompressed
PCM, one channel, 22050 Hz, 16 bits. The chunk `fmt ` says so, and the
chunk `data` reaches the end of the file.

## The films: AVI

16 files in `S3/ADD/001`: RIFF/AVI, with the list `hdrl`, a `JUNK`
chunk, the list `movi` and the index `idx1`. The name says which
mission a film belongs to (`01_00_00.DAT`).

## The music: OGG

13 tracks, `Track02.ogg` to `Track14.ogg`, Ogg Vorbis. The game does
not read them: `_inmm.dll`, the MCI shim of the GOG release, reads
`%s\Track%02d.ogg` and plays them with the commands of MCI (`play cdaudio from %d to %d notify`,
`stop cdaudio`, `pause cdaudio`). The runtime answers those commands
itself, in `crates/s3-runtime/src/music.rs`.

## The paths the game asks for

The strings of `S3.EXE` say where the files are:

| Path | What it holds |
|---|---|
| `S3\Mis_M\A\j1.map` to `j8.map` | 8 maps of the first campaign |
| `S3\Mis_M\E\e1.map` to `e8.map` | 8 maps of the second campaign |
| `S3\Mis_M\R\r1.map` to `r8.map` | 8 maps of the third campaign |
| `S3\Mis_V\A\srgt01.wav` | the voices of the first campaign |
| `S3\Add\001` and `S3\Add\002` | the films of the missions |
| `S3Qota\Mis_M\G\g01.map` to `g12.map` | 12 maps of the Amazons |
| `S3Qota\Mis_M\Z\z01.map` to `z12.map` | 12 maps of the Amazons |
| `S3Qota\Mis_V\G\spgb01.wav` | the voices of the Amazons |
| `S3MCD\Map\Mis_M\A\j1.map` | the same maps, on the CD |
| `Map\Single\demo.map`, `Map\Tutorial\t1.map` | the demo and the tutorial |
| `Map\Multi\*.map` | the maps of a game with friends |
| `Map\User\*.map` | the maps of the player |
| `Gfx\Siedler3_18.f8007e01f.dat` | the program that is not a picture |
| `Gfx\Siedler3_60.f8007e01f.dat` | one of the sets of pictures |

## The other files of the copy

| File | What it is |
|---|---|
| `DATA.DAT` (27 KB) | an HTML page, not data of the game |
| `S3.DAT` | empty |
| `S3CD1.DAT`, `S3CD2.DAT` | one byte each |
| `S3Editor/S3Editor.gfx` (7.6 MB) | not a container of pictures: its head is not the magic 267012 |
| `S3Editor/S3Editor.uif` (676 bytes) | a small file of the map editor |

## The checker

`tools/check-formats.py` reads a copy of the game and checks the rules
of this page: the header of the pictures and the name that carries the
size, the header of the sounds, the header of the maps, the chunks of
the voices, the chunks of the films and the magic of the music. It
prints one line per family of files and fails when a rule does not
hold:

```
GFX: 91 pictures, 1 files that are programs
SND: 2 files
MAP: 250 files, versions {10: 214, 11: 36}
WAV: 48 files
AVI: 16 files
MUSIC: 13 tracks
all the format checks passed
```
