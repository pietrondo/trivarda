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
- [x] The maths of the processor: the coprocessor of the numbers,
      the multiplications with the two halves, the turns.
- [ ] The remaining instructions. The list is in the translation report of
      the data folder; what is left is mostly the data of the program,
      which is never run.
- [x] The exceptions of C++: the chain of `fs:[0]`, the record of the
      exception and the context, so that the handler of the translated C
      library finds the `catch` of the game.
- [x] The whole code of the game, not only what the entry point reaches:
      the functions that the game calls without a name are found by
      reading the pointers of the data of the program.

## The game

- [x] The window and the drawing: DirectDraw is in the runtime, and the
      window of the launcher shows the picture the game draws.
- [x] The registry of the game: the key of Blue Byte, with the settings
      it reads and the ones it writes.
- [ ] The sounds and the music.
- [x] The files of the game: the runtime opens them, reads them and
      writes them, with the folder of the game as the reads and the data
      folder as the writes.
- [ ] The formats of the files of the game: the pictures in `GFX`, the maps
      and the data in `S3` and `S3QOTA`.
- [ ] The campaigns of *The Settlers III* and of *Quest of the Amazons* from
      the beginning to the end.
- [ ] The map editor.
- [ ] The multiplayer.

## The picture

The game draws with DirectDraw on the CPU. The steps, their size and what
the community and the other recomps do are in
[docs/graphics.md](graphics.md).

- [x] The surface of DirectDraw in the runtime, and the window of
      the launcher that shows it.
- [ ] The sizes of the monitor, as fullscreen, as a borderless window or
      as a window.
- [ ] The modes of the game: 640x480, 800x600 and 1024x768.
- [ ] The widescreen modes, by changing the resolution the game believes
      it has while it is translated.
- [ ] The side panel and the small map grow with the screen.
- [ ] The surface goes to the graphics card, so the scaling is free.
- [ ] The Miles sound system, translated like the rest.

## The launcher

- [x] Find the copy of the game and check it.
- [x] Read the languages of the copy.
- [x] Translate the copy and build it.
- [x] English and Italian for the launcher's own words.
- [x] The RecompLauncher file.
- [x] A window for the launcher, so the player does not need the command
      line. English and Italian, in the colours of the game.
- [x] The home page of the launcher, for the browser.
- [x] The setup step for RecompLauncher: no window, lines of progress, the
      build is kept and the copy is not asked for again.
- [ ] The settings of the game in the launcher.

## The packages

- [ ] A package for Windows.
- [ ] A package for Linux.
- [ ] The release workflow that builds both.

## How far the translation gets

The numbers below are for the build the recompiler knows
(`S3.EXE`, sha256
`00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b`),
measured on 12 December 2026.

| What | How many |
|---|---|
| Functions found | 29040 |
| Basic blocks | 103136 |
| Instructions | 12118296 |
| Instructions not translated yet | 350 |

The numbers change with every change of the translator. The report of the
last run is in `build/report.md` in the data folder of the player.

## Where the game stops today

The translated game starts the program of Windows, answers the calls of
the system one after the other and goes on with the game itself. The
stops it went through, in order:

1. The start-up of the C library, because the runtime answered the
   locale of the system in the wrong way: the code page was never
   written in the buffer of the game and the country and the language
   were empty. The runtime writes them as Windows does.
2. The locale of the system again, whose table of values was wrong:
   the names of the days and of the months were the codes of the
   currency. The table now holds the values of `winnls.h`.
3. The key of the registry the game reads at the start,
   `HKLM\\Software\\BlueByte\\Siedler3\\1.0`: the runtime had no
   registry and answered "file not found", so the game formatted the
   message and threw a C++ exception. The runtime has a registry now,
   with the settings of the game.
4. The size of the values of the registry: `lpcbData` points to the
   size of the buffer, and the runtime was reading it as if it were the
   size itself, then it was writing the size on the pointer. The game
   was left with a pointer to nowhere and stopped reading at the
   address 0. The same mistake was in the enumeration of the keys and
   of the values, where the size of the name is also a pointer.
5. The exception of C++: the runtime had no way to unwind the stack, so
   a throw of the game ended the run. The runtime walks the chain of
   `fs:[0]` now, builds the record of the exception and the context of
   the thread and gives them to the handler of the translated C
   library.
6. The data of the game: it asked where its program was, and the
   runtime answered with the name alone, so it never found its files.
   The runtime answers with the whole path, and the attributes of the
   files and the listing of the folders are the ones of the machine.
7. The files that the game moves: the ones of the CD and the maps of
   the multiplayer. The runtime moved nothing, and said that it had.
   Now the files are copied in the data folder of the launcher, and
   the copy of the player stays where it is.
8. The handler of the exceptions: the game pushes it right before it
   sets the chain of the thread, and the translator was leaving it out
   when it did not start on a word. The translator takes it now, and it
   looks for the functions that set the chain by their shape, because
   the game only reaches them by throwing.
9. The convention of the stack of the calls of the text:
   `wsprintfA` and `wvsprintfA` take their arguments off the stack,
   as every function of Windows does, and the runtime was leaving them
   to the caller. The stack of the game went off by twelve bytes at
   every call, and the game crashed while it wrote the report of its
   errors, at `0x0061BB51`, with the register `edi` at `1`.
10. The maps of the multiplayer: the game asks for them with the name
    of the mission (`448-2-Island 3.map`) and the copy of the game has
    them with the name of the file (`448-2-island_3.map`). The move
    failed, the error of a file that is not there stayed in the
    runtime, and the game threw an exception of C++ at the start-up.
    The runtime looks for the file that answers to the name of the
    mission.
11. The registry of the game: three of the values it asks for were not
    there (`InPatch` of the key of the patches, `SystemBackBuffer`
    of the general settings and `Seed` of the class of DirectDraw).
    The query that failed left the error 2 in the runtime, the game
    read it as the error of a file that is not there and threw an
    exception.
12. The heap of the library of the game: the game asks the size of a
    block thousands of times while it arranges the heap, and it asks
    for a block that grows. The runtime answers the real size now and
    copies the content of the old block into the new one.
13. The pool of the memory of the game: the game stops deeper, in the
    manager of its own pool, at `0x00628B21`, where it writes at
    `0x20C5D71C`, outside of the memory of the guest. The pool works
    on an arena of one megabyte that it takes with `VirtualAlloc` and
    that it commits in pieces of thirty-two kilobytes: four pieces
    were committed, which reach the page 31 of the arena, and the free
    list of the pool points to a block of the page 60, that the game
    never committed. The runtime does not keep the pages that are
    reserved apart from the ones that are committed, and its heap is a
    counter: it gives the memory and never takes it back, while
    Windows gives it back and keeps the blocks of the game in one list.

The next stop is still the memory: the runtime answers what the game
asked so far, and the stops that come are the ones of the pool of the
game and of its heap, before the game draws its first picture and
opens its first window. The work of ReSettlered IV
(`runtime/win32/seh.c`) is the model for the exceptions:
the runtime walks the chain of `fs:[0]`, builds the record of the
exception and the context, and lets the handler of the translated C
library find the `catch`.

The gap against ReSettlered IV and ReSettlered II, feature by feature,
is in [docs/benchmark.md](benchmark.md).

The rule of the project is the same: what is not known stops the game
loudly and says what it was, so the list of what is missing grows with
evidence and not with guesses. The stack of the guest is watched too:
when it leaves the place where it belongs, the game stops there and says
how it got there. The imports the runtime answers are in
`crates/s3-runtime/src/win32.rs`; the instructions that are not translated
yet are in the translation report of the data folder.
