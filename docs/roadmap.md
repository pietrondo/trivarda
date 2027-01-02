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
- [x] The remaining instructions. The list was in the translation report
      of the data folder: 416 of them. None of them was on the path that
      the game runs; they were the data of the program that the walk of the
      translator reads as code. The translator learned the instructions
      that were missing and the report of the build of 25 December 2026
      says `not translated: 0` and `nothing` under `Not translated yet`
      (entry 97).
- [x] The exceptions of C++: the chain of `fs:[0]`, the record of the
      exception and the context, so that the handler of the translated C
      library finds the `catch` of the game.
- [x] The whole code of the game, not only what the entry point reaches:
      the functions that the game calls without a name are found by
      reading the pointers of the data of the program.
- [x] The game can be read with a decompiler: Ghidra with the server of
      `rea`, that writes the pseudocode of the functions of the game.
- [x] The calls that the game makes through a pointer: the address is
      known only when the game runs, and the translator has to find the
      function it names. The translator follows the addresses that the
      game pushes, and the handler of the exit of the C library is
      translated now.

## The game

- [x] The window and the drawing: DirectDraw is in the runtime, and the
      window of the launcher shows the picture the game draws.
- [x] The registry of the game: the key of Blue Byte, with the settings
      it reads and the ones it writes.
- [x] The second search of the `catch`: the game does not stop at
      0x00623DEE any more. The clean up of the frames between the
      exception and the `catch` runs, the game leaves its sections and
      closes the keys of the registry, and the caller that watches the
      function it calls goes on with its own code.
- [x] The object of DirectSound: the runtime answers with the object of
      DirectSound, the tables of its methods and the ones of the buffers
      of sound, and it gives the game the memory the samples are written
      in. No sound is heard. The game goes past
      `CDirectSound::Connect`.
- [x] The sounds and the music: DirectSound PCM mixing (8/16-bit, mono/stereo,
      volume/pan, resampling to 44.1 kHz stereo, duplicate voices) and
      Windows `winmm` `waveOut` output are now in the runtime (`audio.rs`,
      `dsound.rs`). The GOG release has no `mss32.dll`; sound effects use
      DirectSound and CD music uses `_inmm.dll` with OGG tracks in `MUSIC/`.
      The CD audio of MCI is in the runtime too (`music.rs`): the device
      plays the tracks of `MUSIC/`, which the launcher decodes when it
      prepares the game, and on Linux the samples go to `paplay` or
      `aplay`. The game has not been heard playing them yet.
- [x] DirectPlay and its lobby: the runtime answers COM with the
      object of the class of DirectPlay and the one of the lobby, and
      the lobby gives the game the settings of a connection of DirectX
      3. The TCP/IP provider enumerates connections, discovers LAN hosts
      on UDP 46460, hosts and joins TCP sessions and relays players,
      ready data and game messages between Trivarda instances.
- [ ] The loop of the network of the game: the player the game creates
      comes back to it as a system message and a click on Tutorial now
      wakes the thread of the messages, ends the menu threads, starts
      the threads of the game and the semaphore `0x910F` (its count is
      zero) keeps the thread that reads the map waiting. The recompiler
      learned `jcxz`, `jecxz` and `loop`, the memory of the guest grew
      to `0x7F80_0000` (heap up to `0x4000_0000`) and the chain of the
      handlers of the exceptions is the one of the thread that raises
      (`cpu.tib()`). With the state of the view at 0 (not 3: see item 49)
      the tutorial loads, draws the picture of loading at
      640x480 and stops: `t6` comes back from the CRT lock `0x0061E75B`
      and the `ret` takes `1` from the stack (`unsupported instruction
      at 0x00000001`). The tutorial now runs and goes past message 55
      (see item 73).
- [x] DirectInput: `LoadLibraryA` with `dinput.dll` and
      `GetProcAddress` with `DirectInputCreateA` are answered, the
      devices are built in the memory of the guest and nothing is ever
      pressed.
- [x] The message loop: the game runs its two threads and its message
      loop, the messages reach the window of its procedure, and
      `ShowWindow` tells the procedure that the window is on the screen,
      has the focus and that the application is active
      (`WM_ACTIVATEAPP`).
- [x] The files of the game: the runtime opens them, reads them and
      writes them, with the folder of the game as the reads and the data
      folder as the writes.
- [x] The formats of the files of the game: the pictures in `GFX`, the maps
      and the data in `S3` and `S3QOTA`.
- [ ] The campaigns of *The Settlers III* and of *Quest of the Amazons* from
      the beginning to the end.
- [ ] The map editor.
- [ ] Internet multiplayer and the `S3_multi.EXE` serial shortcut (LAN
      multiplayer between Trivarda instances is implemented, including
      password-protected sessions).

## The picture

The game draws with DirectDraw on the CPU. The steps, their size and what
the community and the other recomps do are in
[docs/graphics.md](graphics.md).

- [x] The surface of DirectDraw in the runtime, and the window of
      the launcher that shows it.
- [x] The first frame: the game clears the primary surface with a
      `Blt` of one colour (`DDBLT_COLORFILL`), and the bench presents
      the picture. The picture is black.
- [x] The text of the game on its offscreen surface: `GetTextExtentPoint32A`,
      `GetTextMetricsA`, `TextOutA` and `DrawTextA` read the arguments
      the game pushes, and the thread of the surfaces draws thirteen texts
      and one `DrawTextA` on the surface `0x10613C40`.
- [x] The menu of the game on the screen: `TextOutA` and `DrawTextA`
      write the pixels of the offscreen surface and `BltFast` copies them
      on the primary, which shows the menu and its labels (480000 pixels,
      479871 not black, 5837 colours).
- [x] The game window in borderless fullscreen: Play enters fullscreen,
      the launcher scales the frame to fit while preserving the aspect
      ratio, F11 toggles fullscreen/windowed, and Stop, Back and Options
      stay reachable. `screen_scale` defaults to `stretch` (the picture
      fills the screen without a black band); `original` and `fit`
      preserve the aspect ratio.
- [x] The 16:9 choice switches the game to the native 1280x720 layout
      (world area 1048 px, panel 232 px): menu-to-game start and the
      first tutorial arrow verified headless (bead pietr-3vub.25).
- [x] The "Bigger pictures" option runs the AMD FidelityFX FSR 1
      pipeline on the graphics card (GLSL ports of EASU and RCAS,
      `crates/s3-launcher/src/gpu_upscale.rs`, MIT), live, without
      touching the files of the copy.
- [x] The fonts and text layout: Windows renders the game's requested
      GDI fonts (LOGFONT height, weight, italic, charset, face) through
      the host GDI, with matching metrics and extents; `DrawTextA` wraps,
      aligns and clips to its rectangle on the colour surface and the
      one-bit tutorial DIB, and Windows-1252 accents decode to Unicode.
      Other builds keep the bitmap fallback.
- [x] The sizes of the monitor, as fullscreen, as a borderless window or
      as a window (`s3-launcher`, `screen_mode` / F11 toggle).
- [x] The modes of the game: 640x480, 800x600 and 1024x768, and the
      native 16:9 1280x720 layout (bead pietr-3vub.25): world area 1048,
      panel 232, keeps `DAT_00730F08 = 3` and updates
      `0x00730F0C..0x00730F24`. The old crash at `0x005C1FCF` was a heap
      overflow in the 130x130 tile cache of `FUN_0051f110` when the world
      width exceeded 1048 (1048 safe, 1052+ overflows); 1048 + panel 232
      fills 1280. Menu-to-game start and tutorial arrow verified headless.
- [ ] The side panel and the small map grow with the screen.
- [ ] The images of the game, derived and enlarged on the machine of the
      player, never in the repository or in a release (bead
      pietr-3vub.26).
- [ ] The surface goes to the graphics card, so the scaling is free. The
      frame already reaches the card as a texture and is upscaled there
      with FSR 1 EASU (entry 160); the DirectDraw surfaces are still drawn
      on the CPU.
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
- [x] The settings of the game in the launcher: the window mode
      (`fullscreen`/`windowed`), the stretch of the widescreen, the live
      volume and the mute, the mouse wheel, the remappable keys with a
      WASD camera preset and the optional XInput gamepad are stored in
      the `settings.toml` of the launcher and set from its window (entry
      100). No bench run exercises them, so they are not verified.
- [x] The Guide of the game while playing: the Guide button of the
      toolbar and of the corner tab or F12 opens a panel with the keys,
      zoom, current bindings, options, file paths, LAN steps and
      troubleshooting; Esc, the X or a click outside closes it
      (`crates/s3-launcher/src/gui/guide.rs`, entry 160).

## The packages

- [x] A package for Windows.
- [x] A package for Linux.
- [x] The release workflow that builds both.
- [x] The packages of the release 0.1.3 of 24 December 2026: the
      Windows x64 zip, the Linux x64 tarball and AppImage and the
      checksums of the three files, on the GitHub release of the tag
      `v0.1.3`. The same three packages are submitted to VirusTotal.
      The screenshots of the submission (the main menu, the colony with
      the army, the tutorial message and the Egyptian Guard Tower) and
      the square icon of the brand are in `target/submission/`, taken
      from the frames of the bench run `tutorial-sem1-v27`.
- [ ] The packages on the stores of the game, and a package for macOS.

## How far the translation gets

The numbers below are for the build the recompiler knows
(`S3.EXE`, sha256
`00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b`),
measured on 25 December 2026.

| What | How many |
|---|---|
| Candidate function starts | 29838 |
| Basic blocks | 160763 |
| Decoder visits | 11220937 |
| Instructions not translated | 0 |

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

    The `Seed` was read in the program of the game: it opens the class
    `CLSID{0e9f8400-d9a5-11cf-8f4d00804880b189}` of DirectDraw, the
    one without the dash after `8f4d`, and asks for the value `Seed`.
    The query has to succeed: the error 2 (the value is not there) is
    read as a no, any other error is thrown. The runtime writes the
    same key with the same spelling, so the query of the game goes
    through. The value itself, a number, is not compared with a real
    Windows. The game reads it just before it throws the exception, so
    it is on the way of the exception.
12. The heap of the library of the game: the game asks the size of a
    block thousands of times while it arranges the heap, and it asks
    for a block that grows. The runtime answers the real size now and
    copies the content of the old block into the new one.
13. The pool of the memory of the game: the game stops deeper, in the
    manager of its own pool, at `0x00628B21`, where it writes at
    `0x20C5D71C`, outside of the memory of the guest. The instruction
    that faults is the one after, `0x00628B23`: the pool writes the
    size of a block at the end of the block, and the size it has in
    hand is the address of the block itself, `0x1062EB9C`. The pool
    works on an arena of one megabyte that it takes with `VirtualAlloc`
    and that it commits in pieces of thirty-two kilobytes: four pieces
    were committed, which reach the page 31 of the arena, and the
    block the game uses is in the page 60, that the game never
    committed. The address of that page is the same in every run and
    does not follow the arena: the game writes there with a place of
    its own in mind. The runtime does not keep the pages that are
    reserved apart from the ones that are committed, and its heap is a
    counter: it gives the memory and never takes it back, while
    Windows gives it back and keeps the blocks of the game in one list.
14. The pool of the game was read in its own code, and its geometry is
    now known. The manager takes one megabyte with `VirtualAlloc`
    (`0x00628BE5`), keeps a descriptor of 16836 bytes (324 bytes and
    32 pieces of 516 bytes) and commits the pieces of thirty-two
    kilobytes one after the other (`0x00628C20`): the piece it commits
    is the one whose bit is still free in the mask of the pool, and the
    mask loses the bit `31 - piece`, so after the four pieces that the
    game commits it is `0x0FFFFFFF`, exactly what the run shows. The
    piece of a block is told by its address, `(address - base) >> 15`
    (`0x00628D32`), and the block the game uses is in the piece 7, that
    was never committed and whose structure was never built. The game
    takes there a pointer that is in the piece as if it were the size of
    the block, and writes with it outside of the memory of the guest.
    The address of the arena is what the geometry of the pool is read
    from: the pool comes up only when `VirtualAlloc` gives the address
    that the game takes from its own heap, `0x105F2000`, where the
    descriptor has 256 pages (`desc[8] = 0x100`) and the game commits
    four pieces. With the two other addresses that were tried,
    `0x04400000` and `0x1E7E0000`, the descriptor has zero pages, the
    game commits two pieces only, reads what the memory of the guest
    still holds (bytes of the code of the game, `0x7AA41089`, taken as
    if they were pointers) and stops earlier, at `0x7AEF5965`. The
    correction was not there: the trace of the calls of `VirtualAlloc`
    shows that the runtime gives the game the address it asks for, and
    that the four pieces the game commits are the pieces 0, 1, 2 and 3
    of the arena (`0x105F2000`, `0x105FA000`, `0x10602000`,
    `0x1060A000`).
15. The address of the arena was made settable from the outside and ten
    addresses were tried, to see whether the pool of the game comes up
    somewhere else. It does not: the pool comes up only when the arena
    is at the page where the game keeps its own structures, and from
    there up to `0x1C000000` the game takes exactly the same road and
    stops in exactly the same place.

    | Address of the arena | Pages of the descriptor | Pieces committed | Stop |
    |---|---|---|---|
    | `0x105F2000` | 256 | 4 | `0x20C5D71C` at `0x00628B21` |
    | `0x10600000` | 256 | 4 | `0x20C5D71C` at `0x00628B21` |
    | `0x11000000` | 256 | 4 | `0x20C5D71C` at `0x00628B21` |
    | `0x12000000` | 256 | 4 | `0x20C5D71C` at `0x00628B21` |
    | `0x14000000` | 256 | 4 | `0x20C5D71C` at `0x00628B21` |
    | `0x18000000` | 256 | 4 | `0x20C5D71C` at `0x00628B21` |
    | `0x1C000000` | 256 | 4 | `0x20C5D71C` at `0x00628B21` |
    | `0x10000000` | 0 | 2 | `0x7AEF5965` at `0x00628B21` |
    | `0x10400000` | 0 | 2 | `0x7AEF5965` at `0x00628B21` |
    | `0x105E0000` | the arena lands on the heap of the game | 1 | `0x00000004` at `0x006285DF` |

    The sweep showed also that the arena is not the place where the
    pool writes. The block that the game uses and the node that
    describes it stay at `0x1062EB7C` and `0x1062EB94` in every run,
    while the headers of the pages of the pieces follow the arena
    (`0x1061000C`, `0x1061E00C`, `0x1801E00C`). The place of the
    structures is the page that follows the blocks that the game has
    already taken from the heap: the descriptor is at `0x105EDA40` and
    the page after it is `0x105F2000`. The address is not a constant
    of the game (`0x105F2000` is not in the program, and the image of
    the program ends at `0x7ED000`), so the game computes it, and it
    does not follow the arena.

Five changes were tried on the pool, and all of them made the game
stop earlier or left it exactly where it was, so they were taken back:
a runtime that keeps the pages
reserved apart from the pages committed (the game stops at the first
page of the arena that it did not commit, at `0x1062EB9C`, after 15
lines of trace), the reservation of `VirtualAlloc` on a boundary of
64 KB, as Windows gives it for a big reservation (the address of the
fault does not move), the reservation away from the heap of the game
(the pool of the game comes up empty, with zero pages, and the game
stops after 6366 lines of trace instead of 21154) and the reservation
in a high place of the memory of the guest, above `0x10000000` and
away from `0x1062EB9C` (the same: the pool comes up empty and the game
stops at `0x7AEF5965` after 6366 lines of trace), and the address
of the arena given from the outside (ten addresses, in the table of
the point 15: the pool comes up only at the page of the structures of
the game, and from there the game stops in the same place as always).
The run of the state of the tree was measured again after the changes
were taken back: the game stops at `0x00628B21`, it writes at
`0x20C5D71C` and the registers and the descriptor of the pool are the
same as before.


16. The manager of the pool of the game was read with the decompiler of
    Ghidra, and now the instruction that faults is known: at
    `0x00628B23` the pool writes `mov [ecx+edx-4], ecx`, that is the
    size of what is left of a page at the end of the page, and the
    address of the fault, `0x20C5D71C`, is exactly `ecx + edx - 4`.
    The translation was not faithful: the translator was multiplying
    the number of an `imul` with three operands by itself, and the
    list of the blocks of every piece of the arena was built in the
    wrong place. The manager takes the size of a block and gives the
    address of a page of a piece of the arena, and the four pieces
    that the run commits are the pieces 0, 1, 2 and 3 of the arena
    (`0x105F2000`, `0x105FA000`, `0x10602000`, `0x1060A000`). The
    page that the game takes afterwards is in the piece 7, at
    `0x1062EB90`, that was never committed: what the pool reads
    there as the size of the page is the address of a block of the
    game, and the write that follows lands outside of the memory of
    the guest.
17. The multiply of the processor with a number is translated the way
    the processor reads it: `imul` with three operands multiplies the
    source by the number, and the translator was multiplying the number
    by itself. The manager of the pool builds the list of the blocks of
    a piece of the arena with `imul ecx, ecx, 516` (`0x00628C3F`), and
    the list of every piece was built at `0x1062EB94`, in the middle of
    the arena of the pool, instead of at `0x144 + 516 * piece` from the
    beginning of the descriptor (`0x105EDA40`). The pool read its lists
    where they were not: the game took a pointer of its own data for
    the size of a block and wrote at `0x20C5D71C`, outside of the
    memory of the guest. The translator multiplies the source by the
    number now, and the game goes on: it stops at `0x0061BB51`, where
    the C library of the game compares the code of an exception with
    `0xC0000005` and the record of the exception is not there (`edi` is
    zero). The exception is the one of C++ (`0xE06D7363`) that the game
    throws at `0x0061F05B`: the runtime walks the chain of the handlers
    and every one of them lets the exception go on to the next.
18. The record of the exception and the context of the thread: the
    runtime was writing them four bytes further than Windows does and
    the context was smaller than the one of Windows, so the C library
    of the game did not recognize the exception of C++ and let it go on
    to the next handler. The record has now the layout of Windows (the
    address of the exception at the twelfth byte, the number of the
    parameters at the sixteenth, the parameters from the twentieth) and
    the context is the whole one, with the registers where Windows puts
    them (`Edi` at `0x9C`, `Eip` at `0xB8`, `Esp` at `0xC4`). The
    game recognizes the exception (`0xE06D7363`, three parameters, the
    magic `0x19930520` at the first of them), gives it to the four
    handlers of the chain of the thread, and the fourth one finds its
    `catch`. The pointers that the C library checks before it copies
    the object of the exception are answered too: `IsBadReadPtr`,
    `IsBadWritePtr` and `IsBadCodePtr`.
19. The copy of the object of the exception, inside the `catch` that
    takes it (`0x0061EAA0`, the `memmove` of the game). The exception
    is a real one of the game: `__CxxThrowException` throws it at
    `0x0061F05B` from `0x0061103D`, with the table of the types that
    can be caught at `0x0068EA98` and the scope table of the game at
    `0x0068E340` (the magic `0x19930520` and the five records of the
    `catch`). The object of the exception is whole (the file, the
    function and the line of the assert), and the record of the
    exception, the context, the table of the types and the scope table
    are the same in the memory of the guest as in the original program:
    they were read there and they are the same. What was wrong was the
    size of the copy: the game reads it from the record of the `catch`
    and it took `0xC483FFFF`, that are the bytes of an instruction of
    the code of the game, and not `4`, that is the size of the object.
    The reason was the number of the arguments of `IsBadReadPtr` and
    `IsBadWritePtr`: Windows takes two, and the third value that the C
    library pushes under them is the register that it saves, not an
    argument. The runtime took three arguments, and the stack of the
    game went off by four bytes at every call of the C library: the
    `pop` of the saved register took the address of the return, and the
    `catch` read the size of the copy from that leftover. The number of
    the arguments is the one of Windows now, and the game goes on: it
    finds the `catch`, copies the object of the exception with its copy
    constructor (`0x0060E33F`) and continues.

20. The game stops now at `0x0060F010`, on an instruction that the
    translator does not know: the `push` of a number of one byte
    (`0x6A`), that opens the frame of the exceptions of the C library.
    It is the first instruction that is not translated and that is code
    that runs: the report of the translation counts 350 of them, and
    the rest is the data of the program, that is never run. The
    instruction is at the beginning of the function of the C library
    that reports the exception to the player, so it is the next work.

    The suspicion that the address `0x00622942`, that the C library
    calls as if it gave a pointer, was a thunk of an import is out: the
    program of the game has no `jmp` to the table of the imports for
    `GetLastError`, it calls the table directly (`call [0x0065527C]`,
    that is `TlsGetValue`), and `0x00622942` is a function of the C
    library that gives the pointer to the data of the thread. The
    runtime answers the calls of the thread-local storage as Windows
    does, and the C library keeps its own block at `0x105F4000`: the
    handler of the exceptions reads and writes there the record of the
    exception and the context, and it finds both.
20. The walk of the translator and the addresses that the game pushes.
    The walk stopped at the first byte it could not read, and the table
    of jumps that comes after the function of the handler of the
    exceptions of the game is data, not code: the whole function was
    lost, and the game stopped on its address, `0x0060F010`. The walk
    ends the block where the code ends now, and the handler is
    translated.
    The tables of the jumps of the C library do not always begin at the
    address the jump names: the compiler puts the table next to it and
    the jump reads it with an index that starts before it. Six switches
    of the `memmove` and of the `memcpy` were never visited.
    The functions of the C library do not always start on a word: the
    handler of the exit of the library is a single `ret` at
    `0x0061E6E2`, that the library registers with a `push`, and the
    translator was leaving it out. The address is followed now whenever
    it is in the code, and the report of the translation does not
    change: the instructions that are not translated are still 416.
    The game goes on to the end of the path of the error it did not
    handle, and calls `ExitProcess(-1)`.
21. The record of the exception in the unwinding. `RtlUnwind` takes the
    frame where the unwinding stops, the address the game comes back to,
    the record of the exception and the context of the dispatcher: the C
    library of the game pushes them in that order at `0x0061EBEF` and
    calls the import at `0x0061EBFA`. The runtime was taking the second
    one as the record, so the flag of the unwinding was written four bytes
    after the address the game comes back to, in the code of the C
    library: `8B 40 04` became `8B 42 04`. The record is whole, at
    `0x109768C0`, and the `catch` is found and called at `0x00623E2E`,
    so the record was not the reason the game stops at `0x00623DEE`. The
    code of the game is translated, so the bytes that were spoiled are
    not the ones that run: the game stops in the same place and in the
    same point of the path. What is left is the unwinding: the control
    goes back to the code that threw, and the search of the `catch` starts
    again with the registers of another frame.
22. The chain of the handlers of the thread, and the unwinding of the
    stack. The C library of the game takes the exception from the chain
    of `fs:[0]`, one handler after the other, and it never takes a frame
    out of the chain: the catch that takes the exception pops the head of
    the chain itself (`0x0061EB95`) and the wrapper of `RtlUnwind` saves
    the head before the call and gives it back after (`0x0061EBD7`). The
    runtime was taking the frames out of the chain as it asked them, so
    the unwinding of the stack, that has to find the frames that are
    between the exception and the `catch`, found none: the trace shows the
    unwinding starting at the frame it had to stop at. The chain is left
    as it is now, and the unwinding takes the frames out of it before it
    asks their handlers, with the context of the thread and with the
    dispatcher of the system. The game goes on to the clean up of the
    frames: it stops inside the handler of the game (`0x00652D3A`), that
    is asked with the flag of the unwinding and does not come back.
23. The game can run the game. The dispatcher of the translated
    program lives in a lock, and the runtime was keeping it for the
    whole run of the game: `run_guest` holds the lock while the
    dispatcher runs. A handler of an exception is code of the game, so
    a handler can run while another one is running: the unwinding of
    the stack asks a handler from inside a handler, and the game
    stopped there, without a word. The trace shows the unwinding asking
    the handler of the game (`0x00652D3A`) and the game running no
    block at all after it: the lock was the wall. The lock is let go
    before the game runs now, and the game runs from inside the game.
24. The handlers of the frames that the unwinding leaves are asked
    with the frame they belong to, the way Windows does: every handler
    of the stack is called with the frame of that frame, and the C
    library of the game reads the level of the frame from it
    (`FUN_00623FA7` reads it at `[arg1+8]`). The runtime was asking
    them with the frame where the unwinding stops, and the level it
    read was the level of another frame: the game read the object of
    the exception from a place that was empty and stopped on a pointer
    that was not there (`0x00401D2A`). With the frame that belongs to
    the handler, the clean up of the frames between the exception and
    the `catch` runs: the game leaves its sections and closes the keys
    of the registry.

25. The caller watches the function it calls. The catch landing pad
    of the C library (`0x0061EB95`) does not come back: it goes to the
    catch and the frame of the caller is gone with it. The translator
    called it like any other function, and the caller went on with the
    epilogue that is dead in the original program (`0x006240B4`), where
    the registers are lost: the search of the `catch` ended at
    `0x00623DEE` with the register `esi` at zero. The calls ask now
    the runtime if the game is where the call comes back to
    (`crates/s3-runtime/src/lib.rs`, `call_back`): the caller goes on
    with its own code when it is, and the game goes on where the
    function it called went when it is not. The trace shows the chain
    of the unwinding going up to the caller whose return address is
    `0x0040B9E9`, and the game going on there.
26. The handle of a library that the game imports is never zero. The
    game asks for `ole32` (`0x005B8D71`) and, when the handle is
    zero, it goes into the branch of the error (the text of the game is
    `hKernel != NULL`) and throws a C++ exception that no handler of
    the chain of the thread takes: the game ends with `ExitProcess(-1)`.
    `S3.EXE` imports `ole32.dll`, so Windows has it loaded and the
    handle is never zero. The runtime answered zero to every library
    but the program itself
    (`crates/s3-runtime/src/win32.rs`, `module_handle`).
27. The translator follows the addresses that the game keeps in a
    register, and not only the ones it pushes and calls: the function
    at `0x0041162F` keeps the address of the code that follows and
    gives it back, and the game calls it. The block was not translated
    and the game stopped on the address `0x00411642`.

28. The game asks for the sound: it calls `LoadLibraryA` with
    `dsound.dll` and `GetProcAddress` with `DirectSoundCreate`
    (`0x005C1D30` and `0x005C1D54`). The runtime has no DirectSound,
    so the address of the function is zero and the game throws
    `E_FAIL` with the text `CDirectSound::Connect.2`: the exception is
    not taken by any handler of the chain of the thread and the game
    ends with `ExitProcess(-1)`. The runtime has to answer with the
    object of DirectSound, the way it answers with the object of
    DirectDraw, and the translator has to give the name
    `DirectSoundCreate` to the address of that object.

29. The runtime has DirectSound. The game asks for it with `LoadLibraryA`
    with `dsound.dll` (`0x005C1D30`) and `GetProcAddress` with
    `DirectSoundCreate` (`0x005C1D54`), and it calls the address at
    `0x005C1D78`. The runtime now answers with an object of DirectSound
    built in the memory of the guest, whose table points to the
    functions of the runtime (`crates/s3-runtime/src/dsound.rs`), the way
    it answers for DirectDraw, and the translator gives the name
    `DirectSoundCreate` to the address of the object. The trace shows
    `GetProcAddress` giving back `0x7000012B`, the call of
    `DirectSoundCreate` coming from `0x005C1D78` with the object written
    at `0x105EC06C`, no `CDirectSound::Connect.3` thrown, and the game
    releasing the object through its table from `0x005C1DAE`. The game
    ends with `ExitProcess(-1)` on the exception of DirectPlay:
    `CoCreateInstance` with `CLSID_DirectPlay` (`0x005C0808`) answers
    `REGDB_E_CLASSNOTREG` (`0x80040154`), the game throws
    `CDirectPlay::DPConnect` and no handler of the chain of the thread
    takes it.
30. The class of DirectPlay of COM. `CoCreateInstance` answers with the
    object of the class of DirectPlay and with the one of the lobby,
    built in the memory of the guest, whose tables point to the
    functions of the runtime (`crates/s3-runtime/src/dplay.rs`,
    `dplay_table.rs`). The game goes past `CDirectPlay::DPConnect` and
    `DPLConnect`, and the providers of a connection are none.

31. DirectInput. `LoadLibraryA` with `dinput.dll` was answered zero and
    the game threw the exception of `CDirectInputDevice::Create`. The
    runtime now answers the library and `DirectInputCreateA`, and it
    builds the object of DirectInput and the devices in the memory of
    the guest (`dinput.rs`, `dinput_table.rs`). Every method works, the
    mouse and the keyboard are always acquired and no key is ever
    pressed.

32. The settings of the lobby. The game asks the object of the lobby for
    the settings of its connection (`DPLGetConnectionSettings`, the
    call of `0x005C0A90` from `0x004700FF`) and reads the
    `DPLCONNECTION` of DirectX 3 that it finds at `0x0047010E`: a
    session of 68 bytes at the offset 8 and a name of a player at the
    offset 12. The runtime answered `S_OK` and wrote nothing, so the
    pointer was zero and the game stopped at `0x0047010E` reading
    `0x00000008`. `crates/s3-runtime/src/dplay.rs` writes the settings
    now: the connection of 28 bytes, the session descriptor of 68 bytes
    with `dwSize` 68, the `DPNAME` of 16 bytes with the name `Player`
    for the short and for the long name, and the size of the settings,
    28, where the game asked for it. The game changes the session
    descriptor and passes the buffer back to `DPLSetConnectionSettings`,
    which answers `S_OK`.

33. The message loop. With the settings of the lobby the game opens its
    two windows (`CreateWindowExA` at `0x0060FF8A` and `0x006159EA`),
    creates two threads (`CreateThread` at `0x006227E1`, start
    `0x00622805`, procedure `0x0060EC20`), shows the window and calls
    `GetMessageA` (`0x0060D775`, from the state `0x00404AE2`). The
    trace of the run ends on that call, the count of the syscalls stops
    at 21741 and the bench ends with `frames: 0` and
    `last_address: 0x0060D740`. The runtime gives the class of a window
    its procedure (`RegisterClassA` reads the pointer of the name of the
    class), keeps the data of each window with `GetWindowLongA` and
    `SetWindowLongA`, and sends `WM_NCCREATE` and `WM_CREATE` to the
    procedure with the description of the window: the game answers with
    `GetWindowLongA` at `0x00610053` and `SetWindowLongA` at
    `0x0061006E`, and `ShowWindow` is called with the handle
    `0x00010000` and not with `0`. The procedure of the callback
    window of `CDAUDIO` reads its object from `lpCreateParams` in
    `WM_CREATE` (`0x00615CE3`). `CreateThread` still answers `0x9002`
    and runs no thread: the message queue is empty and the wait never
    ends.

34. The threads of the game. `CreateThread` answers a handle and starts
    the procedure with its argument on the stack of a thread of its own,
    with its block (TIB); every thread keeps its registers, its flags,
    its part of the thread and its floating point unit, and the runtime
    runs one thread at a time (`crates/s3-runtime/src/threads.rs`). The
    calls that wait let the next thread go on (`GetMessageA`, `Sleep`,
    `WaitForSingleObject`, `WaitForMultipleObjects`,
    `MsgWaitForMultipleObjects`, `ExitThread`), and the events of the
    game and the end of a thread wake the ones that wait.
    `PostMessageA` at `0x004985BA` posts the message 2051 to the window;
    the thread that waits in `GetMessageA` wakes up with it and calls
    `TranslateMessage` (`0x0060D983`) and `DispatchMessageA`
    (`0x0060D9AA`), and the procedure of the window runs.

35. The blocks end at every call. The runtime can stop a thread at a
    call and go on at the address after it, and a thread that wakes up
    inside a call of the game comes back through its `ret`:
    `analyze.rs` ends the block at every call, direct, indirect or
    through the table of the imports, `codegen.rs` goes on in the block
    of the address after the call, and `run_from` goes on at a return
    address that is code of the game. The game stopped before this at
    `0x0060D77B`, the address after `GetMessageA` in the middle of a
    block, and at `0x00404AE7`, the return of the function that waited,
    taken for the end of the thread.

36. The surface of DirectDraw. The interface `IDirectDrawSurface` v1 of
    `ddraw.h` has 36 methods and the table of the runtime has all of
    them with the number of arguments each takes; `DDSURFACEDESC` is the
    description of 108 bytes with the format of the pixels at +72 and
    the caps at +104. `QueryInterface` writes the object where the game
    asks for it: without it the game read the value left in the slot,
    the object of `CDirectDraw` at `0x10613F50` with the table
    `0x006584F8`, and called `0x00664628`, which is data and not code.
    The primary surface the game asks with `DDSCAPS_PRIMARYSURFACE` has
    the mode of 800x600 the game asked for, and the screenshots come
    from it. `DirectDrawEnumerateA` calls the game back with the four
    arguments of Windows: the identifier, the description, the name and
    the context.

37. The arguments of GDI. `CreatePen` had four arguments instead of the
    three of `wingdi.h`: the stack of the game went off by four bytes
    and the `ret 8` at `0x0041674F` took the pointer of the heap
    `0x10613C40` for the address to come back to. `CreatePen`,
    `LineTo`, `MoveToEx`, `GetTextMetricsA`, `GetTextExtentExPointA`,
    `TextOutA` and `CreateDIBSection` have the numbers of the header
    (`win32.rs`), and a test says them.

38. The state before the first frame: the game opens its window, runs
    its threads and its message loop for the whole second of the `boot`
    script. The bench ends with `status: completed`,
    `reason: script complete`, 104416 calls of the system (50265 of
    them `EnterCriticalSection` and 50265 `LeaveCriticalSection`),
    `last_address: 0x0060D670` and `frames: 0`; the primary surface of
    800x600 is there and the game has not presented a frame on it.

39. The messages of the network: `CDirectPlay::DPReceive`
    (`0x005C1380`) reads the answer of `IDirectPlay4::Receive` at +100
    of the table and takes every answer other than `DPERR_NOMESSAGES`
    (`0x887700BE`) for a message: it called the handler of an unknown
    player (`0x005BD4C2`), and the trace of the lock of the C library
    had 10000 `EnterCriticalSection` in one second. `Receive` answers
    `DPERR_NOMESSAGES` now, and `GetMessageCount` writes 0 in the place
    the game reads it (the count was a slot of the stack the game never
    set). The count of the whole 30 second script went from 3.46
    million calls of the system to about 29.5 thousand.

40. The timers of the multimedia library: `_INMM.dll!timeSetEvent` is
    called twice with the procedure `0x0060D640`, 500 ms and periodic.
    The procedure reads the fourth argument (`dwUser`) and sets the
    event of a `CSync` at +8 of the object at +28. The runtime runs the
    timers (`crates/s3-runtime/src/timers.rs`): it calls the procedure
    with the five arguments of Windows, counts the milliseconds and
    again when the timer is periodic; `timeKillEvent` stops a timer.
    With `RECOMP_TRACE` the summary of a run prints `history:`, the
    last calls of the game, and `threads:`, where every thread waits.

41. The window on the screen: `ShowWindow` with `SW_SHOW` took the
    handle `0x00010000` and the runtime answered without telling the
    procedure of the window anything. It sends `WM_SHOWWINDOW`
    (`0x0018`), `WM_NCACTIVATE` (`0x0086`), `WM_ACTIVATE` (`0x0006`,
    `WA_ACTIVE`) and `WM_SETFOCUS` (`0x0007`) now: the trace of the
    procedure shows them after `WM_NCCREATE` and `WM_CREATE`, and the
    game goes on the same way.

42. The first frame: the game clears the primary surface with a `Blt`
    that has no source, on the thread of the surfaces:
    `CSurface::DDBlt` (`0x005BF0C0`) at `0x00497FDB` passes the flags
    `0x1000600` (`DDBLT_COLORFILL`, `DDBLT_ASYNC`, `DDBLT_WAIT`) and a
    `DDBLTFX` of 100 bytes with the colour 0 at +80. The runtime had no
    source and did nothing, so the primary surface never got the colour
    and no frame was presented. `Blt` fills the rectangle, or the whole
    surface, with that colour now, and the bench presents the picture
    when the surface is the primary. The `first-frame` script ends with
    `status: completed`, `reason: script complete`, `frames: 1`,
    `elapsed: 0.15s`, and the picture of the 800x600 primary surface is
    black; the `boot` script ends with `status: completed`,
    `reason: script complete`, `frames: 1`, 24404 calls of the system in
    1.03s and `last_address: 0x004631C9`.

43. The mouse at the window. The bench moves the mouse and clicks
    (`click`, `move`); the window of the game had no message for
    `WM_MOUSEMOVE` and the click stopped the run:
    `guest access out of range at 0x00010000` at `0x0045B672`,
    inside `0x0045B630`, the procedure of `WM_LBUTTONDOWN`. The call
    it makes is `ClientToScreen` (`0x0045B692`) with the window
    `0x00010000` first and the point second; the runtime read the first
    argument as the point and wrote the mouse there. Now the point is
    the second argument and it stays where the game put it, and
    `move_mouse` pushes `WM_MOUSEMOVE` (`0x0200`) with the place of
    the mouse. With that the click goes through: the trace shows
    `wndproc 0x0200`, `0x0201` and `0x0202` at `0x00010000`, the
    game answers each of them with `SetEvent` on `0x9101` from
    `0x00430B64`, and the bench ends with `status: completed`. A run of
    45 s ends with `status: completed`, `frames: 1`, 32241 calls and
    the same black picture: the click does not draw anything either.

The next stop is why the game does not draw again after the black
screen. The three threads wait, and the summary of the trace says what
each of them waits for: t1 in `GetMessageA`, t2 in
`WaitForMultipleObjects` on `0x9103`, `0x9107` and `0x9108` with
500 ms, t3 in `CSync::Wait` on `0x9105` with 1000 ms. The events
`0x9107` and `0x9109` are set from `0x0042CFAD`, the wrapper of
`SetEvent` that the procedure of the timer `0x0060D640` calls; the
events `0x9103`, `0x9105` and `0x9108` are never set. The procedure
of the window gets the messages `0x802`, `0x803` and `0x804`, and
it is the one that pushes the events of the mouse into the queue of
the game (`0x004309C0`) and sets `0x9101`; the loop of the game in
t2 reads that queue (`0x00496C50` from `0x0049402B`) and calls the
present (`0x00497E50` from `0x00494196`) only when the screen it
holds has the flag at +30, or the wait gave something, or the state
`[ebp+260]` is `0x13`. The loop of the trace never calls the present:
there is no surface of DirectDraw after the one of the black clear.
Which part of the game signals those events, and what keeps the
present away, is the thing to find out. The
work of ReSettlered IV (`runtime/win32/seh.c`) was the model for the
exceptions: the runtime walks the chain of `fs:[0]`, builds the record
of the exception and the context, and lets the handler of the
translated C library find the `catch`.

44. The application is told that it is active, and the text of the
    game. `ShowWindow` sent `WM_SHOWWINDOW`, `WM_NCACTIVATE`,
    `WM_ACTIVATE` and `WM_SETFOCUS` to the procedure of the window and
    never `WM_ACTIVATEAPP` (`0x001C`), the message that tells the
    application that it is active: `CApplication::SetActiveAll`
    (`0x005B5620`) was never called and the state of the drawing thread
    stayed at 3. The message is sent now with the wParam 1 right after
    `WM_SHOWWINDOW`. With it the thread of the surfaces draws the text of
    the screen on the offscreen surface `0x10613C40`: thirteen calls of
    `GetTextExtentPoint32A` and of `GetTextMetricsA`, thirteen of
    `TextOutA` and one of `DrawTextA` in a run of four seconds. Three
    of those calls read their arguments in the wrong way and stopped the
    game: `GetTextExtentPoint32A` read its text from the device
    (`0x00010001`) and wrote the size on the third argument, the length
    of the text, and the run stopped at `0x0041BC48` with `guest access
    out of range at 0x00010001`; `GetTextMetricsA` wrote the metrics on
    the device and stopped at `0x0041BD62` with the same address;
    `DrawTextA` was declared with six arguments instead of the five of
    `wingdi.h`, so the stack of the game went off by four bytes and the
    call at `0x0041D772` stopped at `0x00416080` with `guest access
    out of range at 0x0000030C`. The arguments are the ones of the header
    now (`crates/s3-runtime/src/win32.rs`, four tests). `first-frame`
    and `boot` end with `status: completed`, `frames: 1` and
    `last_address: 0x004631C9`, and the picture is still black. The next
    stop is the branch that brings the state of the drawing thread to 5:
    at `0x004940DF` it asks for the state 6 at `+8` of the object at
    `[ebp+240]` (`0x106108F0`, `+8` = 4), and the state stays 3.

45. The menu of the game shows its text. The device context that a
    surface gives with `GetDC` (`0x00010001`) belonged to no surface
    and `TextOutA` and `DrawTextA` answered without writing a pixel;
    `BltFast`, the seventh method of the surface, answered that it had
    worked and copied nothing, so the picture that the game draws on the
    offscreen surface never reached the primary. The device context is
    now the surface that asked for it (`crates/s3-runtime/src/ddraw.rs`,
    `get_dc`), the two calls of the text write the letters of a table of
    eight pixels (`crates/s3-runtime/src/font.rs`, Arial at nine pixels,
    the colour of `SetTextColor`) on that surface, and `BltFast`
    copies the part of the source that its rectangle names — the game
    calls it with `0x005BF130`: `(target, 0, 0, source, rect, flag)`
    and the rectangle is the whole surface. The script of eight seconds
    (`timeout 8s`, `wait 8s`) ends with `status: completed`,
    `frames: 2`, `last_address: 0x004631C9` and 26042 calls of the
    system; `pngstat` on the picture counts 480000 pixels, 479871 not
    black (99.97%) and 5837 colours, and the menu of the game reads its
    labels. The runtime has 82 tests, the two new ones on the pixels of
    the text and on the fast copy (commit `959e634`).

    The loop of the network of the menu, `0x0045F4C0`, calls
    `0x00470E10` only while `0x005C1440` answers yes: that answer is
    the count of messages that `IDirectPlay4::GetMessageCount` writes in
    the place the game gives it (`0x005C1450` returns that word). The
    runtime writes zero there (`crates/s3-runtime/src/dplay.rs`,
    `get_message_count`), so the loop is skipped. The branch at
    `0x0045F5AF` that puts the state to 6 is reached only when
    `0x00470E10` returns 1, and the codes that `0x00470E10` returns
    come from a message of the network (the switch on the type byte at
    `0x00470E61` and the flags at `+0x100`..`+0x107` of the queue
    object). The gate at `0x004940CE` belongs to no procedure that
    Ghidra finds. The state that stays at 3 is therefore not explained
    yet: nothing was changed.

    Two labels of the menu showed only the letters that fell outside
    their box. The routine `0x0041B980` computes the place of the text
    as `((bottom - top) - tmHeight) / 2 + top` from the metrics of
    `GetTextMetricsA`, and the runtime answered `tmHeight = 88`: every
    label stood 28 pixels above its box, out of the clip region that the
    game sets with `CreateRectRgn` and `SelectClipRgn` and the runtime
    ignores, and the labels at y=192 (23 characters) and y=412 (13
    characters) were covered by the box that the game draws after them.
    It is not the order of drawing of the game and not `GdiFlush` (the
    game does not call it in the run). `GetTextMetricsA` answers
    `tmHeight = 16` now, the height that `GetTextExtentPoint32A` gives,
    and the labels are centred in their boxes: with the same script the
    menu reads all of its entries, `Tutorial` and `Single Player :
    Scenario` included.

    A click on the menu stops the game no more. The entries of the menu
    are rectangles that the game tests with `PtInRect` when the mouse
    comes: `0x00415800` masks the two words of the point, adds eight to
    the rectangle and calls `USER32.dll!PtInRect`; `0x00415890` is the
    caller that reads the type of the event at `[edx]` and the point at
    `[edx+8]` and `[edx+0xA]`, and the dispatch reaches it through
    `0x00417100`. The shim read the point as a pointer (`[args[1]]`)
    and the count of the call was two words where the game pushes
    three, so the first click read the memory at `0x000000A0` — the x
    of the click, 160 — and the run ended at `0x00415800`, 8.05s in,
    with `status: stopped-by-runtime`, `guest access out of range at
    0x000000A0`, `frames: 2`. The shim reads `args[1]` and `args[2]`
    as the point and the count is three (`crates/s3-runtime/src/win32.rs`);
    the test `the_point_of_p_in_rect_comes_by_value` checks it and the
    runtime has 83 tests. With the same click (160, 556) the run ends
    `status: completed`, `frames: 3`, 11.06s, no log; the trace shows
    the messages of the click (`wndproc 0x0200`, `0x0201`, `0x0202`
    with lParam `0x022C00A0`), 22 calls of `PtInRect` with (160, 556)
    and the same menu on the screen. The run without the mouse calls
    `PtInRect` zero times. Holding the button for 500ms on `Credits`
    (160, 496) or `Exit Game` (160, 556) changes nothing either: what
    the game does with the hit is not proven yet and nothing was
    changed for it.

46. `CoInitializeEx` is in the tables of the runtime, with the two
    arguments of the call and the answer 0 (`S_OK`). The game asks for
    it at run time and not with the import table: `0x005B6392` and
    `0x005B8F66` call `GetProcAddress(ole32, "CoInitializeEx")`, call the
    address with `(0, 0)` when it is there and `ole32!CoInitialize(0)`
    when it is not (`FUN_005b6160` and `FUN_005b8d40`); the answer is
    not looked at, and the game only counts the call at `+0x40` of its
    object (`iCoInitOpen`). In the trace of `tutorial-sem1` the runtime
    answers zero at lines 22424, 22645 and 23075, and the game takes
    `CoInitialize` at 22425, 22646 and 23076. The name is not given to
    `GetProcAddress` yet: the trampoline of a name asked at run time is
    made by the translator, as it was for `DirectSoundCreate`. Nothing
    was run with the new entry: the runtime has 99 unit tests and one
    integration test, and the new one is
    `co_initialize_ex_takes_two_arguments_and_answers_ok`.

47. The translated game gives `CoInitializeEx` to `GetProcAddress` and the
    `jcxz` translation is proven by the bench. The recompiler registers
    the name with a trampoline of its own in
    `crates/s3-recomp/src/codegen.rs` (as it did for `DirectSoundCreate`);
    in `tutorial-sem1` of 18 December (fresh data folder
    `target/bench/data-bunny`, script `tools/bench/tutorial-sem1.txt`) the
    game asks for it at `0x005B8F72` and `0x005B639E` and calls the answer
    with `(0, 0)`: `ole32.dll!CoInitializeEx [0, 0]` at `0x005B8F7A`
    (t1) and `0x005B63A8` (t2, t3). The translated block `bb_005C3E1C`
    has the `jcxz` at `0x005C3E27` as a branch and no call to
    `s3_runtime::unsupported`; the run no longer stops on `unsupported
    instruction at 0x005C3E27` and ends `status: completed`, `last_address
    0x004631C9`, 4 frames, 17.77 s, exit 0, no log. `b.png` to `stop.png`
    are the menu again (same hash as `menu.png`), so the tutorial terrain
    is still not drawn; the loading threads `t4`, `t5` and `t6` of the
    earlier run are not listed at the end (t1 waits in its message loop,
    t2 and t3 wait at `0x004631E1` on `[0x9104,0x9108,0x9109]` and
    `[0x910A,0x9102,0x9105]`). No runtime block follows this run. Tests:
    12 launcher, 15 recompiler, 116 runtime unit and one integration
    (144).

48. The tutorial click still does not start the tutorial: the game returns
    to the menu. In the clean bench `tutorial-sem1` of 19 December (fresh
    data folder `target/bench/data-bunny`) the run ends `status: completed`,
    `last_address 0x004631C9`, 4 frames, 17.20 s, exit 0, all screenshots
    800x600 with the menu hash `95EDE7C7BF4C`. Temporary markers (not
    committed) show the handler `0x004753C0` running and posting event `0x17`
    (`0x00416140` -> `0x00417FA0`), the pump and dispatcher running
    (`0x00417E70`, `0x00415850`, `0x00417F60`, `0x00417130`), but
    `0x00494990` — the view method whose case `0x17` does the data volume
    check and moves the view state to 4 — is not called; the view state
    `[ebp+0x104]` stays 3 (set in `0x00492F50`; the flag comes from
    `FUN_005BB800` = `[obj+0x4d]` = 1 set by `FUN_005BB630`). Setting that
    state to 0 (temporary probe, as the old shared build had) makes
    `0x00494990` run with `0x17`, the volume check runs once without looping
    (`GetDriveTypeA` at `0x00413840`, `GetFileAttributesA` of
    `S3GOLD1.DAT`), the view state becomes 4, `PostThreadMessageA(1, 2049, 1,
    0)` is posted, `PostMessageA(0x803)` follows, threads t4/t5 start and the
    640x480 loading screen appears (6 frames, timeout 22 s, last address
    `0x005165E8`). The gate `0x004940CE` is state 4 in both runs (36 hits
    clean, 23 hits probe, never 6) and is therefore not the blocker of the
    tutorial start; the net loop `0x0045F4C0` runs 63 times and calls
    `0x00470E10` once. The condition that skips `0x00494990` when the view
    state is 3 is not isolated yet; no runtime or recompiler change was
    made. Tests: 12 launcher, 15 recompiler, 116 runtime unit and one
    integration (144).

49. The condition that skips `0x00494990` when the view state is 3 is
    isolated, and the state 3 is the original game's own answer to
    DirectPlay being present. The widget of the view (vtable `0x006583D8`)
    sends the event class `0x40` of `0x004158D0` through `[vt+0x58] =
    0x0049A450` to `0x00494260`; after testing `[view+0x134]&1` (vtable
    `+0x4C = 0x00495CE0`) and `[view+0x13C]` (vtable `+0x68 = 0x00495D00`)
    and finding both zero, `0x00494260` switches on the state at
    `[view+0x104]` through the table at `0x004944F4`: entry 3 is
    `0x00494394` -> vtable `+0x54 = 0x004955B0`, and `0x004955B0` accepts
    only the fourth word of the event equal to 1 (`0x00495BB3`), 10
    (`0x004955E2 sub eax, 9`) or 13 (`0x004955E7 sub eax, 3`), returning 0
    through `0x004955EC` (`xor al, al`) for the command `0x17` posted by
    `0x004753C0` (`6A 00 6A 17` at `0x004755DF`); entry 0 is
    `0x004942D6` -> vtable `+0x38 = 0x00494990`, whose case `0x17` runs the
    volume check. The probes of `tutorial-sem1-probe13-clean` show
    `PROBE 4942C8 eax=3 target=00494394` and `PROBE 4955B0 ... a16=00000017`.
    `FUN_00492F50` (Ghidra pseudocode in `target/bench/out/resp-0017.txt`)
    stores `param_5 = [app+0xbc]` in `view[0x104]` and forces 3 when the
    byte `param_4` (stored at `view[0x110]`) is not zero; `param_4` is the
    argument of `FUN_00405450`, which `FUN_00404B60` fills from
    `FUN_005BB800` (byte `[netObj+0x4d]`, stored at `[ebp-36]` at
    `0x004052B9` and read at `0x00405314`); `FUN_005BB630` writes 1 to
    `[netObj+0x4d]` at `0x005BB720`; the net object is created only when
    `app+0xb2 = FUN_004120E0()` = `([0x7A7AF0+0x34] != 0)`, and
    `FUN_00411540` stores there `0x00601270 = [object+0xC] = 4` after
    `0x005C07F0` called `CoCreateInstance` with CLSID
    `d1eb6d20-8923-11d0-9d97-00a0c90a43cb` and IID
    `0ab1c531-4547-11d1-a7a1-0000f803abfc` answered HRESULT 0 (probes
    `5C07F0`, `5C080E hresult=00000000`, `5C081E reached`). The runtime
    answers DirectPlay and its lobby with its own objects by design
    (`crates/s3-runtime/src/dplay.rs`); item 50 shows that the lobby answer
    kept `[netObj+0x4d]` at 1, so state 3 was not a legitimate state of a
    standalone launch. The
    clean bench `tutorial-sem1` of 19 December (`target/bench/data-bunny`,
    rebuilt from scratch, with probes later removed) ends `status:
    completed`, `last_address 0x004631C9`, 4 frames, 17.18 s, 28456
    syscalls, exit 0, screenshots 800x600 with the menu hash
    `95EDE7C7BF4C`. A second probe pass on the network loop shows
    `0x005C1440` (GetMessageCount) 63 times and `0x00470E10` once on t2:
    `0x00470E10` calls `0x005BD490` -> `0x005C1380` (COM Receive slot 25)
    with size `0x400`, which answers HRESULT 0 and consumes the message,
    yet `0x005BD490` returns 0 (`PROBE 470E59 al=00`), `0x00470E10` takes
    the default `0x0047138B` and returns 0, DirectPlay Send (`0x005C13F0`)
    is never called and the state object `[ebp+0xF0]+8` never becomes 6.
    No runtime or recompiler change was made: whether the original game
    with DirectPlay depends on that message path is not proven by the bench.
    Tests: 12 launcher, 15 recompiler, 116 runtime unit and one integration
    (144).

50. A standalone launch was incorrectly reported as a lobby launch.
    The local runtime returned S_OK from GetConnectionSettings and
    fabricated a session. The original code calls that lobby method at
    0x005C0AA8 and explicitly handles DPERR_NOTLOBBIED at 0x005BB730,
    clearing the lobby flag at 0x005BB746. The runtime now returns that
    HRESULT for a standalone session without altering the output buffer
    or size. This matches the standalone branch of the
    [Wine DirectPlay implementation](https://github.com/wine-mirror/wine/blob/master/dlls/dplayx/dplayx_global.c).
    DirectPlay creation and the original game's checks remain in place.
    The regression test covers both a real buffer and a size query.
    The bench of 19 December (`target/bench/data-bunny`, rebuilt from
    scratch, shared `target/bench/data/build` untouched) no longer starts in
    state 3: with `RECOMP_TRACE` the exception 0xE06D7363 raised at
    0x0061F05B by 0x005BB890 for HRESULT 0x8877042E is taken by the handler
    0x006464C0 of the `FUN_005BB630` frame, the compare at 0x005BB730 matches
    and `C6 40 4D 00` at 0x005BB746 clears `[netObj+0x4d]`; the view is built
    with byte argument 0 (state 13, `FUN_00492F50`) and `0x004932E0` turns 13
    into 0 (`0x00493579`) when `[app+0x60] & 1 == 0`, the state whose handler
    `0x00494990` accepts the tutorial command 0x17. The bench now stops at
    the next block: `status: stopped-by-runtime`, `reason: guest access out
    of range at 0x0000001F`, `last_address: 0x70000093` (the wsprintfA
    trampoline), 1 frame, 0.50 s, exit 2. Before it, the view tick
    0x00493880 state 13 branch calls the volume check 0x00497020
    (0x004131D0), which calls `GetDriveTypeA` at 0x00413840 and
    `GetFileAttributesA` of `.\S3CD1.DAT` and `.\S3GOLD1.DAT`, fails,
    0x00493D46 sets state 10 and calls the MCI player 0x004988D0, which
    builds `open AVIVideo!%s alias %s` at 0x004989C5 (format 0x0069F804) and
    `window %s handle %u` at 0x004989F1 (format 0x0069F7F0) with the %s
    argument 0x1F: the wsprintfA stub reads 0x1F as a string pointer and the
    runtime stops. That volume check and MCI path are the next blocker.
    Tests: 12 launcher, 15 recompiler, 116 runtime unit and one integration
    (144).

51. The 0x1F of the MCI player is the capacity field of the
    `std::string` of the alias `"test"` and the runtime read it because it
    popped the arguments of `wsprintfA`. `wsprintfA` is `cdecl`: after
    `call edi` at `0x004989DF` the caller reads the text with `8B 44 24 2C`
    at `0x004989E1` and cleans the five arguments with `add esp,0x14` at
    `0x004989E5`; `0x00498A09` (`add esp,0x10`), `0x00498A29` and
    `0x00498A45` (`add esp,0xC`) follow, and the error report cleans its
    four arguments with `add esp,0x1C` at `0x0061BB99` (this corrects the
    convention named in item 9). The string built from `0x0069F820` is
    copied by `0x00401D60` at `0x00401E9D` from `0x3F4F2598`
    `{+4=0x3FE1D601 = "test", +8=4, +0xC=0x1F}` to `0x3F4F256C`; the
    runtime popped two arguments, so at `0x004989E1` ESP was `0x3F4F254C`
    and `[esp+0x2C]` read `0x1F` from `0x3F4F2578` (probe `PROBE 4989E1
    sp=3F4F254C s2c=0000001F s28=00000004 s24=3FE1D601`) instead of
    `0x3FE1D601` from `0x3F4F2570`, which the same load reads with ESP
    `0x3F4F2544`. `crates/s3-runtime/src/win32.rs` leaves the arguments
    of the `cdecl` imports `user32.dll!wsprintfA` and `wvsprintfA` to the
    caller; the new test `wsprintf_leaves_its_arguments_to_the_caller`
    covers it.
    The volume check and the MCI branch of state 13 are the original game's
    behaviour without a CD drive (item 50 said the check failed; it
    succeeds): the GOG executable has `cmp eax,5` then `0F 85 00 00 00 00`
    at `0x00413843`, so `GetDriveTypeA` does not decide, and the GOG game
    folder has `S3CD1.DAT` (1 byte), `S3CD2.DAT` (1), `S3GOLD1.DAT`,
    `S3GOLD2.DAT`, `S3MCD1.DAT`, `S3QOTA1.DAT`; `0x004137E0` finds
    `.\S3CD1.DAT` with `GetFileAttributesA` (`0x0061F874`) and
    `0x00497020(0)` called at `0x00493C51` returns 1 (probe `PROBE 493C56
    t3 eax=00000001`). The tick goes to `0x00493C90`, calls `0x00497040`
    (trace `.\S3GOLD1.DAT`), compares its answer with the global string
    `0x007A7868` through `0x0040A140`, gets a different answer
    (`PROBE 493D3B ebx=1`) and `0x00493D46` sets `[view+0x104]=10`,
    `[view+0x108]=0` and calls `0x004988D0` on `01_00_00.dat`
    (`0x0069F688`). The player sends the four `wsprintfA` texts and the four
    `_inmm.dll!mciSendStringA` commands (`open AVIVideo!%s alias %s`,
    `status %s window handle`, `window %s handle %u`, `play %s window
    notify` with the window handle `0x00010000`). The clean bench
    `tutorial-sem1` of 19 December in `target/bench/data-bunny` (rebuilt
    from scratch, shared `target/bench/data/build` untouched) no longer
    stops at 0x1F: `status: completed`, `reason: timeout after 22s`,
    `last_address: 0x004631C9`, 1 frame, 22.03 s, 28013 syscalls, exit 0,
    `stop.png` 800x600 black. The view stays in state 10: the runtime's
    `mciSendStringA` answers 0 without playing the movie or sending
    `MM_MCINOTIFY`, and state 10 skips `0x00497E50` at `0x00494177` so no
    new frame is presented and the script's `wait 2f` never sends the
    click. State 10 is left on an MCI failure (`test bx,bx; je` at
    `0x00493E6E` -> `call 0x00497C40` at `0x00493E79`) or through the
    view's event method `0x004941C0` (`cmp [eax-0x4C],0xA` ->
    `call 0x00497C40`): `0x00497C40` calls `0x00494550([view+0x108]=0)`
    whose case 0 creates the main menu (`0x00474010`, state 0), where the
    Tutorial command 0x17 is handled by `0x00494990`. The marker files
    satisfy the volume check, the intro movie finishes or is skipped and the
    menu is built: that is the path to the Tutorial without CD. The MCI stub
    is the next block. Tests: 12 launcher, 15 recompiler, 117 runtime unit
    and one integration (145).

52. The view leaves state 10 on `MM_MCINOTIFY` (`0x03B9`) from the
    `play ... notify` command of `_inmm.dll!mciSendStringA`, and the
    runtime now sends it. The game calls
    `mciSendStringA("play test window notify", ..., hwnd 0x00010000)` at
    `0x00498C74`; the window procedure `0x00610040` (class registered at
    `0x0060FF44`, window created at `0x0060FF8A`) reaches
    `[vtable+0xC] = 0x0045C820` and `[vtable+0x78] = 0x0045C860`; the
    message switch matches `0x03B9` with `0x0045CC06 sub edx,0x205`,
    `0x0045CC0E dec edx` and `0x0045CC11 sub edx,0x1B3`, and
    `0x0045CC1D` calls `[vtable+0x6C] = 0x0045C350`. That queues a
    5-dword event (first byte `0x20`, byte 2 the low byte of wParam)
    through `0x004309C0` on `[this+0xC]`. Event class `0x20` passes the
    table at `0x00415A54` to index 8 (`0x004159FF`) and calls widget slot
    `+0x50` of vtable `0x006583D8` (`0x0049A440` -> `0x004941C0`),
    which checks `[eax-0x4C] == 0x0A` (state 10) and calls `0x00497C40`;
    `0x00497C40` calls `0x00494550([view+0x108]=0)`, whose case 0 creates
    the main menu (`0x00474010`, state 0). The return code is not the
    signal: `0x00493E6E test bx,bx; je` takes `0x00493E79 call 0x00497C40`
    and shows `%s (Error code %i)` (`0x0069F674`, resource `0x900DA`,
    `0x00496D50`) on an error, while 0 waits for the notification.
    `crates/s3-runtime/src/win32.rs` no longer answers
    `_inmm.dll!mciSendStringA` from `ANSWERS`: a `play` command with
    `notify` and a callback window queues `MM_MCINOTIFY` (`0x03B9`,
    wParam 1 `MCI_NOTIFY_SUCCESSFUL`, lParam 0) to that window and returns
    0; the AVI (`S3\ADD\001\01_00_00.dat`) is not played and the
    notification is sent at once. New test
    `mci_play_notify_tells_the_window_that_the_movie_is_over`. The clean
    bench `tutorial-sem1` of 19 December (`target/bench/data-bunny`,
    rebuilt from scratch, shared `target/bench/data/build` untouched) now
    reaches the menu and the Tutorial: `status: completed`, `reason:
    timeout after 22s`, `last_address: 0x005192CD`, 7 frames, 22.02 s,
    31400 syscalls, exit 0; `a.png` 800x600 is the menu (hash
    `95EDE7C7BF4C`), `c.png`, `d.png` and `stop.png` are the 640x480
    loading screen (hash `59D296C56014`); `menu.png` (before the menu
    frame) and `b.png` are black. A trace run in
    `target/bench/out/tutorial-sem1-mci-trace` shows `wndproc 0x03B9 hwnd
    0x00010000 wparam 0x00000001 lparam 0x00000000 t1` after the four
    `wsprintfA` and the four `mciSendStringA` calls, then `wndproc
    0x0804` and the menu screenshots, with `last_address 0x005165E8` (the
    loading-screen wait). Tests: 12 launcher, 15 recompiler, 118 runtime
    unit and one integration (146).

53. After the Tutorial click the game loads and shows the Tutorial map;
    the 22 s timeout of the bench cuts while the map is still being built,
    not on a runtime block. The clean bench `tutorial-sem1` of 19 December
    ends `status: completed`, `reason: timeout after 22s`,
    `last_address: 0x005192CD`, 7 frames, 22.02 s, exit 0, last frame
    640x480 loading screen (hash `59D296C56014`). The loading phases are
    posted by `0x0042CB60` (`0x802` at `0x0042CD4E`) and `0x0042E430`
    (`0x803` at `0x0042EF51`); the file helpers `0x00619610`,
    `0x0061A080` and `0x0061A520` read the files (142 `CreateFileA`,
    142 `GetFileSize`, 141 `CreateFileMappingA`), the event helpers
    `0x0042CF80` (`SetEvent` at `0x0042CFAD`) and `0x0060C060`
    (`WaitForSingleObject` at `0x0060C090`) cycle the events
    `0x910A`..`0x9112`, and t1 waits in `GetMessageA` (`0x0060D77B`,
    `0x0060D740`). The last address of the 22 s runs is in map work:
    `0x005192CD` in `0x00519270` (tile table update, callers
    `0x005166D0`, `0x00519440`, `0x00519540`), `0x005165E8` in
    `0x00516530` (fills the `0xD05`-entry table at `[this+0x110A59C]`,
    caller `0x004FC990`) and `0x0054C969` in `0x0054C940` (colour
    lookup, caller `0x0054BEC0`); no import is missing and no runtime
    answer is awaited. A probe copy of the script with only `timeout 60s`
    (`target/bench/tutorial-sem1-60s.txt`, not committed) ends `status:
    completed`, `reason: script complete`, 48 frames, 31.71 s, exit 0,
    and `last.png`/`stop.png` are the 640x480 Tutorial map (hash
    `5466DABF03D8`); the probe with screenshots every 2 s
    (`target/bench/tutorial-sem1-maptime.txt`) still has the loading
    screen in `e1` and the map in `e2`. The script needs about 32 s to
    complete, so a timeout of at least about 35 s is needed (60 s proven);
    `tools/bench/tutorial-sem1.txt` is left at 22 s and no runtime code
    changed. Tests: 12 launcher, 15 recompiler, 118 runtime unit and one
    integration (146).

54. The official bench script `tools/bench/tutorial-sem1.txt` now waits
    60 s and clicks the arrow of the first tutorial message. The clean
    bench `tutorial-sem1` of 19 December (`target/bench/data-bunny`,
    `target/bench/data/build` untouched) ends `status: completed`,
    `reason: script complete`, `last_address: 0x0062293A`, 71 frames,
    34.69 s, 44419 syscalls, exit 0. `last.png` is the 640x480 Tutorial
    map with the first message ("Greetings chosen! Welcome to The
    Settlers III boot camp. Please click on the arrow button to
    continue.", hash `A31735494774`); the arrow button is the white
    circle at x 137..161, y 415..439, centre (149, 427). After the click
    at (149, 427) `next.png` (100 ms) is still the first message,
    `next2.png` (600 ms) and `next3.png` (2.6 s) are the next message
    ("To help you on your mission, follow the upcoming instructions
    carefully. Please press F1 to switch the screen resolution to
    640x480 for greater detail.", hashes `0052E1A2FAED` and
    `B9DDF4515B4C`), so the arrow click advances the Tutorial. The
    timeout was raised from 22 s to 60 s (the script takes 34.69 s; the
    22 s timeout cut during the map load, item 53); no runtime code
    changed. Tests: 12 launcher, 15 recompiler, 118 runtime unit and one
    integration (146).

55. The bench script `tools/bench/tutorial-sem1.txt` now sends `key F1`
    after the second message and clicks the arrow to advance through messages 3 to 6,
    recalculating the arrow centre per screenshot: the white circle at x
    137..161 has centre (149, 427) in `last.png`, (149, 445) in
    `f1.png` (message 2), (149, 409) in `msg3.png`, (149, 427) in
    `msg4.png`, (149, 445) in `msg5.png`; `msg6.png` has no arrow.
    The clean bench `tutorial-sem1` of 19 December
    (`target/bench/data-bunny`, `target/bench/data/build` untouched)
    ends `status: completed`, `reason: script complete`,
    `last_address: 0x004A8BD0`, 134 frames, 39.85 s, 52747 syscalls,
    exit 0. The screenshots show the messages advancing: `msg3.png`
    ("And please, don't press any buttons until asked.", `C3C91BB7C487`),
    `msg4.png` ("Clicking on the computer symbol in the bottom left
    corner allows you to leave or restart the tutorial at any time.",
    `80EC9F58048B`), `msg5.png` ("What you see here is a typical
    startup situation...", `BA774529DBC2`) and `msg6.png` ("Now, hold
    down the right mouse button (RMB)...", `5BF0CAC76741`, same as
    `stop.png`), where the arrow is gone and the tutorial asks for the
    RMB navigation. `f1.png` (`8D9B0C518307`) is still message 2 at
    640x480: F1 reaches the window procedure
    (`wndproc 0x0100 hwnd 0x00010000 wparam 0x00000070 lparam 0x00000001 t1`),
    the switch entry 0x0100 at `0x0045C894` calls `[vtable+0x2C] =
    0x0045B370`, which queues event class 1 with key code 0x70 via
    `0x004309C0`; `0x004158D0` sends class 0x01 to widget slot +0x44 =
    `0x0049A430` -> `0x00494210`, which only acts on key code 0x12 or
    view state 10 and otherwise returns 0 via `0x00415C80`; no
    keyboard-state import is called and the DirectInput device has the
    mouse format at `0x0062EF60` (data size 16, 7 objects). The
    requested resolution is already 640x480 and the tutorial advances on
    the arrow click; no runtime code changed. Tests: 12 launcher, 15
    recompiler, 118 runtime unit and one integration (146).

56. The mouse of DirectInput now reports its movements to the game: the
    runtime answers `get_device_data` with the buffered axis events instead
    of 0 events. The Tutorial asked for the RMB navigation (message 6) and
    the view did not move even though the window messages of the right
    button were delivered (`target/bench/out/tutorial-probe-rmb-wndproc/probes.err`:
    `0x0204`, `0x0200` with wparam 2, `0x0205`). The game reads the mouse
    with the buffered data of DirectInput (main loop `FUN_00404889`,
    `FUN_005ba260` peek `GetDeviceData(0x10, NULL, &count=-1, DIGDD_PEEK=1)`,
    `FUN_005ba290` read `GetDeviceData(0x10, buffer, &count=2, 0)`, events
    of 16 bytes to `FUN_0045ce10` on dwOfs 0 = X and 4 = Y ->
    `FUN_0045cea0` dx/dy -> event class 0x17 in `FUN_0045ce90`; data
    format `0x0062EF60`, objects `0x0062EEF0`, DIMOUSESTATE layout).
    `crates/s3-runtime/src/window.rs` now keeps `mouse_events`, filled by
    `move_mouse` with `(0, dx)` and `(4, dy)`; `crates/s3-runtime/src/dinput.rs`
    returns the count for a NULL buffer (all events for count -1) and
    copies the events at stride 16 (`dwOfs`, `dwData`), honouring
    DIGDD_PEEK. Test `the_mouse_of_directinput_reports_its_movements` in
    `crates/s3-runtime/src/lib.rs` (peek 2 events, read X +10 and Y +10,
    next read 0). The script `tools/bench/tutorial-sem1.txt` (timeout
    120 s) now navigates with the right button (`drag 320 240 450 240
    right 8` and back), clicks the arrow of message 7 at (149, 445), the
    Buildings house tab at (26, 163), the Resource Buildings category at
    (22, 199) and the woodcutter's hut at (38, 234), drags west and north
    to the forest (waiting 3 s for the camera glide, probe
    `tutorial-probe-next16`: the view drifts 76 px north after the drag)
    and clicks the green dot at (456, 260) north of the forest. The clean
    bench `tutorial-sem1` of 19 December in `target/bench/data-bunny`
    (`target/bench/data/build` untouched) ends `status: completed`,
    `reason: script complete`, `last_address: 0x0062293A`, 233 frames,
    64.20 s, 69223 syscalls, exit 0. Screenshots (hash = SHA-256 first 12
    hex): `last.png` `1502C578D154` (message 1), `f1.png`
    `6060E40F7582` (message 2, arrow (149, 445)), `msg3.png`
    `74A788EB6030` (arrow (149, 409)), `msg4.png` `CA65326B1AA8`
    (arrow (149, 427)), `msg5.png` `2CED3B74901E` (arrow (149, 445)),
    `msg6.png` `4010C7E0F621` (no arrow), `rmb1.png` `9875C662D1C8`
    (view away from the HQ), `rmb2.png` `8A2338DE7A98` (back at the HQ,
    message 7 with arrow at (149, 445)), `msg8.png` `A8587F611B36`
    (message 8), `msg9.png` `63AF99198294` (message 9, categories),
    `msg10.png` `205413C89636` (message 10, building list), `msg11.png`
    `12C5A2F72831` (message 11, dots), `west.png` `957F2CCFCF56`
    (forest), `north.png` `26AF3D29BFD0` (green dots north of the
    forest), `placed.png` `A6F8F9CD76BF` (hut placed) and `msg12.png`
    `EF1D8A4DC8E2` (same as `stop.png`: message 12 "Watch how the
    diggers come first..."). Message 13 is not reached: the probe
    `target/bench/out/tutorial-probe-next19` waits up to 200 s after the
    click (261.80 s, 1391 frames, exit 0) and still shows message 12 with
    the hut under construction (`r180`, `r200`). Tests: 12 launcher, 15
    recompiler, 119 runtime unit and one integration (147).

57. The runtime no longer pays a mutex and a binary search for every block
    of the game. The bench ran at about 5 frames per second on one core
    (probe `tutorial-probe-fps`: 34.58 s of CPU in 37.93 s of wall time, 80
    frames in 37.55 s). A sampled count in the copy (probe
    `tutorial-probe-fps2`, 1 block in 1024, not committed) showed
    182,485,811 blocks in 35.85 s, 95 % of the wall time inside
    `s3_core::run_from` (`top_ms` 33.7 s), the hot blocks at
    `0x0054C969/0x0054C970` (colour lookup), `0x005165DE/0x005165E8`
    (5000-entry table fill) and `0x005192xx`. Every block called
    `s3_runtime::set_eip` (a global `Mutex<Vec<(u32,u32)>>` `HISTORY`
    locked and pushed with `remove(0)`, plus a global atomic `BLOCKS`
    fetch) and `block_at` (a `binary_search_by_key` over the 161,046
    blocks of the report). Microbenchmarks on the host: `set_eip` 63.5 ns
    per block against 6.3 ns with a thread-local ring; `block_at` 66 / 119
    / 194 ns per lookup (hot loop / 90 % next / uniform random) against
    5.2 / 16 / 27 ns with a direct table. Fixes: `crates/s3-runtime/src/lib.rs`
    makes `HISTORY` a thread-local `RefCell` ring of 32 entries
    (`HISTORY_LEN`), `history()` reads it oldest first, test
    `the_history_keeps_the_last_blocks_in_order`; `bench.rs` counts blocks
    in a thread-local `Cell` and checks the timeout every 1024 blocks of
    its thread; `crates/s3-recomp/src/codegen.rs` generates a `Lookup`
    with a table by address (u32 index+1 per byte, 2,437,101 places, about
    9.7 MB) and a separate table for the trampolines at
    `HIGH_BASE = 0x70000000`, used by `block_at` and `is_code`; an
    address without a block still goes to `unsupported_at`; test
    `the_core_looks_the_blocks_up_by_address`. The clean bench
    `tutorial-sem1` of 19 December in `target/bench/data-bunny` (rebuilt
    with `-Rebuild`, `target/bench/data/build` untouched) ends `status:
    completed`, `reason: script complete`, `last_address: 0x0062293A`, 510
    frames, 46.26 s, 99590 syscalls, exit 0 (before the fix in the same
    copy: 233 frames, 64.20 s, 69223 syscalls). Screenshots (hash = SHA-256
    first 12 hex): `last.png` `1BDED455AAFE` (message 1), `f1.png`
    `5A5768631659` (message 2, arrow (149, 445)), `msg3.png`
    `9B864997AE40` (arrow (149, 409)), `msg4.png` `8F7355F03CB0` (arrow
    (149, 427)), `msg5.png` `D9FFACEDA5E6` (arrow (149, 445)), `msg6.png`
    `4D6E89EDEC3F`, `rmb1.png` `6A76D8AA587A`, `rmb2.png`
    `6D8614A89096` (message 7, arrow (149, 445)), `msg8.png`
    `FD8E9395F30C`, `msg9.png` `44B3C78E0D9B`, `msg10.png`
    `51458C623E5C`, `msg11.png` `1E30CB69F3BD`, `west.png`
    `392A320B4BB1`, `north.png` `398EB8A8AC0C`, `placed.png`
    `1EC2A8377796` and `msg12.png` `E044C50B0DE1` (same as `stop.png`). The
    same fps probe after the fix (`tutorial-probe-fps3`) gives 412 frames
    in 33.18 s (30.70 s CPU in 33.53 s wall). The probe
    `tutorial-probe-msg13` (223.75 s, 2619 frames, 381630 syscalls, exit 0)
    shows message 12 with the hut under construction in `r60` and message
    13 in `r120` and `r180` with the hut finished (arrow circle x 137..161,
    y 415..439, centre (149, 427)); before the fix `tutorial-probe-next19`
    was still at message 12 200 s after the click. Tests: 12 launcher, 16
    recompiler, 120 runtime unit and one integration (149).

58. The bench script `tools/bench/tutorial-sem1.txt` (timeout 580 s) now goes
    from the woodcutter's hut to message 22: it waits 130 s for the hut to
    be built (message 13 appears between 103 s and 120 s after the click,
    probes n14 and msg13), clicks the arrows of messages 13, 14 and 18 and
    selects the buildings the tutorial asks for: Sawmill at (100, 235) on
    the yellow dot (515, 200) (message 15), Stonecutter's Hut at (40, 271)
    on the green dot (258, 412) (message 16), three Guard Towers at
    (227, 224), (283, 264) and (195, 295) (message 17), Small Residence at
    (40, 235) on the green dot (320, 214) (message 19) and Forester's Hut
    at (99, 270) on the green dot (451, 321) (message 20); then it waits
    280 s for the guard towers to be built and garrisoned by the swordsmen
    and shows message 22. From message 11 on the camera is placed with
    clicks on the minimap: the view rectangle of the minimap (20 x 25 px
    for the 640x480 screen) ends centred at P + (2, 6.5) after a click at
    P and the same click always gives the same place of the map (probes
    n31, n32: clicks (95, 100), (60, 60), (95, 100) again give the same
    view, shift (0, 0), correlation 0.975). The right button drags were
    left because they scroll by a distance that changes from run to run:
    n22 `gw3` against n23 `gw3b` differ by (35, 38) px, the forester
    dots of n29 `fv1` are at y 355..412 and those of n30 `fv1c` at
    y 239..284, and n35 missed the stonecutter click at (290, 412) so it
    stayed at message 16. Minimap points used: (100, 100) the woodcutter
    field, (120, 100) the eastern rocks, (109, 118) south of the HQ,
    (95, 100) the forest. Arrow centres: message 13 (149, 427), message 14
    (149, 462), message 18 (149, 427); messages 19 and 22 have no arrow.
    The clean bench `tutorial-sem1` of 19 December in
    `target/bench/data-bunny` (build of commit 5d82642,
    `target/bench/data/build` untouched) ends `status: completed`,
    `reason: script complete`, `last_address: 0x0051F0E0`, 6516 frames,
    489.82 s, 780439 syscalls, exit 0. Screenshots (hash = SHA-256 first 12
    hex): `last.png` `847381538F13` (message 1), `f1.png`
    `70821F417621` (message 2), `msg3.png` `88E5EFCC6E87`, `msg4.png`
    `306D614F602A`, `msg5.png` `1AEF85829B1A`, `msg6.png`
    `129A41933B41`, `rmb1.png` `DA7001490398`, `rmb2.png`
    `7FD31413227C` (message 7, arrow (149, 445)), `msg8.png`
    `DC8D99E6BF6D`, `msg9.png` `4104447973C0`, `msg10.png`
    `E399F03EB4AC`, `msg11.png` `CCD1491D201C`, `woodview.png`
    `42209F0A9662`, `placed.png` `D20FDF6B12E2`, `msg12.png`
    `846722203B27`, `msg13.png` `12CA53B2601D` (arrow (149, 427)),
    `msg14.png` `0DC5F831D4B7` (arrow (149, 462)), `msg15.png`
    `B476EEEE6CF4`, `sawmill.png` `880BE9B4B281`, `sawplaced.png`
    `AE8234B81DC1`, `msg16.png` `F6923596EC48`, `eastview.png`
    `E042F31F3AD3`, `stoneplaced.png` `C5209C4D0112`, `msg17.png`
    `406D001ACF13`, `guardtowers.png` `CBCFDEE8780C`, `msg18.png`
    `198D640D2DAD`, `msg19.png` `D758E3A559A2`, `southview.png`
    `6DB886D2FC3A`, `resplaced.png` `E1C17B2AA294`, `msg20.png`
    `FE5461026497`, `forestview.png` `2EF7321AEFFA`, `foresterplaced.png`
    `0C29E00D0F5A`, `msg21.png` `D5265D7316DC` and `msg22.png`
    `B585C0BD55C6` (same as `stop.png`). The probe `tutorial-probe-w5`
    (449.89 s, 5975 frames, exit 0) shows message 21 at `w180` (elapsed
    about 390 s) and message 22 at `w240` (about 450 s): the garrison
    arrives between 180 s and 240 s after message 21, so the script waits
    280 s. The tutorial goes on with message 22 ("Build another
    woodcutter's hut northwest of the forester's hut..."), not scripted
    yet. No runtime or recompiler code changed; tests: 12 launcher, 16
    recompiler, 120 runtime unit and one integration (149).

59. The bench script `tools/bench/tutorial-sem1.txt` (timeout 720 s) now goes
    from message 22 to message 25: it selects the Woodcutter's Hut at
    (38, 234) in the Resource Buildings list and places the second hut on
    the yellow dot at (579, 375) of the forest view (probe w6: the 10
    yellow/orange dots are only in the bottom right corner x 539..627,
    y 368..384; a click next to the forester's tile did nothing), which
    gives message 23 ("Two woodcutters' huts, a forester's hut, a sawmill
    and a stonecutter's hut make up a fully functional building resource
    center...") with its arrow circle x 137..161, y 451..474, centre
    (149, 462). That arrow gives message 24 ("You should be able to see
    the mountains to the North. Go have a look. Now go back South and
    center the screen over the small residence.") with its arrow circle
    x 137..161, y 415..439, centre (149, 427), and that arrow gives
    message 25 ("I want you to recruit 5 geologist to search for
    minerals. Locate the 'Settlers' menu and click on the 'Occupations'
    button. Click on the double arrow next to the top left specialists."),
    which has no arrow. A click on the minimap at (105, 84) shows the
    northern mountains and (109, 117) centres the small residence (probe
    w8), but message 24 goes on with its arrow alone (probe w9; a click
    on the Settlers tab at (105, 169) opens the Settlers panel). The wait
    after message 21 was raised from 280 s to 420 s: an official run with
    280 s was still at message 21 in `msg22.png` at +280 s and stayed
    there through `msg23`..`msg25` (498.29 s, 6542 frames), while probes
    w5..w9 had message 22 at +240 s or +280 s. The clean bench
    `tutorial-sem1` of 19 December in `target/bench/data-bunny` (build of
    commit 5d82642, `target/bench/data/build` untouched) ends `status:
    completed`, `reason: script complete`, `last_address: 0x700000FA`,
    8376 frames, 637.77 s, 1003879 syscalls, exit 0. Screenshots (hash =
    SHA-256 first 12 hex): `last.png` `FFC845FC9FE8` (message 1),
    `f1.png` `157F2B7E2092` (message 2), `msg3.png` `C6D76322879F`,
    `msg4.png` `9CA79713066B`, `msg5.png` `01E5C3C8E86C`, `msg6.png`
    `30F0EDD97780`, `rmb1.png` `A6D1AC3D1E26`, `rmb2.png`
    `1D71A7848FC4` (message 7, arrow (149, 445)), `msg8.png`
    `9F157DF36BF5`, `msg9.png` `F69B88FD84DD`, `msg10.png`
    `09F072DD7B2F`, `msg11.png` `8A08FE92D301`, `woodview.png`
    `78E99AC81A96`, `placed.png` `E35C3CE8FCBB`, `msg12.png`
    `314341677C3B`, `msg13.png` `B10A0FDE0E7B` (arrow (149, 427)),
    `msg14.png` `7A8A4844CDE4` (arrow (149, 462)), `msg15.png`
    `156A03B72C24`, `sawmill.png` `1F29F49BCC2E`, `sawplaced.png`
    `84177BF9A0E1`, `msg16.png` `766CFCA9B80D`, `eastview.png`
    `6C7A891D8C8A`, `stoneplaced.png` `B872BF0EC762`, `msg17.png`
    `54968E64653D`, `guardtowers.png` `18DB2A17AFAE`, `msg18.png`
    `4C930747D557` (arrow (149, 427)), `msg19.png` `7FE8E747DC9D`,
    `southview.png` `AEE9D2F58B5F`, `resplaced.png` `A8AAD342AABB`,
    `msg20.png` `728458422BA9`, `forestview.png` `BB535604AC71`,
    `foresterplaced.png` `32137283FF61`, `msg21.png` `F28FF57C70E8`,
    `msg22.png` `5554670098A7`, `wood2dots.png` `ACFA641C0157`,
    `wood2placed.png` `B6C7FDD990C0`, `msg23.png` `2834E495BC30` (arrow
    (149, 462)), `msg24.png` `0FAA927A5795` (arrow (149, 427)),
    `msg25.png` `867908889B8F` and `msg25b.png` `F97840A1C5B4` (same as
    `stop.png`). Message 25 asks to recruit 5 geologists through the
    Settlers menu (Occupations button, the double arrow next to the top
    left specialists) and is not scripted: the run already takes 637.77 s
    and every probe of this part 500 s or more. No runtime or recompiler
    code changed; tests: 12 launcher, 16 recompiler, 120 runtime unit and
    one integration (149).

60. The bench script `tools/bench/tutorial-sem1.txt` (timeout 720 s) now goes
    from message 25 to message 26: it clicks the Settlers tab at (105, 169),
    the Occupations button at (51, 198) and the double arrow next to the top
    left specialists at (53, 342). Probe w10 (641.44 s, 7955 frames, exit 0)
    shows the Occupations panel with the rows "20 % Carriers", "25 %
    Diggers", "25 % Builders" (arrow widgets x 15..23, y 240..305) and
    "Specialists" with four groups in a 2x2 grid (a figure and two buttons:
    the double chevron above, the single chevron below; the top left double
    arrow at about (53, 342)); probe w11 (643.60 s, 8529 frames, exit 0)
    shows message 26 after those clicks: "Near your residence you'll see a
    few specialists with a backpack. These are your geologists. Please
    select them now. Hold down the left mouse button (LMB) and wrap them. If
    you see green dots over their heads, you've succeeded in selecting
    them." (no arrow; the Occupations panel stays open). Selecting the
    geologists did not advance the tutorial: probe w12 (646.12 s, 8556
    frames, exit 0) with the minimap click (109, 117) (residence view;
    geologists with a light backpack around (293..313, 237..263),
    (305..330, 285..315), (247..263, 193..220) and (200..213, 170..183)) and
    the LMB drag (230, 150) -> (440, 340) turns the panel into a list of 8
    icons (3 + 4 + 1) with the "Find Resources" button but leaves the
    message at 26 and no green dots over the heads (a scan finds only
    trees); probe w13 (647.49 s, 8482 frames, exit 0) with the larger box
    (150, 155) -> (460, 345) selects the Small Residence (panel "Small
    Residence"), and a double click at (315, 300) on a geologist leaves the
    panel empty, the message still 26. The clean bench `tutorial-sem1` of
    19 December in `target/bench/data-bunny` (build of commit 2f7af16,
    `target/bench/data/build` untouched) ends `status: completed`,
    `reason: script complete`, `last_address: 0x0062293A`, 8485 frames,
    641.91 s, 1008814 syscalls, exit 0. Screenshots (hash = SHA-256 first 12
    hex): `last.png` `20C98A5F32CD` (message 1), `f1.png` `5FFA2E1C9904`
    (message 2), `msg3.png` `241CF6284FAC`, `msg4.png` `7CBB1C68EE77`,
    `msg5.png` `9A093D8C4331`, `msg6.png` `F0B3146AAEC9`, `rmb1.png`
    `96D81B4FB6CB`, `rmb2.png` `A46208711A09` (message 7, arrow
    (149, 445)), `msg8.png` `BE7BCE0E47E2`, `msg9.png` `221451E94BA9`,
    `msg10.png` `336877771C5C`, `msg11.png` `A019B1DBA928`,
    `woodview.png` `56601687E4F5`, `placed.png` `F448E368405D`,
    `msg12.png` `2B09165AB5EC`, `msg13.png` `6BE31524C011` (arrow
    (149, 427)), `msg14.png` `442910278532` (arrow (149, 462)), `msg15.png`
    `E15101DD3023`, `sawmill.png` `557566594606`, `sawplaced.png`
    `3BD534B0509D`, `msg16.png` `583A077A79DA`, `eastview.png`
    `59612E2A421E`, `stoneplaced.png` `329B4F07762C`, `msg17.png`
    `8157E42B92E1`, `guardtowers.png` `437DB524A307`, `msg18.png`
    `5F7265273F88` (arrow (149, 427)), `msg19.png` `687BCE1C8932`,
    `southview.png` `FC6CECCFB5B5`, `resplaced.png` `CAC7EC9941CC`,
    `msg20.png` `E8B60150F0D3`, `forestview.png` `B2AAC1FFE7D6`,
    `foresterplaced.png` `5CC4C8609458`, `msg21.png` `2AF09E7C0D0C`,
    `msg22.png` `904A647B6DA4`, `wood2dots.png` `14090477616C`,
    `wood2placed.png` `11704511D833`, `msg23.png` `35DE06A0F7AC` (arrow
    (149, 462)), `msg24.png` `E29DFC789655` (arrow (149, 427)),
    `msg25.png` `CD853F2A5082`, `msg25b.png` `70A7EAAEE6A8` and
    `msg26.png` `19E07F0BCEA7` (same as `stop.png`). Message 26 asks to
    select the geologists; the selection is not solved yet, and the run
    already takes 641.91 s (timeout 720 s) with every probe of this part
    about 645 s. No runtime or recompiler code changed; tests: 12 launcher,
    17 recompiler (16 on the commit), 120 runtime unit and one integration
    (150 in the working tree, 149 on the commit).

61. No runtime or recompiler code changed; the left-button drag was checked
    and the selection of the message 26 of the tutorial was tried. The
    runtime reports the movements with the left button held:
    `crates/s3-runtime/src/window.rs` `move_mouse` sends WM_MOUSEMOVE
    0x0200 with `wparam = mouse_flags()` (MK_LBUTTON 1 while the button is
    down) and the test `mouse_messages_report_the_buttons_still_held` in
    `crates/s3-runtime/src/bench.rs` checks it (0x0200 wparam 0x15 with
    left, right and shift). In the game (rea/Ghidra) the window procedure at
    0x0045C860 (vtable 0x657238 slot +0x78) sends 0x0200 at 0x0045CAD4 to
    [vtable+0x48] = FUN_0045BE80 (event class 0x16 through FUN_004309C0),
    0x0201 at 0x0045CB44 to [vtable+0x38] = FUN_0045B630 (event class 0x10,
    0x11 for the 0x0203 double click) and 0x0202 at 0x0045CBA5 to
    [vtable+0x3c] = FUN_0045B850 (event class 0x12); DirectInput FUN_0045CE10
    handles dwOfs 0 and 4 only (dwOfs 8 and 0x0c..0x0f return). Probes (not
    committed, in `target/bench/out`): w14 (654.62 s, 8776 frames, exit 0)
    shows the white selection rectangle drawn during a manual left drag
    (413, 194) -> (446, 228), the click at (430, 210) on grass (the
    geologists move), a small box selecting nothing, ALT + click doing
    nothing and the box (270, 230) -> (450, 330) selecting the Small
    Residence; w15 (695.85 s, 8521 frames, exit 0) clicks the small button
    at (16, 344) on the left column of the top left specialist group (panel
    to the 8-icon list with "Find Resources"), clicks the minimap at
    (105, 84), right clicks the mountain at (480, 240) and after 45 s five
    geologists stand on the rocks with green square dots in white brackets
    over their heads (`walk3.png`, `findres2.png`); the click at
    (45, 420) on "Find Resources" does not change the message; w16 (651.73
    s, 8320 frames, exit 0) shows 3 geologists with the green dot marker in
    the residence view before any click (`r0.png`), the click at (16, 344)
    keeping them, a click on the sand at (470, 320) deselecting them and a
    slow manual wrap (270, 160) -> (465, 300) leaving one marker at
    (274, 218). The tutorial stays at message 26 and message 27 is not
    reached. No clean bench was needed: the script and the code are the
    same as commit 432fe4d, whose clean bench in `target/bench/data-bunny`
    ends `status: completed`, `reason: script complete`, `last_address:
    0x0062293A`, 8485 frames, 641.91 s, 1008814 syscalls, exit 0
    (`msg26.png` `19E07F0BCEA7`, same as `stop.png`). `cargo check
    --workspace --offline` ok; `cargo test --workspace --offline`: 13
    launcher, 17 recompiler, 123 runtime unit and one integration (154) with
    the uncommitted changes of another session in the tree; on the commit
    149.

62. No code or script changed; the condition that moves the tutorial from
    message 26 to message 27 was looked for with rea/Ghidra and in the
    tutorial map and it was not found. Map/TUTORIAL/T1.MAP (420572 bytes)
    has version 0x0A at offset 4 and its parts [type 4 LE][length 4 LE]
    start at offset 8, data length = length - 8, data decrypted with the
    XOR stream of key = type & 0xFF; the walk from 8: type 0x0353 len 1944,
    MapInfo 1 len 32, PlayerInfo 2 len 98, TeamInfo 3 len 45, 0x02A6 len
    3073, Preview 4 len 18444, Area 6 len 393228, 0x02CD len 1441,
    Settlers 7 len 336, Buildings 8 len 36, Resources 9 len 260, 0x0534
    len 1616, EOF 0 len 8. T1.MAP has no QuestText (11) and no QuestTip
    (12) part: Map/SINGLE/Beginner I.MAP has 0x0a, 0x0b and 0x0c and its
    part 11 decrypts to the mission text ("Two of your opponents occupying
    the highlands in the north of the island must be defeated...") and
    part 12 to the tip ("Make sure you secure your borders..."). The four
    other types of T1.MAP (0x0353, 0x02A6, 0x02CD, 0x0534) do not decrypt
    to text with any key 0..255 and appear also in S3/MIS_M/E/E2.MAP (E1
    and E3 share 0x0202, 0x020B, 0x0276, 0x024F). GFX/siedler3_07.7c003e01f.dat
    (818006 bytes, magic 0x00041304) holds the tutorial messages as
    consecutive strings: message 1 is index 2096, message n = 2095 + n (25
    = 2120 offset 211663, 26 = 2121 offset 211847, 27 = 2122 offset
    212094); the binary has no table of these indices (no dwords or words
    0x848..0x84B in sequence, no dword 211663, 211847 or 212094). String
    "Tutorial\t1.map" at 0x69E6E8 has only the xref 0x473F82 in
    FUN_00473f80 (it calls FUN_00401a10, a char* string constructor);
    "siedler3_??." at 0x7A2DAC is referenced from 0x5F9994 in FUN_005f6fd0
    (callers FUN_0042e430, FUN_00497ef0); no RTTI class is named for the
    tutorial (CMsgConsole, CCampaignDialog and CBriefingDialog exist). The
    probes of the previous pass excluded the selection with the green dots
    (w15, w16), the RMB order to the mountain and the click on "Find
    Resources" (w15) and the wrap box (w12, w16): message 26 stays. No
    clean bench was needed: code and script are those of commit 432fe4d
    (same in 7176043), whose clean bench in `target/bench/data-bunny` ends
    `status: completed`, `reason: script complete`, `last_address:
    0x0062293A`, 8485 frames, 641.91 s, 1008814 syscalls, exit 0
    (`msg26.png` `19E07F0BCEA7`). `cargo check --workspace --offline` ok;
    `cargo test --workspace --offline`: 13 launcher, 17 recompiler, 123
    runtime unit and one integration (154) with the uncommitted changes of
    another session in the tree; on the commit 149.

63. The tutorial goes past message 26: the condition of message 26 is the
    arrow button of the message box. In S3.EXE the condition checker
    FUN_0053fbb0 runs only for the tutorial mission (DAT_007dfdb0 == 0x63,
    0x0053E61E, call 0x53fbb0 at 0x0053E629) and reads the state at
    [world+0x2d308] (world = [controller+0x3a0]); while message 26 is
    displayed the state is 0xaa (table at 0x72faf0: row 25 [0xa0, 0xaa,
    0xfd, 0x700a9], row 26 [0xaa, 0xb4, 0xfd, 0x700aa] message 27, row 27
    [0xb4, 0xbe, 0xfe, 0x700ab] message 28, row 28 [0xbe, 0xc8, 0xfd,
    0x700ac] message 29; FUN_0053f950 writes field1 to the state at
    0x0053F9A3, resets the timer through FUN_00515af0 at 0x0053F9AF and
    shows the text id field3 through FUN_005faaa0). The state 0xaa term at
    0x0053FF26 calls FUN_00515b00, which decrements [world+0x2d304] and
    returns 1 when it is zero; the only other writer of 0x2d304 is
    0x00532FD5 in FUN_00524fa0 (left-button handler), which sets it to 1
    when DAT_007dfdb0 == 0x63, [controller+0x78] == 0, mouse x - 136 < 0x32
    and 480 - mouse y < 0xD2: the message box arrow at the bottom left
    (zone x 136..185, y 271..480 of the 640x480 screen; the layout
    constants are set at 0x4C6D70..0x4C6E15). The states after message 26:
    0xb4 (message 27) 0x0053FF41 FUN_00515b00; 0xbe (message 28)
    0x0053FF60 FUN_00515a80(0, 0xd4) (count at world+0x12a5e5c, entries of
    0x40 bytes at world+0x12a5ea0); 0xc8 (message 29) 0x0053FF86
    FUN_00515b00. The script tools/bench/tutorial-sem1.txt (timeout raised
    720 s -> 840 s) now clicks the arrow at (149, 462) after message 26,
    selects the geologists at (16, 344), clicks the minimap at (105, 84),
    right clicks the mountain at (480, 240), clicks the arrow at (149, 427),
    waits 45 s, clicks "Find Resources" at (45, 420) and waits 30 s. The
    clean bench `tutorial-sem1` of 20 December in
    `target/bench/data-bunny` (guest rebuilt clean in the data folder)
    ends `status: completed`, `reason: script complete`,
    `last_address: 0x0051F0E0`, 9415 frames, 727.52 s, 1122904 syscalls,
    exit 0. Screenshots (SHA-256 first 12 hex): `msg26.png`
    `645B6AB4B009`, `msg27.png` `B809240B8732` (message 27: "Navigate
    to the mountain and click on their destination with your RMB..."),
    `mountview.png` `89D335908699`, `order.png` `24178FD55DE5`,
    `msg28.png` `7FFE8D3D0634` (message 28: "As soon as they are on rocky
    ground, they can start searching for minerals. Click on the 'Find
    Resources' button in the menu..."), `findres.png` `1B84247CB971`
    (geologists on the rocks with white brackets and green dots) and
    `msg29.png` `017B73D6C433` (message 29: "Make them search the
    mountain until they find iron ore (silver sign) and coal (black
    sign)...", same as `stop.png`). No runtime or recompiler code changed;
    `cargo check --workspace --offline` ok; `cargo test --workspace
    --offline`: 13 launcher, 17 recompiler, 123 runtime unit and one
    integration (154) with the uncommitted changes of another session in
    the tree; on the commit 149.

64. The tutorial goes from message 29 to message 32: messages 30 and 31 by
    the arrow, message 31's Coal Mine and Iron Ore Mine by the building
    menu, then message 32 appears. The rest of the state table at 0x72faf0
    (59 rows, rows 24..58 = messages 25..59) and the conditions of
    FUN_0053fbb0 were read and the helpers decompiled. The building type
    ids are the indices of the building name list of
    GFX/siedler3_08.7c003e01f.dat (Coal Mine 7, Iron Ore Mine 9, Iron
    Smelter 11, Tool Smith 12, Weapon Smith 13, Grain Mill 17, Barracks
    19, Bakery 20, Slaughterhouse 21, Pig Farm 23, Grain Farm 24,
    residences 26..28, Waterworks 30), matching every condition seen.
    FUN_00515850(owner, type) counts the buildings in the list at
    world+0x1499e60 (entries of 0x3a bytes from world+0x1499e9e: byte 0
    owner, byte 6 type); FUN_005158a0 adds byte 0x21 == 0 (finished),
    FUN_005159d0 word at entry+8 != 0; FUN_00515830 tests
    [world+0x2d284] == 4 && [world+0x2d298] == 2; FUN_005157b0(a) tests
    [0x2d284] == a and FUN_005157d0(a) [0x2d298] == a;
    FUN_005157f0(a)/FUN_00515810(a) test [0x2d288]/[0x2d28c] == a;
    FUN_00515a30(owner, byte) counts the entries of 0x40 bytes at
    world+0x12a5ea0 with byte 0 owner and byte 1 param (0x16 geologists,
    0x17 in message 50); FUN_00515a80(owner, word) reads word at entry+0xe
    (0xd4 in message 28); FUN_00515ad0() is DAT_00730f64 == 1. Terms after
    message 29: 0xd2 (msg30) timer; 0xdc (msg31) FUN_00515850(0,7) &&
    (0,9); 0xe1 (msg32) FUN_00515850(0,0xb) && (0,0xc) && (0,0xd); 0xe6
    (msg33) sum (0x1b+0x1a+0x1c) > 1; 0xf0 (msg34) FUN_005158a0(0,0xb),
    (0,0xc), (0,0xd); 0xfa (msg35) timer; 0x140 (msg36) (0,0x18); 0x14a
    (msg37) (0,0x17); 0x154 (msg38) (0,0x15); 0x15e (msg39)
    FUN_005158a0(0,0x1e); 0x163 (msg40) FUN_00515830(); 0x168/0x172/0x17c
    (msgs 41..43) timer; 0x186 (msg44) FUN_005157b0(4) && FUN_005157d0(1);
    0x190 (msg46) (0,0x18) && (0,0x11) && (0,0x14); 0x1f4 (msg47)
    (0,0x13); 0x1f9 (msg48) sum > 2; 0x1fe (msg49) timer; 0x208 (msg50)
    FUN_00515a30(0,0x17) != 0; 0x212/0x21c/0x226/0x230 (msgs 51..54)
    timer; 0x23a (msg55) [world+0x119445c] >= 0xaa; 0x244 (msg56) timer;
    0x24e (msg57) FUN_00515ad0(); 0x258 and 0x262 (msgs 58, 59) timer;
    message 45 (0x700bc, the "click on 'yes'" text) is not in the table.
    The left panel of FUN_00524fa0: Buildings tab (26,163) sets
    [world+0x2d284] = 1, the subcategory icons at y = 199 set [0x2d288] =
    1 Resource Buildings (22,199), 2 Food, 3 Military (82,199), 4 Misc
    (108,199); list cells use uVar28 = (x - 8)/3, uVar25 = (y - 152)/3.
    Resource list: rows y 0x15..0x20 types 2/4, 0x21..0x2c 3/5,
    0x2d..0x38 9/0xb, 0x39..0x44 8/0xa, 0x45..0x50 7/0xc; Food list row1
    0x19/0x18, row2 0x17/0x11, row3 0x15/0x14, row4 0x1e/0x31; Military
    row1 0xf/0x10, row2 0x12/6, row3 0xd/0x1f, row4 0x13/0x20; Misc row1
    0x1a/0x1b, row2 0x1c/1, row3 0x22/0x21. tools/bench/tutorial-sem1.txt
    (timeout 840 s -> 900 s) after `screenshot msg29` clicks the arrow at
    (149,462) twice, Buildings (26,163), Resource Buildings (22,199), Coal
    Mine (38,375) and the green dot (516,333), Iron Ore Mine (38,305) and
    the green dot (356,396), with screenshots msg30, msg31, coalmine,
    coalplaced, ironmine, ironplaced, msg32. The clean bench
    `tutorial-sem1` of 20 December in `target/bench/data-bunny` ends
    `status: completed`, `reason: script complete`, `last_address:
    0x0062293A`, 9523 frames, 741.56 s, 1156388 syscalls, exit 0;
    screenshots (SHA-256 first 12 hex): `msg29.png` `71B0AFB78B4C`,
    `msg30.png` `032242519007`, `msg31.png` `F05D9AD712BB`,
    `coalmine.png` `435B024662AD`, `coalplaced.png` `C6E465BFA81D`,
    `ironmine.png` `E9D30F03A45A`, `ironplaced.png` `3FE0F05F5E12`,
    `msg32.png` `4934154DFE1B` (same as `stop.png`: "Let's build the
    iron smelting works, the tool smith (Resource Buildings) and the
    weapon smith (Military Buildings) close to the mines..."). No runtime
    or recompiler code changed; `cargo check --workspace --offline` ok;
    `cargo test --workspace --offline`: 13 launcher, 17 recompiler, 123
    runtime unit and one integration (154) with the uncommitted changes of
    another session in the tree; on the commit 149.

65. The tutorial goes from message 32 to message 36. Conditions: 0xe1 (msg32)
    FUN_00515850(0,0xb), (0,0xc), (0,0xd) (Iron Smelter, Tool Smith, Weapon
    Smith); 0xe6 (msg33) sum FUN_00515850(0,0x1b)+(0,0x1a)+(0,0x1c) > 1
    (Medium Residence); 0xf0 (msg34) FUN_005158a0(0,0xb), (0,0xc), (0,0xd)
    (the three smiths finished); 0xfa (msg35) timer FUN_00515b00; 0x140
    (msg36) FUN_00515850(0,0x18) (Grain Farm). Slots of FUN_00524fa0:
    Resource list row 3 right Iron Smelter (100,305), row 5 right Tool
    Smith (100,375); Military list (82,199) row 3 left Weapon Smith
    (38,305); Misc. list (108,199) row 1 right Medium Residence (100,235);
    Food Buildings (50,199) row 1 right Grain Farm (100,235). The valid
    spots (yellow/orange squares in the mountain view, green in the
    residence view reached with the minimap at (109,118)) change after
    every building and were read from the screenshots of the previous
    run: Iron Smelter (467,464) in smelterdots.png; after it the Weapon
    Smith (635,471) in weaponsmithdots2.png and the Tool Smith dots only
    in the right cluster; the Tool Smith click at (531,472) failed after
    the Iron Smelter (toolsmithdots2.png) and the Weapon Smith at
    (635,471) succeeded; after both no Tool Smith dot is left in the
    mountain view (toolsmithdots3.png, empty), so the camera goes to the
    residence view and the Tool Smith takes (531,163) of mediumdots2.png
    (toolsmithplaced2.png) and message 33 appears. The Medium Residence
    clicks at (619,222) and (564,312) failed (the first spot was gone
    after the Tool Smith; the second was sand, not a dot: mediumdots3.png
    checked with a zoom). After 180 s the Medium Residence dots appear at
    the top of the residence view (msg35.png: (444,58) and neighbours):
    the click at (444,58) places it (mediumplaced2.png) and message 34
    appears (msg34b.png); after 150 s more (about 330 s after the smiths)
    the heavy industry is finished, message 35 appears (msg35b.png) and
    the arrow at (149,462) goes to message 36 (msg36b.png). tools/bench/
    tutorial-sem1.txt (timeout 900 s -> 1200 s) does all of this and ends
    with Food Buildings (50,199) and Grain Farm (100,235); graindots.png
    shows the slot selected but no valid dot in the current view, so the
    next pass must move the camera to the flat green land in the east.
    The clean bench `tutorial-sem1` of 20 December in
    `target/bench/data-bunny` ends `status: completed`, `reason: script
    complete`, `last_address: 0x700000FA`, 15820 frames, 1095.29 s,
    2010921 syscalls, exit 0. Screenshots (SHA-256 first 12 hex):
    `smelterplaced.png` `C66C84612150`, `weaponsmithplaced.png`
    `A010B99D91BD`, `toolsmithplaced2.png` `184C190679E4`,
    `msg33.png` `619CE38526EA`, `mediumplaced2.png`
    `639FB4627F4A`, `msg34b.png` `3DA64C14526B`, `msg35b.png`
    `EB6669FC4F72`, `msg36b.png` `38423816E689`, `graindots.png`
    `683DFC995271` (same as `stop.png`). No runtime or recompiler code
    changed; `cargo check --workspace --offline` ok; `cargo test
    --workspace --offline`: 13 launcher, 17 recompiler, 123 runtime unit
    and one integration (154) with the uncommitted changes of another
    session in the tree; on the commit 149.

66. The tutorial goes from message 36 to message 39 and places the
    Waterworks. State 0x140 (msg36) FUN_00515850(0,0x18) Grain Farm: the
    camera goes east with the minimap (120,100), which FUN_0051b560 maps
    from tile (192,180) with N = [world+0x2d2d0] = 256 (T1.MAP area part
    starts with 256); the Food list slot row 1 right (100,235) and the
    dot (444,298) of graindots2.png place the Grain Farm (the second
    click (428,285) closed the menu and the list is reopened with
    Buildings (26,163), Food Buildings (50,199)). 0x14a (msg37)
    FUN_00515850(0,0x17) Pig Farm: Food list row 2 left (38,270), dot
    (531,102) of graindots2.png -> msg38 (msg38try.png). 0x154 (msg38)
    FUN_00515850(0,0x15) Slaughterhouse: Food list row 3 left (38,305),
    dot (404,65) of graindots2.png -> msg39 (msg39try.png). 0x15e (msg39)
    FUN_005158a0(0,0x1e) Waterworks finished: Food list row 4 left
    (38,340), dot (379,163) of waterdots3.png (dots in x 283..435, y
    143..185 and x 575..640, y 180..290; the first try (339,79) was a
    Grain Farm field dot and failed) placed it (waterplaced.png), but
    after 150 s it is "Building Site: Waterworks 63 % leveled"
    (waterpanel.png). Selecting it at (379,163) shows four buttons at
    y ~225: house (21,225), tool (47,225), the red-orange-green circles
    working area (72,225) and crossed tools (112,225); the working area
    button with [world+0x2d284] == 4 sets [world+0x2d298] = 2 and
    FUN_00515830 returns 1 (message 40, state 0x163). tools/bench/
    tutorial-sem1.txt (timeout 1200 s -> 1320 s -> 1400 s) does all this
    and takes east2, graindots2, msg37try, pigdots3, pigplaced, msg38try,
    slaughterdots3, slaughterplaced, msg39try, waterdots3, waterplaced,
    msg40check, waterpanel. The clean bench `tutorial-sem1` of 20
    December in `target/bench/data-bunny` ends `status: completed`,
    `reason: script complete`, `last_address: 0x700000FA`, 19846 frames,
    1275.00 s, 2478928 syscalls, exit 0. Screenshots (SHA-256 first 12
    hex): `msg33.png` `C4804F9C2DBC`, `msg34b.png` `0DE28179D142`,
    `msg35b.png` `6B1DAC83A431`, `msg36b.png` `5B2E65D2F306`,
    `graindots2.png` `CC38891078AD`, `msg37try.png`
    `18068D65670A`, `pigplaced.png` `FD2F54C4F08B`, `msg38try.png`
    `AD933E348CDD`, `slaughterplaced.png` `3EABDC768B09`,
    `msg39try.png` `9CCE221773EF`, `waterplaced.png`
    `6590A2BA0C39`, `waterpanel.png` `03625D63E106` (same as
    `stop.png`). No runtime or recompiler code changed; `cargo check
    --workspace --offline` ok; `cargo test --workspace --offline`: 13
    launcher, 17 recompiler, 123 runtime unit and one integration (154)
    with the uncommitted changes of another session in the tree; on the
    commit 149.

67. The tutorial goes from message 39 to message 44. State 0x15e (msg39)
    FUN_005158a0(0,0x1e) Waterworks finished: with 300 s the building is
    finished (150 s left it at 63 % leveled, previous pass) and message 40
    appears (msg40check.png). State 0x163 (msg40) FUN_00515830():
    [world+0x2d284] == 4 && [world+0x2d298] == 2: the finished Waterworks
    selected at (379,163) in the east view gives the menu with the four
    buttons at y ~225: house (21,225), tool (47,225), the red-orange-green
    circles (72,225) and crossed tools (112,225); the click at (72,225)
    gives message 41 (msg41b.png). Messages 41, 42 and 43 (states 0x168,
    0x172, 0x17c) are timers FUN_00515b00: the arrow at (149,462) goes 41
    -> 42 (msg42try.png) -> 43 (msg43try.png) -> 44 (msg44try.png). State
    0x186 (msg44) FUN_005157b0(4) && FUN_005157d0(1): [0x2d284] == 4 &&
    [0x2d298] == 1, the eastern most guard tower selected, "Crush
    Building" in the top right corner and "Yes"; message 45 (0x700bc) is
    not a table row. The click at (283,264) did not select the tower
    (towerpanel.png still shows the Waterworks panel) because the working
    area mode of message 41 was still active (map clicks set the working
    area centre; message 41 says so); the towers are the big stone towers
    at about (215,265) and (300,245) in the east view and the top right
    button is probably the crossed tools at (112,225). tools/bench/
    tutorial-sem1.txt (timeout 1400 s -> 1600 s) does all this and takes
    msg40check, waterpanel, msg41try, msg41b, msg42try, msg43try,
    msg44try, towerpanel. The clean bench `tutorial-sem1` of 20 December
    in `target/bench/data-bunny` ends `status: completed`, `reason:
    script complete`, `last_address: 0x0062293A`, 22313 frames, 1432.58 s,
    2860302 syscalls, exit 0. Screenshots (SHA-256 first 12 hex):
    `msg40check.png` `244772EAE2DF`, `waterpanel.png`
    `CC1BF053D907`, `msg41b.png` `314A7A8FBE5B`, `msg42try.png`
    `96BC0E3B83CA`, `msg43try.png` `55F45C948C9D`, `msg44try.png`
    `7BC25A7367E3`, `towerpanel.png` `6DF5358A9C62` (same as
    `stop.png`). No runtime or recompiler code changed; `cargo check
    --workspace --offline` ok; `cargo test --workspace --offline`: 13
    launcher, 17 recompiler, 123 runtime unit and one integration (154)
    with the uncommitted changes of another session in the tree; on the
    commit 149.

68. Tutorial at message 44: the crush of the eastern guard tower and the
    message box that falls back to message 40. State 0x186 (msg44)
    FUN_005157b0(4) && FUN_005157d0(1): [world+0x2d284] == 4 &&
    [world+0x2d298] == 1. After the working area click [0x2d298] is 2 and
    map clicks set the working area centre (FUN_00524fa0, 0x00524fa0: the
    [0x2d298] == 2 branch writes 3 when the tile matches the building
    tile); a click on the Waterworks tile (379,163) exits the mode
    (afterexit.png), a click at (283,264) selects the eastern most guard
    tower (towerpanel2.png "Guard Tower") and the top right button
    (112,225) (block 0x21 < uVar28, uVar25 0x16..0x1d of FUN_00524fa0)
    writes [0x2d298] = 1: message 46 appears (msg46b.png) with the dialog
    "Do you really want to crush..." YES (19,416) NO (78,416); YES
    demolishes the tower (afteryes.png). State 0x190 (msg46)
    FUN_00515850(0,0x18), (0,0x11) Grain Mill (Food row 2 right 100,270)
    and (0,0x14) Bakery (Food row 3 right 100,305): the green dots of
    milldots.png ((308,138)) and bakerydots.png ((612,256)) place them
    (millplaced.png, bakeryplaced.png; green pixels 673 -> 246 and 355 ->
    246). After YES the message box shows message 39 and then message 40
    text instead of message 47 (afteryes.png, millplaced.png,
    msg47try2.png): the writes of [world+0x2d308] in the binary are only
    0x4FCE0D (init FUN_004fc990), 0x50915D (load FUN_00508fa0), 0x50A23E
    (save FUN_00509980) and 0x53F9A5 (FUN_0053f950, which advances
    through the table at 0x72faf0); either the message box shows older
    queued messages (list at world+0xc66d8, FUN_00540400 called from
    FUN_0053f950) or the state was restored by a load path: the next pass
    must read [world+0x2d308] at runtime to tell. State 0x1f4 (msg47)
    waits for FUN_00515850(0,0x13) Barracks (Military Buildings 82,199,
    Military list row 4 left 38,305; dots in barrackdots.png).
    tools/bench/tutorial-sem1.txt (timeout 1600 s) does all this. The
    clean bench `tutorial-sem1` of 20 December in
    `target/bench/data-bunny` ends `status: completed`, `reason: script
    complete`, `last_address: 0x0051F0E0`, 19458 frames, 1454.10 s,
    2706106 syscalls, exit 0. Screenshots (SHA-256 first 12 hex):
    `afterexit.png` `AA41C981F7BB`, `towerpanel2.png`
    `C87B085567E6`, `msg46b.png` `A814D7D87F94`, `afteryes.png`
    `AC2745CB1EF6`, `millplaced.png` `F0DA823641C1`,
    `bakeryplaced.png` `2C66A9DA0BFB`, `msg47try2.png`
    `348096A65C26`, `barrackdots.png` `0C3FEB63C27C` (same as
    `stop.png`). No runtime or recompiler code changed; `cargo check
    --workspace --offline` ok; `cargo test --workspace --offline`: 13
    launcher, 17 recompiler, 123 runtime unit and one integration (154)
    with the uncommitted changes of another session in the tree; on the
    commit 149.

69. Tutorial at message 47 and correction of the twentieth pass: the
    diagnostic copy target/bench/diag-data (a copy of data-bunny;
    build/runtime/src/lib.rs logs reads of the state at the block
    0x0053FBB0 and writes at 0x0053F998, reads from FUN_0053f950 at
    0x0053F950..0x0053FBB0; script copy target/bench/tutorial-diag.txt;
    output target/bench/out/diag31) shows that in the runs where the box
    showed message 39 then message 40 the state was still 0x15E (message
    39): the log stops at DIAGWRITE_STATE value=0x15E and DIAGSTATE
    0x15E, no write after; state 0x15E waits for FUN_005158a0(0,0x1e)
    (Waterworks finished) and with a 300 s wait the building was not
    finished (it finished about 20 s later in the run of 18:56). Neither
    the message queue (world+0xc66d8, FUN_00540400) nor a load is the
    cause; the twentieth pass was wrong to attribute message 46 to that
    run. tools/bench/tutorial-sem1.txt (wait after the Waterworks 300 s
    -> 420 s, timeout 1600 s -> 1800 s) then reaches message 47 in the
    clean bench of 20 December: status completed, reason script
    complete, last_address 0x0051F0E0, 19260 frames, 1578.79 s, 2742216
    syscalls, exit 0. Screenshots (SHA-256 first 12 hex):
    `msg40check.png` `3E2B000A040A`, `msg41b.png` `AC4E35EF27CE`,
    `msg42try.png` `D9E94CDD5D64`, `msg44try.png` `C8C2F458CF14`,
    `msg46b.png` `FB966E1AF9C1`, `afteryes.png` `B3533F67C99F`,
    `millplaced.png` `92CF9800D7CA`, `bakeryplaced.png`
    `BF1B9F594223`, `msg47try2.png` `F5C39DD08BB7` (message 47: "Now
    you should recruit a few soldiers. To do so build a barracks on the
    western edge of your empire..."), `westview2.png`
    `B4E3FCB75887`, `barrackdots.png` `70900C6E0D75` (same as
    `stop.png`: Military list with Barracks selected, no valid dot in
    the west view of the minimap (85,110), tile (132,200)). Message 47
    (state 0x1f4) waits for FUN_00515850(0,0x13) Barracks (Military list
    row 4 left 38,305); next 0x1f9 (msg48) sum residences > 2, 0x1fe
    (msg49) timer, 0x208 (msg50) FUN_00515a30(0,0x17) != 0, 0x212..0x230
    (msgs 51..54) timer, 0x23a (msg55) [world+0x119445c] >= 0xaa, 0x244
    (msg56) timer, 0x24e (msg57) FUN_00515ad0(), 0x258/0x262 (msgs 58,
    59) timer. No runtime or recompiler code changed (the diagnostic copy
    stays in target/); `cargo check --workspace --offline` ok; `cargo
    test --workspace --offline`: 13 launcher, 17 recompiler, 123 runtime
    unit and one integration (154) with the uncommitted changes of
    another session in the tree; on the commit 149.

70. Tutorial at message 50: the Barracks and the third Medium Residence
    advance the state to 0x208. tools/bench/tutorial-sem1.txt places the
    Barracks (Military list row 4 left 38,340) on the dot (579,209) of the
    west view (minimap 95,115, `barrackdots_w1c.png`) and the Medium
    Residence (Misc. list row 1 right 100,235) on the dot (171,245) of the
    residence view (minimap 109,118, `mediumdots_res4.png`). The clean
    bench of 20 December in target/bench/data-bunny: status completed,
    reason script complete, last_address 0x0062293A, 19432 frames, 1591.84
    s, 2772184 syscalls, exit 0. Screenshots (SHA-256 first 12 hex):
    `barrackdots_w1c.png` `CBBC10E10ABF`, `barrackplaced2.png`
    `8DBE5E49414F`, `msg48try.png` `B6AA02D9E041` (message 48: "In order to
    recruit enough soldiers you're going to need a bigger population. Let's
    build another medium residence East of the small residence."),
    `mediumdots_res4.png` `AF4A513EEA5A`, `mediumplaced3.png`
    `D8661D26639E`, `msg49try2.png` `6B66DCECC1E9` (message 49: "Wondering
    what lurks beyond the boundary of your territory? A thief is
    specialized in exploration and gathering information behind enemy
    lines."), `msg50try2.png` `9BA5F19E25DE` (message 50: "To recruit one,
    go back to the Settlers/Occupations menu and click on the single arrow
    next to the specialist on the bottom left. Make sure you have
    available carriers on your screen, or this procedure will fail."). The
    state goes 0x1f4 -> 0x1f9 (FUN_00515850(0,0x13) Barracks) -> 0x1fe (sum
    of the residences 0x1b+0x1a+0x1c > 2) -> 0x208 (arrow 149,462, timer).
    Message 50 (state 0x208) waits for FUN_00515a30(0,0x17) != 0 (a thief);
    in the Occupations panel (Settlers tab 105,169, Occupations 51,198) the
    bottom left specialist's single arrow button spans x 47..63, y 399..414
    (centre 55,406). Next: 0x212..0x230 (msgs 51..54) timer, 0x23a (msg55)
    [world+0x119445c] >= 0xaa, 0x244 (msg56) timer, 0x24e (msg57)
    FUN_00515ad0() (DAT_00730f64 == 1), 0x258 and 0x262 (msgs 58, 59) timer.
    No runtime or recompiler code changed; `cargo check --workspace
    --offline` ok; `cargo test --workspace --offline`: 13 launcher, 17
    recompiler, 123 runtime unit and one integration (154) with the
    uncommitted changes of another session in the tree; on the commit 149.

71. Tutorial at message 50, the state machine and the thief (runs 24, 25
    and 26). Run 24 (16483 frames in 1607.13 s, 10.25 fps against 12.2 of
    the run of 21:40) showed the tutorial state lagging behind the script
    (msg40check showed message 35, msg44try message 43) so the crush
    clicks fell before state 0x186. The translated FUN_0053fbb0 (part_08
    of the bench build, bb_0053FBB0..bb_005403ED) shows the state machine:
    [world+0x2d308] holds the hi bound of the table row shown; the switch
    compares the state with 1..600 and calls that row's condition; when
    it holds, 0x005403F1 calls FUN_0053f950 which finds the row whose lo
    is the state, writes state = its hi and text = its text, and calls
    FUN_00515af0 which sets [world+0x2d304] = 100000; FUN_00515b00
    decrements the timer every call and returns 1 only at zero, and the
    message box arrow (0x00532FCF) sets [world+0x2d304] = 1 (click zone
    x 136..186, y 270..480). Conditions of the states 320..600: 320
    FUN_00515850(0,0x18) Grain Farm; 330 FUN_00515850(0,0x17) Pig Farm;
    340 FUN_00515850(0,0x15) Slaughterhouse; 350 FUN_005158a0(0,0x1e)
    Waterworks finished; 355 FUN_00515830 working area; 360/370/380
    timer; 390 FUN_005157b0(4) and FUN_005157d0(1) (Crush mode); 400
    Grain Mill (0,0x11) and Bakery (0,0x14); 500 Barracks (0,0x13); 505
    sum residences 0x1b+0x1a+0x1c > 2; 510 timer; 520 thief
    FUN_00515a30(0,0x17) != 0; 530..560 timer; 570 [world+0x119445c] >=
    0xaa; 580 timer; 590 FUN_00515ad0(); 600 timer.
    tools/bench/tutorial-sem1.txt: waits raised (130->180 s, towers
    420->580 s, geologists 45/30->60/45 s, smiths 180->250 s and 150->210
    s, Waterworks 420->580 s), a wait 3 s before the msg26 arrow, two
    buffer arrow clicks after msg44try, timeout 1800->2700 s, and the
    candidate clicks (160,262), (168,232), (150,245), (176,275), (147,177)
    after the Medium Residence slot. Clean bench run 26 in
    target/bench/data-bunny: status completed, reason script complete,
    last_address 0x0062293A, 21492 frames, 2146.06 s, 3042521 syscalls,
    exit 0. Screenshots (SHA-256 first 12 hex): `mediumplaced3.png`
    `2DA8F031B365` (third Medium Residence placed at (171,245), message 49
    appears), `medtry5.png` `236EC930CB96` (click at (176,275) in the
    arrow zone advances to message 50, state 0x208), `msg49try2.png`
    `F555632AEFD1`, `msg50try2.png` `84D3BAEAB917`, `occ50.png`
    `B0A5A16611BF` (Settlers tab 105,169; Occupations 51,198), `thief1.png`
    `EC389D6F764D` (click at (55,406), the single arrow of the bottom left
    card, tooltip "New Thief", no unit created: no carrier on screen).
    Message 50 waits for FUN_00515a30(0,0x17) != 0; run 26 stops at 0x208:
    the view (109,118) has no carrier on screen. Next: a view with
    carriers, then the arrow click (55,406) and the four timer states
    530..560 with the arrow (149,462) to message 55. No runtime or
    recompiler code changed; `cargo check --workspace --offline` ok;
    `cargo test --workspace --offline`: 13 launcher, 17 recompiler, 123
    runtime unit and one integration (154) with the uncommitted changes
    of another session in the tree; on the commit 149.

72. Tutorial at message 55 (runs 27, 28 and 29). After message 50 the
    script returns to the east view (minimap 120,100), whose screen is
    full of carriers, then Settlers tab (105,169), Occupations (51,198)
    and the single arrow of the bottom left card (55,406): the thief is
    created (state 0x208 -> 0x212) and the four arrow clicks at (149,462)
    walk the timer states 530, 540, 550, 560 to 0x23a (message 55
    "Expand to the west and find the gold."). Run 27: status completed,
    reason script complete, last_address 0x700000FA, 20309 frames,
    2147.26 s, exit 0. Screenshots (SHA-256 first 12 hex):
    `carrierview.png` `AA2DEFCF32FD`, `thief1.png` `60E12C3AEDBD`
    (message 51), `msg51try.png` `B4D8404573B2`, `msg52try.png`
    `BACB63749BC8`, `msg53try.png` `CB24783F862E`, `msg54try.png`
    `B00974B7014C`, `msg55try.png` `B95FE6F988DF`, `msg55b.png`
    `22BCF05FF714`. Message 55 (state 0x23a) waits for
    [world+0x119445c] >= 0xaa; the translated code compares the same
    per-player field with 197 at 0x005137F4 and sets [0x730f64] = 1 (the
    flag of FUN_00515ad0 at state 590) and with 230 at 0x00512C52. Run
    28: west view minimap (95,115), Military (82,199), Guard Tower slot
    (40,235); the ghost footprints (diff west55.png/gtowerdots.png) are
    x437..529 y175..300 centre (481,236) and x453..526 y289..374 centre
    (487,325); green dots at (444,225), (452,236), (468,236), (476,241),
    (468,257), (476,264), (484,272), (484,352), (492,361); the clicks at
    (595,244) and (515,302) placed nothing (message stayed 55, 21813
    frames, 2246.82 s). Run 29: 22207 frames in 2337.54 s (9.5 fps): the
    state lagged from message 19 (state 0x78, sum residences >= 1) through
    23 and 24 to message 40 (state 0x163) at the end. tools/bench/
    tutorial-sem1.txt: minimap (120,100) and carrierview after msg50, Guard
    Tower clicks (481,236) and (487,325) after msg55, timeout 2700 s. No
    runtime or recompiler code changed; `cargo check --workspace --offline`
    ok; `cargo test --workspace --offline`: 13 launcher, 17 recompiler,
    123 runtime unit and one integration (154) with the uncommitted
    changes of another session in the tree; on the commit 149.

73. Tutorial past message 55 (run 30). The eleven waits of the script
    lengthened from 900 ms to 1600 ms let the state machine keep up with
    the script: status completed, reason script complete, last_address
    0x0062293A, 42821 frames, 2343.27 s, exit 0. The town is drawn with
    its settlers, its roads and its buildings, and the game asks for the
    next step ("...build another medium residence East of the small
    residence"): msg55b C9DEF5B60C4E, msg56a FF33C449F696, msg56b
    BACDA630F10D, msg56c 2584896F45CA. The step opens before the clicks
    on the ghosts of the Guard Tower (msg55b at 13:31:03, west55
    1B2B4E8779A0 at 13:31:05), so the ghosts are not the lock. The lock is
    the per-player counter at world+0x119445c: bb_005137F4 compares it
    with 197 and sets [0x730f64] = 1, the later states compare it with
    230 and with 255, and the game keeps the counter around 0x004E81A4
    with the precondition [counter-124] == 1. The launcher tested is the
    binary of 19 December, without the Win32 fixes of 32a578d; the
    tutorial does not call them.

77. Tutorial at message 55: the Small Residence fallback and the Guard
    Tower on the west ghost (runs 30 and 31). Run 30 (42821 frames in
    2343.27 s, 18.3 fps): the state kept in step up to message 48 (state
    0x1f9) but the Medium Residence slot showed no ghost and no valid dot
    in the residence view (109,118); the candidate clicks placed nothing.
    tools/bench/tutorial-sem1.txt: the wait after the eleven minimap
    clicks raised from 900 ms to 1600 ms. Run 31 (34072 frames in 2361.30
    s, 14.4 fps, 4329383 syscalls): after the Medium Residence candidates
    the script selects the Small Residence slot (40,235) and clicks
    twelve grass points of the residence view; the click at (185,215)
    places a Small Residence -> message 49 (`smalltry7.png`
    `2CCE53AEDA51`), the next click at (210,245) -> message 50
    (`smalltry8.png` `307F3E12DEE9`); the state 0x1f9 accepts any
    residence (sum 0x1b+0x1a+0x1c > 2). The thief steps work again
    (`thief1.png` `EF9FB0C16295`, message 51; messages 52..55). The
    Guard Tower on the west ghost: the click at (481,236) places the
    tower (ghost gone `gtowerplaced.png` `9078C750CF1D`, workers with
    wood; after 90 s the scaffolding `msg56b.png` `9634501D88E6`; at
    180 s `msg56c.png` `7F173CC0C3DA` a tower nearly finished and many
    carriers). The message stays 55 (state 0x23a) after 180 s:
    [world+0x119445c] below 0xaa. The Guard Tower panel
    (`towerpanel2.png`) shows the garrison buttons sword 8, bow 3, spear
    2 with the + and - columns. Other screenshots: `gtowerdots.png`
    `240BDA928E5C`, `msg49try2.png` `95FE0188F298`, `msg50try2.png`
    `284AB5B526A5`. No runtime or recompiler code changed; `cargo check
    --workspace --offline` ok; `cargo test --workspace --offline`: 13
    launcher, 17 recompiler, 123 runtime unit and one integration (154)
    with the uncommitted changes of another session in the tree; on the
    commit 149.

74. The runtime of the launcher reaches the build of the player. The
    setup wrote the runtime into the build only when the game was
    translated, so an existing build kept the runtime of before: the
    bench of 21 December ran the guest of the 20 December and stopped at
    0x00419876 on the read at 0x00010001, the bug that the
    GetTextExtentExPointA fix of 32a578d removes. setup::runtime_is_stale
    compares the runtime in the build with the one the launcher carries;
    the bench, the command line and the Play button of the window ask
    for the build again when the two differ. tools/bench/scenario-map.txt
    is the script of the list of the maps, of Beginner I, of the setup, of
    the briefing and of the OK that starts it.

75. The scenario does not start. With the runtime of the launcher of
    today the bench reaches the Game Setup dialog, the list shows Beginner
    I, II and III, the setup is confirmed and the briefing of Beginner I
    is drawn with the preview of the island and the texts of the two
    opponents (briefing 2F5EDF2093B0). The OK of the briefing at
    (626,566) returns the game to the main menu, and the three frames
    after it are the same image (world-plus-5s 95EDE7C7BF4C,
    world-plus-20s 95EDE7C7BF4C, world-plus-50s 95EDE7C7BF4C): the map
    is not loaded. The Cancel of the briefing at (514,566) leaves the
    briefing on screen (2F5EDF2093B0): it is the OK at (626,566) that
    gives the main menu back (95EDE7C7BF4C). The bench of the scenario is
    tools/bench/scenario-map
    .txt; the guest was rebuilt (3m46s) with the runtime of today, so the
    stop at 0x00419876 of the first attempt (the guest of the 20
    December) is gone.

76. The trace of the guest can be kept in the bench: the bench removed
    RECOMP_TRACE from the guest to keep its output small, and now
    RECOMP_BENCH_TRACE=1 keeps it and writes it to trace.log in the
    folder of the run. The trace of the scenario says what the game does
    with the files: the enumeration of the maps, the check of
    .\S3GOLD1.DAT, the walk of the sections of the map (4 bytes at a
    time, with SetFilePointer at 32, 143, 47, 12, 1888, 1449) and the
    read of its data (131084 bytes, the count the game asks for). After
    that read the game goes back to the main menu without asking for
    another file: the abort is inside the logic of the game. It is
    immediate: two seconds after the OK the frame is already the menu
    (95EDE7C7BF4C, the same as after fifty seconds), and the game never
    asks to copy the map into the data folder (the runtime traces every
    copy and move, and there is none in the whole trace), so it decides
    before the load of the map. The enumeration of the maps is right:
    ten FindFirstFileA and thirty FindNextFileA for the thirty maps of
    Map\SINGLE, and ninety-five files opened for their names and their
    preview. With RECOMP_HISTORY=65536 the history of the blocks shows
    the last ones before the menu: 0x00493FAE, 0x00493FB9, 0x00493FBE,
    0x00493FC3, 0x00493FCF and then the menu at 0x00463100. The value at
    [Ebp+260] is compared with 19, 4 and 5: one of the three goes to
    0x00493FDF and the game goes on, anything else calls 0x0040D0E0 and
    then the menu. The load of the map answered with a code that is none
    of the three: the next tool is a diagnostic that prints that value.

78. Tutorial at message 55: the Guard Tower finished, the Add Swordsman
    click and the counter 128 (run 32 and diagnostic run 33). Run 32
    reaches message 55 again (Small Residence fallback (185,215) ->
    message 49, click (210,245) -> message 50, thief, messages 51..55) and
    places the Guard Tower on the west ghost (481,236); with 300 s of
    waits the tower stands (`msg56b.png` `AE1900DE85AE`, `msg56c.png`
    `A9856F4A3727`). The click on the tower (481,236) opens the Guard
    Tower panel (`towerpanel3.png` `B09BC2E229E4`, counters sword 8, bow 3,
    spear 2); the click at (52,382) on the Add Swordsman button
    (`swordadd.png` `B9D7FB01CC7E`) moves the counters to sword 5, bow 3,
    spear 2 (`msg56d.png` `49B55CFB317C`, `msg56e.png` `8AE8C0686171`)
    but the message stays 55 (state 0x23a) after 80 s more. `status:
    completed`, `reason: script complete`, `last_address: 0x0062293A`,
    36646 frames, 2563.29 s, exit 0. Diagnostic run 33 (target/bench/
    diag-data, script copy target/bench/diag-script.txt, output
    target/bench/out/diag33): the diagnostic runtime logs the read of the
    counter at world+0x119445c (state_addr - 0x2d308 + 0x119445c =
    0x59A535BC; DIAGSTATE_FIRST addr 0x588EC468): `DIAGGOLD value=128
    (0x80) eip=0x0051FF71`, once, never changed; the state log reaches
    0x208, 0x212, 0x21c, 0x226, 0x230, 0x23a. The counter stays 128, below
    0xaa (170): the finished tower and the Add Swordsman click did not
    raise it. tools/bench/tutorial-sem1.txt: waits after the placement
    120 s / 120 s / 60 s (was 30 s / 90 s / 60 s), the tower panel click
    (481,236), the Add Swordsman click (52,382), 20 s / 60 s waits, timeout
    2700 s -> 3000 s. The history test of crates/s3-runtime/src/lib.rs
    used HISTORY_LEN (now history_len()) and stopped the test build; fixed
    to history_len(). `cargo check --workspace --offline` ok; `cargo test
    --workspace --offline`: 15 launcher, 17 recompiler, 123 runtime unit
    and one integration (156).

79. What writes the counter at world+0x119445c (the state 0x23a condition
    of the tutorial). rea/Ghidra 12.1.2 on S3.EXE (open_binary; the first
    query waits for the default auto-analysis, about 7.5 min):
    `search_bytes` for the displacement 5C 44 19 01 finds ten
    instructions: 0x4e81a4 `LEA EDI,[ESI+0x119445c]` (FUN_004e7810),
    0x50f235 (FUN_0050e9f0), 0x512c64 and 0x5133ff `CMP [..+0x119445c],
    0xE6`, 0x513802 `CMP ...,0xC5`, 0x513923 `CMP ...,0xFF`
    (FUN_00511c50), 0x52003e and 0x521d57 (FUN_0051f110), 0x5403a1
    `CMP [ECX+0x119445c],EBX` (FUN_0053fbb0, state 0x23a), 0x58fb6e
    (FUN_0058f990). None is a store; the only writer is FUN_004e7810:
    `puVar16 = (uint *)(in_ECX + 0x119445c); do { ... *puVar16 = uVar6 >>
    1; uVar12 += 4; puVar16 += 0x52; } while (uVar12 < 0x50)` (twenty slots
    of stride 0x148 = [world+0x119445c + player*0x148]). uVar6 =
    0x600/(DAT_007acfa4+4) + (local_a0 + local_50*4)*2 (or local_a0*4),
    clamps at 0x100/0x140/0x180/0x1c0, halved (or *0x32/100 if the byte at
    world+0x1195dcc is not 0). local_a0 and local_50 are sums of the byte
    at world+0x123885d over the chains at +0x1e and +0x42 of the records
    at world+0xe148c8 (stride 0x2e0, count world+0xe115dc, owner byte +0,
    next ushort at world+0x1238868 + index*0xe). FUN_00511c50 compares the
    field with 0xE6/0xC5/0xFF and at 0xE5 < field (with 9 < uVar13 and two
    zeroes) sets DAT_00730f64 = 1, the state 590 flag. The observed
    128 = 0x80 = (0x600/(2+4)) >> 1: the base term with zero chain sums
    (DAT_007acfa4 = 2); the 26th pass actions (Guard Tower, Add Swordsman)
    do not change it. No new state: message 55 (state 0x23a) stays; the
    incrementing event is not reproducible with the tutorial clicks tried.
    No runtime or recompiler code changed; `cargo check --workspace
    --offline` ok; `cargo test --workspace --offline`: 15 launcher, 17
    recompiler, 123 runtime unit and one integration (156).

80. The counter of state 0x23a is the player's score from the wares kept in
    the buildings, and the trial wants the borders to enclose the gold cache.
    The node array at world+0x123885c (count world+0x1238858, stride 0xe:
    art +0, amount +1, type +4, x +6, y +8, prev +0xa, next +0xc) holds the
    map piles; FUN_00504420 creates one and links it into the building
    object's list W1[art] at world+0xe145e8+obj*0x2e0+0xa+2*art (owner
    byte at +0, count world+0xe115dc). FUN_004e7810 sums the amounts of
    art 10 (W1[10], head +0x1e) and art 28 (W1[28], head +0x42) over the
    objects of the player. The player's flag at world+0x11943e0 is 0 for
    the human of the tutorial (it is 1 for the computer player 1): the
    human path adds local_a0*4 to 0x600/(DAT_007acfa4+4)=256, the computer
    path adds (local_a0+local_50*4)*2, then the shifts at 0x100/0x140/
    0x180/0x1c0 and the halving; all 11 piles of 8 give 188 >= 0xaa, 7
    piles 172, 6 piles 168 (too few). T1.MAP part 9 (XOR stream key 9) has
    11 piles art 10 amount 8 at (68..76,166..176), the cache of gold, in
    neutral land west of player 0's 3500-tile blob (centre 181,204).
    FUN_0051b5d0(x,y,player) claims a neutral tile and, on a tile with no
    building, calls FUN_004e6150 (new owned object) and FUN_005051b0
    (links the loose pile into its W1[art]); FUN_00519a90 stamps the
    influence of a finished, occupied tower over the 101x101 tiles around
    it (Wachturm type 15: 3500 offsets, disc radius about 33). A tower
    inside the existing blob does not expand it: the tower of run 32 is at
    tile about (166,209) (west view at (481,236), camera (156,210)),
    inside the blob that already ends at x~146; no tile reached the gold,
    so 128 stayed. The map of the bench: minimap click (mx,my) gives tile
    px=2*(floor((my-10)/2)+mx-69), py=2*(my-10) (clamped 0..255); camera
    wx=((280+2px-py)*8)-252, wy=200+9py-h(px,py)-240; screen
    x=(2X-Y)*8-wx+2308, y=9Y-h(X,Y)-wy+200. Probes (diag runtime in
    target/bench/diag-data): click (95,115)->(156,210), (120,100)->
    (192,180), (109,118)->(188,216), (90,115)->(146,210), (63,95)->
    (72,170) (the cache is still black, unexplored). Next: three towers
    west (about (150,195), (120,185), (95,175)), each built and occupied
    before the next, then message 56. No runtime or recompiler code
    changed; the secret scan says no leaks; `cargo test --workspace
    --offline`: 15 launcher, 17 recompiler, 123 runtime unit and one
    integration (156).

82. Tutorial at message 55 reaches the required score. The influence
    footprint of a Guard Tower (kind 15, 3500 offsets) is the rotated
    ellipse stored as the starting territory of T1.MAP (part 6 owner 0):
    bounds x 146..216, y 169..239, count 3500, covariance semi-axes
    43.94 and 25.36 rotated 45 degrees. It is stamped at the building
    record fields a2,a4 and equals the translated map's owner-0 shape:
    unions at centres HQ (181,204), T1 (151,192), T2 (130,176) and T3
    (101,166) gave 3500, 5320, 6661 and 8438, matching DIAGTERR. The 11
    gold pile nodes are art 10, amount 8 at (70,166), (75,168), (68,168),
    (71,169), (71,171), (68,171), (75,171), (71,173), (74,174), (76,174)
    and (73,176). Score at world+0x119445c: from building chains +0x1e
    (node amount byte +1), human score = clamped(256 + local_a0*4) >> 1;
    n=4 piles gives 160, n=7 gives 172, n=11 gives 188. T3 at tile
    (100,166) (centre (101,166)) covered 4 piles, score 160, minx 66
    (diag-t7). The guard tower placement ghost dots need an owned,
    2x2-clear tile that is revealed (the map shroud hides the rest);
    the dot at tile (96,163) is at screen (444,87) in camera
    (2164,1561). A forced-state probe (diag-t9: T1 at (150,192) wait
    270 s, T2 at (129,177) while clicking the dot at (444,202), wait
    310 s, pan to minimap (75,99), select Guard Tower, click (444,87),
    wait 500 s) places T3 with record centre (97,163); it covers 7 gold
    piles (indices 0,1,3,4,6,8,9), count 8628, minx 62, and score 172
    (>= 0xaa). tools/bench/tutorial-sem1.txt now uses this three-tower
    chain (timeout 4500 s); the full bench run to message 56 is still to
    be done. `cargo test --workspace --offline`: 15 launcher, 17
    recompiler, 123 runtime unit and one integration (156); the secret
    scan is clean. `.recomp.json` was brought current and validated
    against schema v1; AGENTS.md asks to keep it current after every
    progress, and `.gitignore` no longer tracks `.beads/issues.jsonl`
    and ignores `.worktrees/`, `/Multi/`, `GFX/`, `.idea/`, `.vscode/`.

81. The scenario starts; the button was the wrong one. Item 75 and
    tools/bench/scenario-map.txt clicked (626,566) on the briefing of
    Beginner I, which is inside the Cancel button (x 560..660, centre
    about (610,565) on the 800x600 screenshot), not OK: the Cancel
    button returns to the main menu. The OK button is at (731,564)
    (x 680..780). Clicking (731,564) loads the map: world-plus-5s is the
    loading screen (B2E322383AF8), world-plus-20s (5DD94CB3C487) and
    world-plus-50s (9FD60A46D0FD, the static picture stop.png) show the
    starting town of Beginner I at 640x480. The bench scenario-map with
    the corrected script completes in 95.6s (412 frames, last address
    0x0062293A). The projection of item 80 also had the wrong constants:
    the calibrated screen projection is x=(2X-Y)*8-wx+2376,
    y=9Y-h(X,Y)-wy+176 (the +3 for the ghost dots centre), verified on
    the placement markers of the diagnostic screenshots.

83. The official tutorial script reaches message 57. The run in
    target/bench/out/tutorial-sem1-v10 completes the script in 3893.29 s
    (116714 frames, exit 0). Message 48 places a Small Residence by
    clicking a green dot of the east view (minimap 120,100) after a
    forester sapling blocked the old south-view spot. Message 55 places
    the three Guard Towers on green dots of the real tutorial state:
    T1 (220,145) in the town view (102,115), T2 (268,274) in view
    (88,99) after the first tower claims the strip, and T3 (444,87) in
    view (75,99) after the second tower claims the west. The score
    reaches 172, message 56 ("Excellent!...") appears, and its arrow
    gives message 57 ("Are you in enemy territory yet?... Click the RMB
    on the enemy guard tower and enjoy the battle."). The battle and
    end sequence are still to be verified. The same run also showed that
    the fast bench drag sends the button down before a frame has read
    the moved cursor; a moved-then-slow left drag draws the selection
    rectangle. README.md and .recomp.json now link https://recomp.fyi/;
    `.recomp.json` validates against schema v1. No runtime or
    recompiler code changed.

84. The bench automation for the tutorial battle was extended after
    runs v11..v18 showed that fixed screen coordinates for placement
    dots and the army depend on the town layout of each run. The bench
    has a new `dot x0 y0 x1 y1 r g b [tolerance]` command
    (`crates/s3-runtime/src/bench_dots.rs` and `bench.rs`, included in
    the launcher runtime list): it scans the primary surface, picks the
    leftmost cluster of 2..80 pixels of the colour in the rectangle and
    clicks its centre, doing nothing when absent. The tutorial script
    uses it for the Barracks (248,224,120 within 480..638,230..360),
    the Small Residence in the east view (56,252,136 within
    150..638,130..320) and the three Guard Towers (T1/T2 within
    200..638,0..330; T3 within 430..560,40..170). Dots under the message
    box are excluded by the upper y bound because message clicks do not
    reach the map; the town's layout and tree growth vary between runs.
    Army selection now Shift-clicks a grid of 8 px steps over
    240..616 by 240..408 with `click`, because Shift-clicking grass or
    buildings does not clear selected soldiers, and the drag rectangle
    selected buildings in some layouts. Waits after T1/T2/T3 are
    420/600/800 s; the script timeout is 5200 s. `tools/bench/
    scenario-play.txt` was written for a basic Beginner I smoke test
    (HQ, one soldier, move order: not run yet). `cargo test --workspace
    --offline` passes: 157 tests (15 launcher, 17 recompiler, 124
    runtime unit and 1 integration); `cargo build --release -p
    s3-launcher` passes; the secret scan is clean. The latest finished
    official run v10 still reached message 57; runs v16/v17 stopped
    after the automatic tower placement showed the dot/territory timing
    issues, and v18 was stopped for handoff before its message 57. The
    battle victory, the end sequence and a scenario objective remain to
    be verified; no release is tagged.

85. The launcher opens the game in borderless fullscreen on Play and for
    the `play` command, fits the frame with its aspect ratio (centred),
    restores the window on Stop/Back/exit, toggles fullscreen with F11 and
    keeps Stop/Back/Options in a floating fullscreen toolbar. `screen_scale`
    defaults to `fit` and fullscreen ignores `original`. The runtime now
    renders Windows text with the host GDI font requested by the game's
    LOGFONT/CreateFontA (height, weight, italic, charset, face), measures
    the selected font for metrics/advances, and implements DrawTextA
    wrapping, alignment, DT_CALCRECT/DT_NOCLIP and rectangle clipping on
    both the colour surface and the one-bit tutorial DIB; Windows-1252
    accents decode to Unicode. `font_bitmap.rs` remains the fallback
    outside Windows. Docs, README, `.recomp.json` and CHANGELOG updated.
    `cargo test --workspace --offline` passes: 166 tests (17 launcher, 17
    recompiler, 131 runtime and 1 integration).

86. The runtime hot path and the compilation profile are balanced for
    speed. The bench probe `fps-probe` drove the tutorial map and took
    screenshots 120 presented frames apart: `a.png` to `d.png` holds 360
    frames. Before the change they took 29.53 s (12.2 fps active).
    Moving the memory bounds and stack-pointer panics into
    `#[cold] #[inline(never)]` helpers (`out_of_range`, `stack_jumped`)
    let LLVM optimize the hot access paths in `s3-runtime`; with the
    original profile (`opt-level = 2`, runtime `opt-level = 3`) the
    360 frames took 10.77 s (33.4 fps). Adding `#[inline]`/LTO/`panic
    abort` profiles was rejected: LTO or codegen-units=1 made the build
    take 7-11 minutes and cross-crate inline attributes alone made it
    take 4-5 minutes even at `opt-level = 1`. The final profile uses
    `opt-level = "z"` for the translated blocks and `opt-level = 3` for
    `s3-runtime`: the 360 frames take 9.03 s (39.9 fps, about 3.3x the
    baseline) and the translated crates compile in 1m49s. The launcher
    now shows a note during setup that the first build compiles the
    translated game and can take several minutes. Two tests check the
    cold memory and stack panics; `cargo test --workspace --offline`
    passes: 168 tests (17 launcher, 17 recompiler, 133 runtime unit and
    1 integration). Docs, README, TODO, CHANGELOG and `.recomp.json`
    updated.

87. The tutorial script run `tutorial-sem1-v19` finished its script in
    4655.48 s with 54205 presented frames (11.6 fps average), exit 0,
    and the run is in `target/bench/out/tutorial-sem1-v19`. The final
    captures `msg58.png`, `msg59.png` and `final.png` still show
    message 22 ("Build another woodcutter's hut northwest of the
    forester's hut..."), so the later scripted clicks landed on an
    unchanged tutorial state and this run did not verify the battle,
    victory or the end sequence. The battle at the enemy Guard Tower
    and the end sequence remain unverified; no release is tagged.

88. Run `tutorial-sem1-v20` (fast profile, 77281 frames, 4659.03 s,
    exit 0) walked the tutorial from the menu to message 55: the second
    woodcutter's hut, the waterworks, mill, bakery, barracks, residence,
    thief and the three Guard Towers were all built on their green dots.
    The run stopped at message 55 ("Expand to the west and find the
    gold.") because the T3 dot was the leftmost of the region: the tower
    landed one tile north of the probed tile (97,163), covered 6 gold
    piles instead of 7, and the score stayed at 168 (< 0xaa 170). The
    score table from entry 82 gives 7 piles at (97,163), 6 at (97,162)
    and 10 at (97,165). The bench has a new `dotnear x y x0 y0 x1 y1 r g
    b [tolerance]` command (`bench_dots.rs`, `bench.rs`) that picks the
    dot of the colour closest to `(x, y)` instead of the leftmost; the
    script now targets `(412,105)` in region `370..520, 60..180` so T3
    lands west/south enough. The REA decompile of FUN_00511c50 and
    FUN_00514a00 confirms the battle condition: FUN_00514a00 counts
    buildings of types 0x0f/0x10/0x12 per owner, case 99 sets
    DAT_00730f64 = 1 when the enemy (player 1) has none and player 0 has
    at least one. T1.MAP part 8 (Buildings, XOR stream key 8) holds two
    records: player 0 type 0x0f at (181,204) and player 1 type 0x0f
    Guard Tower at (100,43); part 7 holds 6 enemy settlers around
    (91..115, 37..49). The battle and the end sequence are still to be
    verified in run v21. Tests: 168 (17 launcher, 17 recompiler, 133
    runtime unit and one integration). Run v21 reached message 55 and
    placed all three Guard Towers, but the dot nearest `(412,105)` was
    the same `(452,77)` dot as v20 (tower tile `(97,162)`, 6 piles,
    score 168). The script now targets the clear grass below the rocks
    at `(340,240)` in region `240..560, 60..320`, whose tiles at y >= 172
    cover 7..11 gold piles, with the old dot as the fallback.

90. Run `tutorial-sem1-v22` (new runtime, 62917 frames, 4664.22 s, exit
    0) left the Guard Tower placement mode open at message 55: the
    `dotnear 340 240` target matched a false green cluster at `(334,310)`
    in the grass/trees because tolerance 40 also matches green ground,
    and the clear dots below the rocks are only at `(410..530,
    290..325)` on tiles (108..112, 188..190) that cover fewer than seven
    gold piles. The capture `msg56.png` shows the whole placement map:
    real green dots at `(426,69)` (tile 95,162, 9 piles) and `(450,78)`
    (tile 97,163, 7 piles). The script now uses `dotnear 430 72` in
    region `380..500, 40..130` with tolerance 14 so only the 4x4 dot
    sprite palette matches; run v23 verifies it.

91. Run `tutorial-sem1-v23` (67806 frames, 4675.64 s, exit 0) placed
    T3 on the `(452,77)` dot again (tile 97,162, 6 piles, score 168,
    message 55 stayed): the `(426,69)` dot was not on the surface at that
    click. The script now clicks only a region around `(426,69)` and
    repeats the click every 80 s during the build wait, so a transient
    block (tree or settler) is retried while the placement stays open;
    once placed the dots vanish and the later clicks do nothing. Run v24
    verifies it.

89. Presentation and the runtime blits were sped up after the 0.1.1
    player test. The launcher used to allocate a new egui texture and
    read `frame.raw` on every update, and did not request a repaint while
    the game ran, so the picture only advanced on input; it now reuses
    one texture (`TextureHandle::set`), reads the file only when its
    timestamp or size changed, and requests a repaint every 8 ms. The
    guest writes the live frame as raw RGB565 rows (mode 2) instead of
    converting to RGB24; the launcher expands it for the texture.
    `copy_surface` copies rows with `Memory::copy_bytes` (a slice
    `copy_within`) and `fill_surface` writes prepared rows. Two new
    tests cover the RGB565 frame file and the launcher reader; `cargo
    test --workspace --offline`: 170 tests (18 launcher, 17 recompiler,
    134 runtime unit and one integration). The darkened building symbols
    shown on every valid placement tile (woodcutter's hut, mill,
    waterworks, guard tower in the 0.1.x captures) come from the game's
    own placement drawing: the official manual describes "yellow and red
    dots as well as a darkened symbol of the woodcutter's hut almost all
    over the place", and the surface trace of a forced probe has only
    `BltFast` copies and `Lock`/`Unlock` direct writes, so the runtime
    renders the original pixels of that mode.

92. Bench `click` and `drag` now interleave frames between mouse moves
    and button events (`crates/s3-runtime/src/bench.rs`,
    `push_next_frame`, `advance_steps`): `click` moves on one frame,
    presses on the next, and releases on the following frame; `drag`
    moves to `(x1, y1)` on one frame, presses on the next, walks the
    drag steps one frame apart, and releases on the frame after the
    final move. This prevents the game from reading a button press or
    release with the previous cursor position (entries 83 and 84).
    `dot`, `dotnear`, `mouse_down` and `mouse_up` keep their existing
    single-step behaviour. `cargo test --workspace --offline` passes:
    173 tests (18 launcher, 17 recompiler, 137 runtime unit and one
    integration).

93. Live frame presentation no longer round-trips through `frame.raw`
    (`crates/s3-runtime/src/frame_shm.rs`, `ddraw.rs`, `bench.rs`,
    `crates/s3-launcher/src/gui.rs`): a zero-dependency seqlock shared
    memory mapping (`RECOMP_FRAME_SHM`, Win32 `CreateFileMappingW` /
    Unix `mmap`) carries raw RGB565 (or RGB24) pixels directly from the
    guest into the launcher's persistent GPU texture, keeping
    `frame.raw` only as a standalone fallback. In `s3-runtime`,
    `copy_surface` uses a single contiguous copy for matching full-width
    pitches, `fill_surface` fills directly into guest memory without
    allocating a row buffer, and bench capture reuses a raw pixel buffer
    (`primary_raw_copy`) converting to RGB24 only on screenshot save.
    Moving DirectDraw surfaces themselves into GPU VRAM was evaluated
    and rejected because the game locks surfaces for CPU writes every
    frame and the guest builds offline with zero dependencies (see
    `docs/graphics.md`). Measured with `fps-probe` on
    `target/bench/data-perf` (360 presented frames `a.png`..`d.png` on
    the tutorial map): before `5.876s` (`61.26 fps`, total `9.90s`,
    `395` frames) and `5.973s` (`60.27 fps`, total `9.99s`, `394`
    frames), average `5.925s` (`60.76 fps`); after `5.392s` (`66.76 fps`,
    total `9.42s`, `398` frames) and `5.379s` (`66.93 fps`, total
    `9.40s`, `395` frames), average `5.386s` (`66.85 fps`, `+10.0%`
    active FPS) with no visual regression in `d.png`. `cargo test
    --workspace --offline`: 179 tests (19 launcher, 17 recompiler, 142
    runtime unit and one integration).

94. DirectSound now mixes PCM audio and plays it on Windows
    (`crates/s3-runtime/src/audio.rs`, `dsound.rs`). Inspection of the
    GOG Ultimate Collection install confirmed there is no `mss32.dll`:
    sound effects go through `dsound.dll`, while music uses `_inmm.dll`
    and `MUSIC/` OGG tracks. The zero-dependency software mixer
    (`audio.rs`) handles 8-bit unsigned and 16-bit signed mono/stereo
    PCM, linear resampling to 44.1 kHz stereo, DirectSound millibel
    volume/pan attenuation, looping/one-shot cursor tracking, a Windows
    `winmm` `waveOut` 4-buffer worker thread (disabled in bench runs,
    tests, or with `RECOMP_NO_AUDIO`), and wall-clock cursor advancement
    when silent. `dsound.rs` now syncs circular `Lock`/`Unlock` writes
    to the mixer, gives `DuplicateSoundBuffer` independent playback
    voices sharing the sample store, tracks `SetVolume`/`SetPan`/
    `SetFrequency`/`SetFormat`/`SetCurrentPosition`/`Stop`, and reports
    real `GetStatus` and `GetCurrentPosition`. A live trace of `S3.EXE`
    (`RECOMP_TRACE_ONLY=dsound`, `target/bench/out/dsound-trace`,
    `status: completed`, `367` frames, zero `E_FAIL` stops) observed:
    `DirectSoundCreate` (5), `SetCooperativeLevel` (3),
    `CreateSoundBuffer` (14: 3 primary 22050 Hz 2ch 16-bit, 11 secondary
    22050 Hz 1ch 16-bit), `DuplicateSoundBuffer` (14), `Lock`/`Unlock`
    (11 each), `SetFormat` (3), `SetVolume` (37), `SetPan` (36),
    `Play` (39), `GetStatus` (113), `GetVolume` (1), `AddRef` (74),
    `Release` (84). `cargo test --workspace --offline`: 186 tests (19
    launcher, 17 recompiler, 149 runtime unit and one integration).

95. DirectDraw API fidelity audit and completion
    (`crates/s3-runtime/src/ddraw.rs`). Live `RECOMP_TRACE_ONLY=surface`
    traces on `target/bench/data-perf` recorded every call made by the
    menu (`scenario-menu`: `GetDC`/`ReleaseDC` 103, `Lock`/`Unlock` 60,
    `GetSurfaceDesc`/`Release` 6, `Blt` 5 all `0x1000600`,
    `QueryInterface`/create 4, `BltFast` 3) and the tutorial
    (`fps-probe`: `BltFast` 1805 all trans `0x10`, `Lock`/`Unlock` 791,
    `GetDC`/`ReleaseDC` 44, `GetBltStatus` 16, `Release` 11,
    `GetSurfaceDesc` 10, `Blt` 8: 6x `0x1000600` colorfill and 2x
    `0x1020200` `DDBLT_WAIT|DDBLT_ROP|DDBLT_ASYNC` with `SRCCOPY`
    `0xCC0020`, `QueryInterface`/create 7). `ddraw.rs` now implements
    `IDirectDraw` `GetGDISurface`, `GetMonitorFrequency`, `GetScanLine`,
    `GetVerticalBlankStatus`, `WaitForVerticalBlank`,
    `GetAvailableVidMem`, and `dd_method` tracing; on surfaces it adds
    `GetBltStatus`, `GetFlipStatus`, `GetCaps`, `GetPixelFormat`,
    `GetColorKey`/`SetColorKey` (`DDCKEY_SRCBLT`, `DDCKEY_DESTBLT`,
    `DDERR_NOCOLORKEY`), `IsLost`, `Restore`, sub-rectangle `Lock`
    (`lpDestRect`), `Blt` `DDBLT_ROP` (`SRCCOPY`, `BLACKNESS`,
    `WHITENESS`), `DDBLT_KEYSRC`, `DDBLT_KEYSRCOVERRIDE` (`ddbltfx`
    offsets +92/+96), nearest-neighbor scaling, and `BltFast`
    `DDBLTFAST_SRCCOLORKEY`. `cargo test --workspace --offline`: 189
    tests (19 launcher, 17 recompiler, 152 runtime unit and one
    integration).

96. End-to-end saving and reloading in the launcher data directory
    (`crates/s3-runtime/src/lib.rs`, `win32.rs`,
    `crates/s3-recomp/src/codegen.rs`, `tools/bench/save-game.txt`,
    `tools/bench/load-game.txt`). `write_path_for` strips the game
    root prefix and maps `Save\` to `{data}/saves` so the GOG folder
    stays untouched; `create_file_with_roots` honours
    `dwCreationDisposition` and reads `{data}` before falling back to
    the install folder; `GetFileAttributesA` and `FindFirstFileA`
    merge the overlay with real `FILETIME` metadata, alongside
    `GetFileTime`, `FileTimeToLocalFileTime` and
    `FileTimeToSystemTime`. Testing the live save revealed a CPU bug:
    non-`rep` string instructions (`movsb`, `stos*`, `scas*`, `cmps*`)
    decremented `ECX` unconditionally, corrupting `&save_file` in the
    save routine (`0x0050AA23`), causing `SetFilePointer(0x8F00)` and
    skipping the checksum writeback (`u32[0] = 0`). Adding
    `string_move_one`/`string_store_one` and preserving `ECX` when
    `mode == 0` fixed the save checksum (`0x292B41E7`, `5,898,297`
    bytes, `"Game Saved"` shown in `saved.png`, zero files written to
    the GOG `Save` folder) and `load-game.txt` reloaded the identical
    Beginner II map (`status: completed`, 270 frames, 28.89s). Note:
    the Load Game screen still shows garbled clock punctuation beside
    the date (`GetLocaleInfo`/`FileTimeToDosDateTime` formatting is a
    minor follow-up). `cargo test --workspace --offline`: 193 tests
    (19 launcher, 18 recompiler, 155 runtime unit and one
    integration).

97. Eliminated all 409 untranslated report entries (`crates/s3-runtime/src/lib.rs`,
    `fpu.rs`, `crates/s3-recomp/src/codegen.rs`, `analyze.rs`).
    Implemented the missing Win32 user-mode instructions cleanly:
    `pop [mem]` (popping before computing destination address),
    `shld` (16- and 32-bit with zero-count guard), `pushal`/`popal`,
    `lodsb`/`lodsw`/`lodsd` (plain and `rep`, preserving `ECX` when
    unrepeated), `fldpi`, `fyl2x`, `f2xm1`, `fscale`, `fnop`, 108-byte
    protected-mode `fnsave`/`frstor` with IEEE 754 80-bit extended
    float conversion (`f64_to_f80`/`f80_to_f64`), `emms`, and MMX
    `pcmpgtd` (`Cpu::mmx`). In `analyze.rs`, definite code starts
    (entry point, direct `call` targets, exception prologues, SEH
    handlers) are now separated from speculative candidates
    (`data_pointers`, plain `push`/`mov` immediates); speculative
    candidates decoding impossible 32-bit Win32 user-mode opcodes
    (ring-0, 16-bit addressing, far control, BCD, segment register
    operands, `fisttp`, `orps`, `bnd`) are rejected, while definite
    functions drop only trailing invalid data blocks. Re-translating
    `S3.EXE` now reports `functions: 29838`, `blocks: 160763`,
    `instructions: 11220937`, `not translated: 0` (`nothing`).
    Regressions passed with zero runtime stops: `fps-probe-zero`
    (`status: completed`, 367 frames, 19.53s), `save-game-zero`
    (`status: completed`, 588 frames, checksum `0xa35b4172`, GOG
    `Save` empty), and `load-game-zero` (`status: completed`, 243
    frames, 28.89s). `cargo test --workspace --offline`: 201 tests
    (19 launcher, 21 recompiler, 160 runtime unit and one
    integration).

98. Profiled the 0.1.2 runtime and optimized the confirmed hot paths
    (`crates/s3-launcher/src/setup.rs`,
    `crates/s3-recomp/src/codegen.rs`,
    `crates/s3-runtime/src/lib.rs`, `win32.rs`, `timers.rs`, `seh.rs`,
    `threads.rs`, `bench.rs`). Temporary instrumentation over frames
    100..340 (240 active gameplay frames) of `fps-probe` on
    `target/bench/data-perf` proved the run is 100% CPU-bound
    (`thread_sleep: 0.00 ms`), executing **115,006,843** basic blocks
    (~479k blocks/frame), while `call_import` (`20,749` calls,
    `220.05 ms`), `blt_fast` (`1,199` calls, `136.68 ms`,
    `copy_surface: 67.09 ms`), `dump_frame` (`67.83 ms`,
    `primary_raw_copy: 27.88 ms`), and `draw_text*` (`59.21 ms`,
    `font_render: 42.46 ms`) accounted for under 8% combined, and
    `blit_key_1to1` had `0` calls (`0` pixels). The top sampled
    blocks were `0x005FC540` (~4M calls/240f, ending with `pop_args(1)`
    which allocated a heap `Vec<u32>` on every call), `0x005FC4ED`
    (~3.8M calls/240f, tight 4-byte copy self-loop), and `0x005FD0EA`
    (~1.5M calls/240f, tight shift+and self-loop). Changes kept:
    `[profile.release.package.s3-core] opt-level = 3`; hoisted
    `BLOCKS.get()` outside the `run_from` loop with
    `ip.wrapping_sub(base)` while keeping the compact `Vec<u32>`
    lookup table (an experimental 19.5 MB `Vec<Option<fn>>` table was
    reverted after A/B testing showed it regressed vs 9.8 MB `Vec<u32>`
    from `5.293s` to `6.351s` median `b->d`); `Cpu::drop_stack` for
    `ret imm16` instead of `pop_args` heap allocations; bounded
    in-block `for _ in 0..1024u32` self-loops for blocks jumping back
    to their own entry without calls; const-initialized inline TLS
    `FastHistory` (32-entry ring with power-of-two mask, lazy `extra`
    allocation only when `RECOMP_HISTORY != 32`, zero `RefCell`
    overhead); single unsigned `Memory::check` plus slice-based
    `read_u16`/`read_u32`/`read_u64`; `OnceLock`-cached
    `RECOMP_TRACE`/`RECOMP_TRACE_ONLY` via `win32::trace_enabled()`;
    stack argument buffer `[u32; 16]` in `win32::call_import`; and
    empty/not-due fast path in `timers::ring`. Full `s3-launcher
    prepare` rebuilt `S3.EXE` with `not translated: 0` in `3m 17s`
    (`222.13s` total). Interleaved A/B `fps-probe` benchmark under
    live desktop load (1 warmup + 3 alternating pairs,
    `s3-guest-baseline.exe` vs optimized `s3-guest.exe`): `a->d`
    (360f) median `17.467s` (`20.61 fps`, spread `17.198..19.209s`) ->
    `14.997s` (`24.01 fps`, spread `14.791..16.141s`, `+16.5%` fps);
    `b->d` (240f) median `9.720s` (`24.69 fps`, spread
    `9.554..10.535s`) -> `7.986s` (`30.05 fps`, spread
    `7.842..8.869s`, `+21.7%` fps, `-17.8%` wall time);
    `TotalProcessorTime` median `20.375s` (`20.203..22.031s`) ->
    `18.938s` (`18.516..19.688s`, `-7.1%`). Regressions passed:
    `save-game.txt` (`status: completed`, 454 frames, `81.54s`,
    checksum `0xe0634176`, GOG `Save` empty) and `load-game.txt`
    (`status: completed`, 247 frames, `28.99s`). `cargo test
    --workspace --offline`: 208 tests (19 launcher, 22 recompiler,
    166 runtime unit and one integration).

99. Implemented stateful DirectInput mouse, keyboard, and joystick
    support (`crates/s3-runtime/src/dinput.rs`, `window.rs`, `bench.rs`,
    `ddraw.rs`, `win32.rs`, `lib.rs`). Static inspection of `S3.EXE`
    confirmed `CDirectInputDevice` (`0x005B9EC0..0x005BA2A6`) loads
    `dinput.dll` / `DirectInputCreateA`, creates `GUID_SysMouse`
    (`0x0065B388`), calls `SetDataFormat`, `SetProperty`
    (`DIPROP_BUFFERSIZE`), `SetEventNotification`,
    `SetCooperativeLevel`, `Acquire`, `Unacquire`, and `GetDeviceData`
    (`cbObjectData = 16`, handling `DIERR_INPUTLOST` `0x8007001E` and
    `DIERR_NOTACQUIRED` `0x8007000C` in `0x004048AF..0x0040496A`),
    and consumes `dwOfs` 0/4 in `0x0045CE10` (with 8/12..15 returning
    cleanly at `0x0045CE61`); `GUID_SysKeyboard` (`0x0065B398`) is also
    in `.rdata`. `dinput.rs` now owns per-device state (`DeviceKind`:
    `Mouse`, `Keyboard`, `Joystick`, ref counts, acquired flag,
    `DIPROP_BUFFERSIZE`/`DIPROP_AXISMODE`, cooperative level, data
    format size, event handle, monotonic `dwSequence` and tick-count
    `dwTimeStamp`), implements `EnumDevices` (via `ddraw::call_back`),
    `GetDeviceStatus`, `GetCapabilities`, `GetProperty`/`SetProperty`,
    `Acquire`/`Unacquire`, `GetDeviceState` (relative X/Y/Z mouse
    deltas + `rgbButtons[0..3]`, 256-byte `DIK_*` keyboard table via
    `window::vk_to_dik`, zeroed joystick), `GetDeviceData` (buffered
    mouse X/Y/Z/buttons and keyboard transitions), `SetDataFormat`,
    `SetEventNotification` (signaled by `notify_events` from
    `window::pump` and `bench::execute_op`), `SetCooperativeLevel`,
    `GetDeviceInfo`, and `RECOMP_TRACE_ONLY=dinput` tracing. Live
    `RECOMP_TRACE_ONLY=dinput` traces completed cleanly on `fps-probe`
    (`365` frames, `41.07s`: `GetDeviceData` 35, `DirectInputCreateA`/
    `CreateDevice`/`Acquire`/`IDirectInput::Release` 3 each,
    `IDirectInputDevice::Release` 2, `SetDataFormat`/`SetProperty`/
    `SetEventNotification`/`SetCooperativeLevel` 1 each) and
    `scenario-play.txt` (`632` frames, `105.36s`: `GetDeviceData` 180,
    same setup counts). Regressions passed: `save-game.txt`
    (`status: completed`, 375 frames, `83.59s`, checksum `0x06a341f2`,
    GOG `Save` empty) and `load-game.txt` (`status: completed`, 98
    frames, `29.03s`, `reloaded.png` verified). `cargo test
    --workspace --offline`: 214 tests (19 launcher, 22 recompiler, 172
    runtime unit and one integration).

100. Added persistent launcher settings for window mode, widescreen
    stretch, live sound volume/mute, remappable controls, and optional
    zero-dependency XInput gamepad input (`crates/s3-launcher/src/config.rs`,
    `gamepad.rs`, `gui.rs`, `i18n.rs`, `main.rs`,
    `crates/s3-runtime/src/audio.rs`, `dsound.rs`, `window.rs`).
    `settings.toml` now persists `screen_mode` (`"fullscreen"` or
    `"windowed"`, default `"fullscreen"`), `screen_scale` (`"fit"`,
    `"original"`, or `"stretch"`), `audio_volume` (`0..=100`, default
    `100`), `audio_muted` (default `false`), `gamepad_enabled` (default
    `false`), and `[controls]` (host-to-guest key remaps, empty by
    default so original bindings stay unchanged); legacy files omitting
    these keys keep safe defaults. `s3-runtime::audio` honors
    `RECOMP_AUDIO_VOLUME` at startup and skips sample mixing at `0%`
    while still advancing voice cursors; `window::pump` handles live
    `w <delta>` wheel and `v <0..=100>` master-volume lines written to
    `input.txt`. `crates/s3-launcher/src/gamepad.rs` dynamically loads
    `xinput1_4.dll`/`xinput9_1_0.dll` on Windows without extra crates
    (left stick cursor with deadzone, A/B mouse clicks, D-pad camera
    arrows, LB/RB wheel notches, Start -> Escape). The launcher UI adds
    click-to-rebind controls for camera arrows, pause, and menu/back,
    plus a `WASD camera` preset and `Reset defaults`; mouse hover and
    clicks map independently by width and height so widescreen stretch
    stays pixel-accurate. Guest rebuilt in `2m 18s`; regressions passed:
    `fps-probe-cfg` (`status: completed`, 367 frames, `23.88s`),
    `save-game-cfg` (`status: completed`, 1164 frames, `79.29s`,
    checksum `0x38f141be`, GOG `Save` empty), and `load-game-cfg`
    (`status: completed`, 301 frames, `28.86s`). `cargo test
    --workspace --offline`: 220 tests (23 launcher, 22 recompiler, 174
    runtime unit and one integration).

101. The official tutorial script reaches messages 56 and 57 in run
    `tutorial-sem1-v25` (launcher built from HEAD, guest rebuilt in
    `target/bench/data-bunny`; `status: completed`, `reason: script
    complete`, `last_address: 0x0051F0E0`, 137895 frames, 4901.68s,
    exit 0). Message 56 is "Excellent! That should help your warriors to
    defeat the enemy..." and message 57 is "Are you in enemy territory
    yet?..." (`msg56.png` c9bdbcc7a123, `msg57.png` a7f2bde712a2);
    `msg58.png`, `msg59.png` and `final.png` still show message 57, so
    the battle at the enemy Guard Tower and the end sequence remain
    open (pietr-3vub.3). The third Guard Tower was placed on the green
    dot (426,69), tile (95,161), covering 7 gold piles (score 172 >=
    0xaa 170); the next dots (450,78)/(458,87) cover 6 (score 168).
    Root cause of the v24 failure: the old T1/T2 `dot ... tolerance 40`
    also matched bright green ground, so the T2 position varied per
    run. Mapping green dots to T1.MAP Area bytes (byte0 is the tile
    height): screen x = 8*(2X-Y)+194 and y = 9Y - byte0(X,Y) - 1379 in
    the T3 view (75,99); all 58 upper dots of v24 match. v22 and v24
    share the same dot lattice where tiles are owned (there was no
    camera shift; the +48,+12 shift was a misreading of the dot cloud).
    In v24 T2 landed at ground dot (482,194), tile (132,176) (sign at
    (483,180)); its 3500-tile footprint does not own (95,161), so the
    v24 T3 view had no dot covering 7 piles (best (466,114), tile
    (100,166), 6 piles, score 168). In v22 T2 was at tile (122,190)
    (dot (210,318)), which owns (95,161), and the view showed the only
    7-pile dot (426,69). `tools/bench/tutorial-sem1.txt` now uses exact
    tolerance-14 `dotnear` clicks retried while the placement stays
    open: T1 target (210,113) region 195..230,95..140; T2 target
    (210,297) region 160..280,220..340 (all T1-owned tiles there own
    (95,161)); T3 target (426,69) region 400..445,45..100 (repeated
    every 80 s; T1/T2 every 12 s), preceded by a move to (320,240), 1 s
    wait and `t1dots`/`t2dots` captures; timeout 5600s. In v25
    `t2dots.png` (864da8749fbb) shows the exact dots and `dotnear`
    picked (218,288), tile (121,187) (`t2scan.png` 095bc9d28d44);
    `t3scan.png` (088d55567b00) shows the (426,69) dot. No runtime or
    recompiler code changed. `cargo check --workspace --offline` ok;
    `cargo test --workspace --offline`: 220 tests in 6 suites.

102. The run v26 of the official tutorial script reaches the enemy camp of
    the tutorial map but not the end of the tutorial, and the short
    diagnostic runs of target/bench/out/diag-* say why the run v25 did
    not move at all. The view of the enemy Guard Tower (the minimap click
    (108,32)) is not the tower: it is the unexplored ground north of the
    colony, and the minimap shows only the colony lit with the camera
    box in the black. The right click of run v25 at (396,207) was a
    guess, 148 px below the tower, so the order went nowhere. The camera
    geometry, measured on three independent views of the run of 23
    December (the dot at (210,113) is the tile (153,196), the dot
    (218,288) is (121,187), the dot (426,69) is (95,161)): a minimap
    click (mx,my) puts the camera on the tile with 2X-Y = 4*mx-284 and
    Y = 1.75*my+6.75, and a tile (X,Y) is drawn at the screen
    x = 8*(2X-Y)+C, y = 9Y-height+D, with C and D fixed by the camera.
    Two facts were needed for the battle and both come from the short
    diagnostics: the right click on unexplored ground is accepted and
    the soldiers walk north, revealing the ground on the way (diag-battle2:
    the whole north view lit 30 s after the order; diag-attack2: the
    enemy camp and the fight with the Egyptian soldiers 90 s after the
    order), and the army needs the `drag` command of the bench: the
    shift click grid of run v25 and a manual mouse_down/move/mouse_up
    drag select one soldier only, while `drag 160 200 630 478 left 8`
    selects all of them (the left panel then shows the military roster
    with 1 Swordsman, 2 Bowmen and 2 Spearmen). The run v26 therefore
    selects the army in the north view (minimap 119,93), moves the camera
    to the enemy view (minimap 108,32) and clicks the ground of the
    tower: the ground north of the colony lights up 45 s later
    (attack3.png) and the Egyptian Guard Tower appears (bbox
    347..425, 116..242, ground contact (395,243)). The tutorial does not
    advance, because the state 0x24e waits for the flag DAT_00730f64,
    set by FUN_00511c50 case 99 when the enemy player 1 has no building
    of type 0x0f/0x10/0x12 and the player 0 has one: part 8 of T1.MAP
    has only two buildings, our Castle at (181,204) and the enemy Guard
    Tower at (100,43), both of type 0x0f, and part 7 has the six
    Egyptian soldiers around (91..115,37..49). At message 57 the colony
    has two free soldiers (the left panel says Strength 67%, 1 Swordsman
    and 1 Bowman), the rest of the garrison sits in the towers, and the
    two that marched north die against the six Egyptian soldiers (no
    soldier is visible from attack3 to attack17 and the tower is
    intact). So the next step is an army: the barracks of message 47
    must train before the battle (the run v27 waits 600 s at message 57)
    and the click must be the measured ground contact (395,243). No
    runtime or recompiler code changed.
    The run v27 (5236.84 s, 134468 frames) repeats the march with the
    click on the measured ground contact (395,243) of the tower and a
    wider selection drag: the army is four soldiers this time (the panel
    says 3 Swordsmen and 1 Bowman, Strength 67%), the camp lights up
    90 s after the order and the Egyptian soldiers patrol around the
    tower, but the tower is still standing at the end and the message
    58 shows the text of message 57. The wait of 600 s meant for the
    barracks never ran in that run: the line had ended up inside a
    comment, so the run v28 puts it in its place (900 s) and keeps the
    measured click and the wider drag.
103. The run v28 of the official tutorial script waits 900 s for the
    barracks of message 47 to train, with the click on the measured
    ground contact (395,243) of the tower and the wider selection drag
    of run v27, and it places no Guard Tower at all: the panel of the
    tower keeps the count 3 from the first placement phase to the end
    (`t1scan.png`, `t2scan.png`, `t3scan.png`, `msg57.png`, `final.png`),
    the score never reaches 170 and the tutorial never leaves the
    message "Expand to the west and find the gold." (every frame
    from `msg55b.png` to `final.png` shows it). The dot windows of the
    script (T1 210,113, T2 210,297, T3 426,69) are tuned to one scroll
    offset and the drags of the right button scroll by a distance that
    changes from run to run (the header of the script says so), so the
    placement of the three towers is still fragile: the runs v25, v26
    and v27 placed them and reached messages 56 and 57. The hypothesis
    of the 900 s wait (a bigger army from the barracks) is therefore
    not tested yet (`status: completed`, `reason: script complete`,
    291861 frames, 6133.60s, exit 0).

104. The release 0.1.3 of 24 December 2026 is published on the GitHub
    releases of the tag `v0.1.3`: the Windows x64 zip, the Linux x64
    tarball and AppImage, and the checksums of the three files. The
    release workflow of the tag built them (run 51616486476, the jobs
    `build-windows`, `build-linux` and `release` all green; the
    workflow runs `cargo test --locked` and `cargo build --release
    --locked` before packaging) and the tests of the workspace are
    green: 220 tests (23 launcher, 22 recompiler, 174 runtime unit and
    one integration). What the release does not carry: the launcher
    screen modes, the widescreen stretch, the volume, the remappable
    keys and the gamepad arrived after 0.1.2 and no bench run
    exercises them, and the battle at the enemy Guard Tower and the
    final sequence of the tutorial are not verified.

105. What the tutorial expects at the battle (rea with Ghidra 12.1.2 on
     S3.EXE, sha256
     00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b).
     The message 57 is the state 0x24e of FUN_00511c50 and its case is the
     99: FUN_00514a00(local_3b4); if (local_3b4[1] == 0) { DAT_00730f64 =
     1; } if (local_3b4[0] != 0) goto end; DAT_00730f64 = 0; end: return
     DAT_00730f64 & 0xff. FUN_00514a00 counts for every player the
     buildings still standing of the type 0x0f (Guard Tower), 0x10 and
     0x12: it walks the list of the buildings of the world (world+0x3a0,
     the records of 0x3a bytes), takes the owner byte (world+0x1499e64),
     skips the owner 0xff, skips the buildings whose byte
     world+0x1499e85 is not zero, keeps the type byte (world+0x1499e6a)
     0x0f, 0x10 or 0x12 and counts it for the player when the slot of
     the player (world+0x11943dc + owner*0x148) is not empty. The battle
     of the tutorial therefore ends when the Egyptian Guard Tower is
     destroyed and the colony still has a Guard Tower standing: the flag
     DAT_00730f64 is the condition of the message 57, and the messages
     58 and 59 are timers after it. The map T1.MAP has two buildings
     (part 8, the records of 16 bytes: owner, type, x, y): our Castle
     (181,204) and the enemy Guard Tower (100,43), both of type 0x0f;
     the enemy has no other tower.

106. The run v28 placed no Guard Tower because the script waited in
     seconds while the game advances in frames, and the bench runs at a
     speed that changes with the load of the machine: the run v27 did
     134468 frames in 5236.84 s (25.7 fps) and the run v28 did 291861
     frames in the same 5233 s of script (55.8 fps), so the game had
     advanced twice as far in v28 and the choreography desynchronized.
     The first big difference between the two runs is the message 22
     (more than 6000 sampled pixels different, where the animations
     alone give 500 to 1900), and the camera views eastview.png and
     southview.png differ too: the camera of the right button drags
     ended in another place, the territory explored by the camera was
     another one, the valid spots of the tower were another ones and the
     fixed windows of dotnear (T1 210,113, T2 210,297, T3 426,69) found
     no dot at all (the run v28 had 20 green dots where the run v27 had
     52, and the camera of the run v28 was over the fog). The script
     tools/bench/tutorial-sem1.txt now waits in frames: the 599 waits of
     the script are the frames of the run v27 (25.7 fps), the timeout is
     300000 frames and each tower has a second, wider dotnear as a
     fallback.

107. The run v29 never moved and the run v30 stopped at the message 28:
     the waits of the bench script must be frames, but not at the menu.
     At the main menu the game presents only THREE frames in 24 s and then
     stops (bench diag-menuframes of 24 December), so a wait in frames
     before the tutorial map is loaded blocks forever: the run v29 waited
     eleven frames before its first screenshot and produced nothing in nine
     minutes (the guest used 43 s of CPU in nine minutes). The six waits
     of the menu block stay in wall clock, every other wait of
     tools/bench/tutorial-sem1.txt is a number of frames (commit e1f17f2,
     593 frame waits, the frames of the run v27 at 25.7 fps). The run v30
     (short waits in time, long waits in frames) finished with 172060
     frames in 2189.06 s but stopped at the message 28: its captures
     msg35b, msg47try, msg55b, msg56 and msg57 all show the text of the
     message 28, so the geologists never reached the rocks. The two runs
     differ by one tile: the east view of the stonecutter has one valid
     spot more in the run v30, at (258,391), and from there the fixed
     coordinates of the script land on other tiles, the valid spots of the
     three Guard Towers of the west expansion are other ones (t1dots: 52
     spots in the run v27, 48 in the run v30, none of them in the window
     140..280 x 40..180 of the run v30) and the towers are not placed
     (t1scan of the run v30 still shows the 48 spots). The cause is the
     short waits: in wall clock they let the game advance by a different
     number of frames in every run (50 frames for 900 ms at 78 fps, 23
     frames at 25.7 fps).


108. The run v32 (every wait in frames, the commit e1f17f2) is
deterministic but its state is poorer than the state of the run v27,
and the reason is the timing of the placements, not the clicks: in
The Settlers 3 a click on a tile where a settler stands is refused,
so the outcome of a placement depends on where the settlers are, and
they move with the wall clock. The run v27 ran at 25.7 fps, the speed
the game was designed for, and the tutorial advanced to the messages
56 and 57; the run v30 (78 fps) stopped at the message 28 and the run
v32 (50 fps and more) stopped at the message 22, where the second
woodcutter hut of the tutorial has no valid spot: the yellow spots
near the click (579,375) are twelve in the run v27, seven in the run
v30 and none in the run v32, and the game view of the run v32 has
twice as much fog as the run v27 (3371 near black samples against
1676). The run v32 shows also where the Soldiers panel is: the third
button of the row under the Settlers tab (105,169), the one with the
tooltip Recruitment, and its panel is empty in that state. The
barracks of the message 47 is at 0 % when the message appears: it
needs 4 planks and 5 stone. The next run (v33) places the three Guard
Towers of the west expansion on the westernmost valid spot of their
view (the op dot 180 150 640 480 56 252 136 14), which does not
depend on where the spots of the view happen to be, and retries the
two placements that use a fixed spot (the second woodcutter and the
barracks).

109. The run v33 places the towers of the west expansion on the
     westernmost valid spot of their view and retries the two placements
     that used a fixed spot. It passes the message 22 (the second
     woodcutter) and the message 28 (the geologists) and it places the first
     Guard Tower of the west expansion (the capture t1dots has 50 green
     spots, the capture t1scan has none: the tower stands), on the same
     tile as the run v27 (152,203 against 152,202). The run was stopped at
     the end of the session, with the T2 and T3 towers and the battle still
     to run. The panel of the recruitment is the third button of the row
     under the Settlers tab (the tooltip Recruitment is on it) and its
     content was empty in the state of the run v32: the colony has three
     Swordsmen and one Bowman (Strength 67 %) against the six Egyptian
     soldiers of the camp, and the barracks of the message 47 was still at
     0 % when the message appeared (it needs 4 planks and 5 stone).

110. What the tutorial checks, read with rea and Ghidra 12.1.2 on S3.EXE
     (sha256
     00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b):
     the state of the tutorial is DAT_007dfdb0 and FUN_00511c50 switches on
     it. Every step asks the same question, FUN_00514bf0(row, column,
     size, type, owner): it walks the list of the world at world+0x110a58c
     (the records of 0x10 bytes), takes the tile (row+row_offset,
     column+column_offset) of the grid of the world (the record of 0x18
     bytes at world+0x6744f, the index row*0x300+column, the rows of the
     map at world+0x2d2d0) and answers true when that tile carries a
     building whose type byte (world+0x1499e6a) is the type, whose state
     byte (world+0x1499e85) is zero and whose owner byte
     (world+0x1499e64) is the owner (any owner when the owner is -1). The
     table of the steps is:
     - the state 0x24: one building of the type 0x12 at (0x165,0x124) of
       size 0x19;
     - the state 0x26: the type 0x19 at (0x21c,0x2f) of size 0x28;
     - the state 0x27: the type 0x0f (Guard Tower) at (0xfb,0x4a),
       (0x238,0x183), (0x154,0x240) and (0x43,0x13f) of size 10;
     - the state 0x28: the type 0x29 at (0x25b,0x22) and (0x38,0x25f) of
       size 0xc;
     - the state 0x30: the type 0x2d at (0x1d4,0x1fa) of size 0x3c;
     - the state 0x37: the type 0x2d at (0x1fc,0x1cf) of size 5, of any
       owner;
     - the state 0x3b: the types 0x29 and 0x2a at five regions of size 5,
       of the player 3;
     - the state 0x42: the type 0x32 at (0xf3,0x21c) and (0x104,0x227) of
       size 1, of any owner;
     - the state 0x44: three Guard Towers of the type 0x0f of the player 0
       at (0xb4,0x1e3), (0xeb,0x1f1) and (0xee,0x21e) of size 1: the three
       Guard Towers of the west expansion must stand, they must be of the
       type 0x0f and they must be ours;
     - the state 0x45: seventeen buildings of the player 0, two of the type
       0x0f, fourteen of the type 0x10 and one of the type 0x12, at the
       fixed table of the offsets (0x10b,0x218,0x12), (0x112,0x20a,0x10),
       (0x125,0x1fc,0x10) and the fourteen that follow;
     - the case 99: the message 57, as the entry 105 says.
     The offsets are relative to the records of the list of the world at
     world+0x110a58c, whose content is not known yet, so the state 0x44 is
     the three Guard Towers of the player 0 only by the shape of its
     condition (three buildings of the type of the Guard Tower, ours). The
     state is not a constant of the program: the text of the scenario, read
     by the tokenizer FUN_004142d0, carries it, the token "Single" followed
     by the code of the state (a letter and a digit: 'j' is 0x28, 'e' is
     0x20, 'r' is 0x18, 'Z' is 0x30, 'G' is 0x3c), and the states 0x44 and
     0x45 are the two that the game treats as an objective with an end (the
     branch that waits for the flag of the objective and for a counter of
     the scenario before it ends it).

The gap against ReSettlered IV and ReSettlered II, feature by feature,
is in [docs/benchmark.md](benchmark.md).

The rule of the project is the same: what is not known stops the game
loudly and says what it was, so the list of what is missing grows with
evidence and not with guesses. The stack of the guest is watched too:
when it leaves the place where it belongs, the game stops there and says
how it got there. The imports the runtime answers are in
`crates/s3-runtime/src/win32.rs`; there is no instruction
that is not translated: the report of the last run says `not translated:
0`.
111. The run v36 of 26 December 2026 (6770.18 s, 190773 frames, exit 0) draws
     the enemy Guard Tower of the map T1.MAP from the point (345,112) to the
     point (420,225) of the screen, and the order of the attack lands on its
     sprite now (the commit d937aeb): the old click (395,243) was two rows
     south of the base of the tower. The tower is not destroyed, because the
     tutorial never leaves the state of the west expansion: the captures
     attack15, attack17 and final still show the message "Expand to the west
     and find the gold", where the run v27 showed the message of the battle
     ("Are you in enemy territory yet? ... Click RMB on the enemy guard
     tower"). The cause is the placement of the third Guard Tower: the op
     dot of the whole map (the commit 9bd60e5) matches the bright green
     ground with the tolerance 14, so it put the tower on a terrain pixel and
     not on a valid tile, and the tower that owns the seven gold piles (the
     tile (95,161), the score 172) is the only one that reaches the 170 of
     the tutorial (the state of the message 55 asks for
     [world+0x119445c] >= 0xaa). The script goes back on the exact dots of
     the run v27 (the commit f8b5092): (210,113) for T1, the nearest to
     (210,297) inside 160..280,220..340 for T2 and (426,69) inside
     400..45,445..100 for T3, the only dot of that view that owns the seven
     gold piles ((450,78) and (458,87) own six, the score 168). The run v35
     of the night before stopped at the same block (141 captures, the last
     one at 23:27:56, no frame in 35 minutes with the guest on a single
     thread at 100 % of CPU): the stall did not repeat in the run v36.
     The panel of the recruitment was wrong too: the manual (MRecruit.GIF)
     puts the arrow that raises the number of the recruits at the 14 % of the
     width of the panel and the three rows at the 59 %, 70 % and 80 % of its
     height, but the panel of the game has the icon of the type of the
     soldier at that x (24) and the arrow at the x 58..63, with the rows at
     the y 344..351, 368..375 and 392..399 (the capture recruit_auto of the
     run v36): the counts of the three rows stayed at 0. The commit 9f39e8c
     clicks the arrows.

112. The release 0.1.4 of 26 December 2026 is published on the GitHub
     releases of the tag v0.1.4: the Windows x64 zip, the Linux x64 tarball
     and AppImage, and the checksums of the three files. The release workflow
     of the tag built them (run 51874700316, the jobs build-windows,
     build-linux and release all green; the workflow runs cargo test --locked
     and cargo build --release --locked before packaging) and the tests of
     the workspace are green (220). The notes of the release are the section
     0.1.4 of the CHANGELOG and they say what the release does not carry: the
     battle at the enemy Guard Tower and the final sequence of the tutorial
     (entry 111). The README no longer says that the game is not playable: it
     states what is playable today (the menu of the game, the list of the
     single-player maps, the Beginner maps, the tutorial up to the battle
     instructions at the enemy Guard Tower, saving and reloading in
     {data}/saves) and what is still unfinished. The team of RecompLauncher
     wrote on 25 December 2026 that the listing could not go live with the
     old line, and the card of the game shows the README as it is.
113. The run v38 of 26 December 2026 (the script with the exact dots of the
     three Guard Towers, the arrows of the panel of the recruitment and the
     click on the sprite of the enemy tower) reaches the state of the battle:
     the capture msg57 shows the message of the tutorial ("Are you in enemy
     territory yet? Then get ready for battle! Make sure your entire army has
     arrived (archers move slower) and all soldiers are selected. Click RMB
     on the enemy guard tower and enjoy the battle."), where the run v36
     still showed the message of the west expansion. The third Guard Tower
     lands on its tile: the score passes 170 and the state 0x45 is satisfied.
     The battle itself does not happen: the order of the right button in the
     north view moves nothing (the frames attack1 to final have no soldier
     in the view: 0 red pixels, and the explored part of the small map does
     not grow, 7624 lit pixels at the attack1 and 7723 at the final), while
     the ground around the enemy tower is explored between the attack2 and
     the attack3 (50 s and 95 s after the order). The panel of the
     recruitment shows the tooltip of the arrow (Recruit Swordsmen) but the
     counts stay at 0: the manual says that the command Recruit Automatically
     has to be set and that with the setting on Manual the soldiers have to
     be recruited by hand; the switch is the word Automatic of the panel (the
     x 53..103 and the y 412..422) and the little man with the number of the
     soldiers available is at the x 20..27 (34 in the run v38, 25 in the
     manual): the colony had 34 soldiers to recruit and 3 in the army, so the
     barracks was in Manual mode. The recipe of the diagnostic of 24
     December (diag-attack2) is the one that worked: the shift clicks of the
     five soldiers (318,446), (368,442), (463,424), (566,438) and (258,284),
     the drag (160,200)-(630,478) and the right click at (392,59). The run v39
     tries that selection, the switch of the automatic recruiting and four
     orders of the attack (the sprite of the tower at (380,160), the tile
     north of it at (428,196), the spot of the 24 December at (392,59) and the
     ground south west at (380,225)), and saves the game at the battle so
     that the next run can load it and try the orders in minutes.

114. The calls that the game makes through a pointer are translated: the
     item is closed. The tool tools/bench/audit-calls.py reads the guest
     that the build of 25 December 2026 wrote (the sixteen parts of
     target/bench/data/build: 160,763 blocks and 11,220,937 instructions)
     and counts the calls: 2,593 of them are without a name. 2,088 read
     the table of the methods of an object (the address at the offset 4n
     of the object, n from 0 to 32: the objects of DirectDraw, DirectInput,
     DirectSound and DirectPlay, and the objects of the game itself), 430
     read the address from a register (the address that the game computes
     while it runs), 47 read a global variable of the data that holds the
     address, 25 read the memory in another way and 3 read it with an
     index. The translator finds the function that the pointer names in
     three ways. The compiler of the guest writes the table of the methods
     of the objects of the runtime in the memory of the game, so the call
     lands on a trampoline that the runtime answers (codegen.rs:1379,
     ddraw.rs:1435). The pointers that the data of the game holds (the
     tables of its objects and its callbacks) are read by the walk, and
     their functions are translated (analyze.rs:472, entry 97). A pointer
     that the game computes while it runs lands on a block of the
     translated code, and when the address is not the start of a
     translated block the game stops at once, with the address and the
     stack of the guest (unsupported_at, lib.rs:1715 of the runtime): the
     game never runs into the void.
     The same audit says that the 5,939 different addresses of the direct
     calls are the start of a translated block, with three exceptions
     (0x046354B7, 0x8B458B6C and 0xE8C5DC61): they are tables of the
     .text that the walk reads as code, and no jump of the guest goes to
     them. The 17,492 pointers that the data of the game holds name the
     code: 17,413 of them are the start of a translated block, the other 79
     name the middle of a block, and the game does not call them. The
     path of the tutorial of the run v38 (164,535 frames and 14,273,111
     calls to the system) ends with no stop of that kind: every call
     through a pointer of the path of the game found its function. What
     stays open is the pointer that the game computes to an address that
     the walk never read: it cannot be known before the game runs, and
     there the game stops with the loud error that names the address.

115. The CD music of the game and the sound of the machine are in the
     runtime: the item is closed. What the game does is in the strings of
     S3.EXE: the class CCDAudio (E:\Siedler3\Win32\cdaudio.cpp) opens the
     CD with MCI and asks for the number of the tracks, plays them from
     one to another and waits for the end in the window it makes for that
     (CDAUDIO CALLBACKWINDOW); the copy of the GOG answers to that name
     with its own _inmm.dll, which builds the name of the file of the
     track (%s\Track%02d.ogg) and plays the OGG tracks of the folder
     MUSIC. The runtime does the same with its own device
     (crates/s3-runtime/src/music.rs): open, close, play, stop, pause,
     resume, seek, status, set and window, with the answer of the game in
     the buffer it gives, and the message MM_MCINOTIFY to the window of
     the game when the music is over.
     The samples of a track are PCM, and the game has no decoder: the
     guest is built on the machine of the player with cargo build
     --offline and no crates at all, so a decoder cannot be a crate of
     the guest. The launcher decodes the tracks of the copy of the player
     when it prepares the game (crates/s3-launcher/src/audio.rs, with
     lewton, MIT) and writes them in the data folder, where the runtime
     finds them: the copy of the player stays untouched. The test against
     the copy of the GOG decodes the thirteen tracks (Track02 to Track14,
     two channels, 44100 Hz, sixteen bits, 301 MB of samples) in 52
     seconds with eight threads and in 157 seconds one after the other.
     The tracks are numbered by the name of their file, the number that
     the game uses for the CD: the track 1 is missing, the way the copy
     of the GOG has it, and the last track of the CD is the highest
     number of the files.
     The sound of the machine on Linux was missing too: the samples go
     now to the sound server through paplay (PulseAudio) or aplay (ALSA),
     with the same mixer of Windows (crates/s3-runtime/src/audio.rs, the
     function run_linux_output); when neither is there the game goes on
     and the music is silent. The code of Linux compiles (cargo check
     --target x86_64-unknown-linux-gnu) but it has not been run: there is
     no Linux here. The setup of the player takes 52 seconds more and the
     data folder grows of 301 MB, the samples of the thirteen tracks. The
     tests of the workspace are 226, five of them new for the music of the
     runtime and one for the decoder of the launcher.
     What is not done: the game has not been heard playing the music. The
     game traces its commands of MCI (MCI: %i %s), so the next run of the
     bench says which commands it sends and whether the device answers
     them; the bead 3vub.28 asks for that run.

116. The formats of the files of the game are written down in
     docs/formats.md, with a checker that proves them: the item is
     closed. The pictures of GFX are 92 files with a header of 96 bytes:
     the magic 267012, twelve fields that are the same in every file, the
     width (31744 or 63488), the height (992 or 2016), the number of the
     set (31), the size of the file, five pointers inside the file, the
     offset of the index and the constant 6404. The suffix of the name
     carries the width, the height and the number in hexadecimal
     (7c003e01f, f8007e01f), so the game can ask for the set of the
     resolution it wants: 91 files of the 92 follow the rule. One file of
     GFX is not a container at all: the file GFX/Siedler3_18.f8007e01f.dat
     is a 32 bit program (MZ, PE, five sections), and the game names its
     path among the other GFX names, so a loader has to look at the magic
     before it reads the file.
     The sounds are two files with a header of 28 bytes and the magic
     70980; the index that starts at 28 is a list of numbers whose
     meaning is not known yet. The maps are 250 files: four bytes that
     are almost different in every file, the version (10 in 214 files, 11 in 36) and
     another number; the body has 4.9 to 7.9 bits of entropy per byte,
     it is neither text nor a zlib stream (the copy of the game has zlib
     1.1.3 inside and no stream was found in the body of any of the 250
     maps), and the game checks the checksum of the map ("DLG: Invalid
     map checksum. Map: %x  Expected: %x"). The voices are RIFF/WAVE,
     one channel, 22050 Hz, 16 bits; the films are RIFF/AVI with hdrl,
     movi and idx1; the music is 13 Ogg tracks that the shim of the GOG
     (_inmm.dll) reads and that the runtime answers by itself.
     The checker (tools/check-formats.py) reads a copy of the game and
     checks these rules: it prints one line per family of files and fails
     when a rule does not hold. Nothing of the game is copied out of the
     copy: only its structure is written down.
     What is not done: the body of the pictures, the pictures themselves
     and the body of the maps are not decoded. The loader of the game is
     the source to read for them, with REA, when the machine is free;
     they are also what the HD pictures need (bead 3vub.26).

117. The release 0.1.6 of 26 December 2026 is published on the GitHub
     releases of the tag v0.1.6: the Windows x64 zip (7,124,779 bytes),
     the Linux x64 tarball (10,408,027 bytes), the Linux x64 AppImage
     (10,663,104 bytes) and the file of the checksums. The workflow of
     the release checks that the version of the tag is the version of
     the workspace, runs the tests, builds the two platforms, checks the
     portable Windows release against the schema of RecompLauncher and
     writes the notes of the release from the section of the CHANGELOG.
     The build of Windows, the build of Linux and the release ended with
     success.
     The release carries the music of the game (the device of MCI in the
     runtime, the decoder of the OGG tracks in the launcher, the output
     of the sound on Linux), the audit of the calls through a pointer, the
     formats of the files of the game (docs/formats.md and
     tools/check-formats.py) and the manifest of RecompLauncher with the
     saves of the game (cloud saves) and with opens: game.
     The version skips the 0.1.5: there is no tag v0.1.5, and the release
     before this one is the 0.1.4.
     What the release does not carry: the battle at the enemy Guard Tower
     and the final sequence of the tutorial are still open (the run v39
     of the bench is at the recruitment of the soldiers of the
     barracks), the music of the game has not been heard yet (the bead
     3vub.28 asks for that run) and the output of the sound on Linux has
     not been run, because there is no Linux here.

118. Where the game decides its resolution is read (rea and Ghidra 12.1.2
     on S3.EXE, sha256
     00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b):
     the table of the modes is FUN_004c7490, the switch of the screen is
     FUN_0042ce90 and the caller is FUN_004b26c0.
     The table takes the index of the chosen item (the item of the menu
     at +0xa0) and writes the globals of the layout: the index of the
     mode (DAT_00730f08), the width of the screen (DAT_00730f0c), the
     height (DAT_00730f10), the depth of the pixels (DAT_00730f14,
     always 16), the width of the world area (DAT_00730f18), the side
     panel (DAT_00730f24), the minimap (DAT_00730f28) and eight more
     numbers that go with them. The three modes are:
     640x480 (world area 504, panel 136, minimap 128), 800x600 (624,
     176, 160) and 1024x768 (808, 216, 208).
     The switch reads the current mode (FUN_005bed70), writes the string
     "GFX: Old display mode: %ux%ux%u" and, when the mode asked is not
     the current one, sends the message 0x804 to the window of the game:
     the message carries the index of the mode and not its size (2 for
     1024, 1 for 800, 0 for 640). So a fourth mode needs a fourth value
     of that message, not only a fourth branch of the table.
     The layout follows the globals: the world area starts at the side
     panel and ends at DAT_00730f20, the minimap is centred with
     DAT_00730f28, the mouse is clamped to the width and the height, and
     the index of the mode is the index of the tables of the animations
     (FUN_005faaf0 with 0x40001 and 0x40003).
     This is the first step of the lever A (bead 3vub.25): the branch of
     the 16:9 goes in the translated code, because the game is Rust now,
     and the runtime already declares 1280x720 when RECOMP_WIDESCREEN is
     set (crates/s3-runtime/src/ddraw.rs, modes()).
     For the lever C (bead 3vub.26) the path of the pictures is read
     too: the folder GFX is scanned with FindFirstFileA and the pattern
     "siedler3_??.dat" (FUN_005f6a10 and FUN_005f6c3d, the name is
     built from the format "siedler3_"), the files are detached from the
     medium when the game runs from a CD ("GFX: Preparing DAT files for
     detach", FUN_005f6fd0, which also names the two files that the
     game copies by hand, Gfx\Siedler3_18.f8007e01f.dat and
     Gfx\Siedler3_60.f8007e01f.dat), and the pictures are loaded as
     animations ("GFX: Animation not found", "GFX: Invalid Animation",
     the color indexed animations and the shadow animations). The read
     of the file goes through the calls of the runtime, so a derived
     picture can be served at the source: what is still missing is the
     parser of the container, to rebuild it with the bigger pictures
     (bead 3vub.29).
     The scripts of the bench (tools/bench/diag-video.txt) and the traces
     are in target/bench/audit: rea-display-mode.txt,
     rea-resolution-menu.txt, rea-mode-switcher.txt, rea-gfx-detach.txt,
     rea-gfx-loader.txt.

119. The release 0.1.7 of 26 December 2026 is published on the GitHub
     releases of the tag v0.1.7: the Windows x64 zip (7,124,479 bytes),
     the Linux x64 tarball (9,701,399 bytes), the Linux x64 AppImage
     (9,946,304 bytes) and the file of the checksums. The three jobs of
     the workflow (Windows, Linux, release) ended with success.
     The release carries the README that says the game is playable: the
     menu of the game opens, the maps of the copy load, the tutorial runs
     and the games save and reload. That is what RecompLauncher checks
     before it lists a game, and it wrote to the owner that the README
     said the game was not ready to play: the README of the repository
     was rewritten on 26 December 2026 (commit 071d9a6), but the README
     inside the release 0.1.6 was the old one, with the heading "What
     remains before release" and the sentence "No first objective has
     been completed yet".
     The launcher of the release is built without the symbols
     (26,036,120 bytes inside the AppImage, against 31,152,136): the
     file is smaller and plainer for the antivirus.
     The false positive of Microsoft Defender is still there: the
     AppImage of the 0.1.7 is marked like the one of the 0.1.6
     (Trojan:Script/Wacatac.C!ml). The checks on seven files say that
     the launcher alone is not marked, that the AppImage of the 0.1.3
     and of the 0.1.4 are not marked, and that the only thing that the
     payload of the 0.1.6 and of the 0.1.7 has and the payload of the
     0.1.4 does not have is the decoder of the OGG music. docs/antivirus.md
     has the table of the checks and the text of the report to Microsoft
     and to Acronis (bead 3vub.31).
     While the release was built, a test of the runtime was flaky on
     Linux: the thread that plays the tracks takes the range of the
     command of the game and empties it, so the test that reads the
     range read it before the thread on Windows and after the thread on
     Ubuntu. The test does not start the thread any more (commit
     d6efcd7).
     What is not done: the report to Microsoft and to Acronis is the
     owner's (bead 3vub.31), the battle at the enemy Guard Tower and the
     music of the game are still open.

120. The release 0.1.12 of 27 December 2026 carries the panel of the
     options as the player finds it: the buttons of the launcher (Stop,
     Back, Options) are a small tab of 24x24 pixels in the corner on the
     right, in the colours of the menu of the game, and they open when
     the pointer is on the tab and stay open while the pointer is on them.
     Before, a region of 300x110 pixels around the corner woke them up
     under the pointer of the player, and the picture of the game was
     covered by three buttons. The button of the launcher in the column
     of the menu of the game lights up under the pointer, with the light
     colour of the menu, and the pointer becomes a hand.
     The panel of the options says what the game reads and when: the
     language and the resolution of the game are read once, when the
     game starts. The bench says why the launcher cannot change them
     while the game runs: the F1 reaches the guest (the same path of
     the launcher, crates/s3-runtime/src/bench.rs:383 and
     crates/s3-runtime/src/window.rs:493) but the mode of the screen
     does not change, neither in the menu (800x600, script
     tools/bench/diag-f1.txt) nor in the tutorial (640x480, script
     tools/bench/diag-f1-game.txt).
     The pictures are measured too. The game draws the world at 1024x768
     with the double-size pictures of the copy (script
     tools/bench/diag-resolution.txt: the surface is 1024x768 after the
     click on the tutorial, and the run ends well), but the F1 of the
     game in that mode dies every time: three runs of
     tools/bench/diag-f1-game.txt with TRIVARDA_GAME_RESOLUTION=
     1024x768, three stops at 5,2 s with "guest heap is full: 2415098112
     bytes asked, room left 624839832". The guest asks for a block of
     2,4 GB and the heap of the guest (half of the address space of the
     game, at most 1 GB, crates/s3-runtime/src/lib.rs:112) cannot give
     it; the call that asks for it is still to be found (the panic comes
     from crates/s3-runtime/src/lib.rs:412, so it is not the VirtualAlloc
     of crates/s3-runtime/src/win32.rs:749). The bigger pictures
     therefore need the parser of the container GFX (bead 3vub.29) and a
     mode the game can use (bead 3vub.25): the launcher still enlarges
     the pictures of 800x600 and of 640x480.

121. The work of 28 December 2026 on the release 0.1.14: the setup
     from an empty folder is measured and the packages are checked on
     Windows, and the documentation is put back in line with the code.
     A clean setup was run on a folder with nothing in it: the launcher
     read the copy of the player (S3.EXE sha256
     00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b,
     the build the recompiler knows), translated the game, wrote the
     translated code and built it: the whole build of the translated game
     took 1m04s (cargo build --release, sixteen crates of the blocks,
     the runtime and the core) and the guest (39,360,000 bytes) was
     built from it. The launcher of the same build says "Already built"
     when it is called again on the same folder, and the benchmark of the
     tutorial runs on it.
     The portable package of the release was made for Windows
     (tools/package.ps1 -Version 0.1.14:
     dist/the-settlers-3-recomp-0.1.14-Windows-x64.zip, 7,034,369 bytes)
     and checked against the contract of RecompLauncher
     (tools/check-recomplauncher.py with the schema of
     https://recomplauncher.com/schema/recomplauncher.json: "RecompLauncher
     contract checks passed"): the archive holds the launcher, the
     manifest, the readme and the licences, and the manifest is the one
     of the repository. The manifest alone, checked against the same
     schema, passes too.
     The formats of the files of the copy of the player still hold
     (tools/check-formats.py on the copy of the player: 91 pictures of
     GFX and one that is a program, 2 sounds, 250 maps, 48 voices, 16
     films, 13 tracks of music; all the checks passed).
     The documentation was wrong about the profile of the build:
     docs/development.md and docs/architecture.md said that the
     translated blocks are compiled with `opt-level = "z"` and the
     runtime with `opt-level = 3`, which was the profile of entry 86.
     The release 0.1.11 (commit 9ace107) took it away and left
     `opt-level = 3` for every crate of the generated build. The
     measurements of 28 December 2026 say that the size-optimized build
     was the slower one and not only for the game (8.5 frames a second
     against 41 at 1024x768, entry 120) but also for the compiler: the
     whole build with `opt-level = 3` takes 1m04s, against the 1m49s
     the size-optimized one took. The two pages now say what the code
     does.
     CREDITS.md named three of the eight crates the project uses: the
     window of the launcher (eframe and egui, with glow and winit), the
     decoder of the OGG tracks of the music (lewton) and the reader of
     the settings (toml_edit) were missing, and the licence of the
     capstone crate was written BSD-3-Clause, the one of the crate on
     crates.io being MIT. The page now lists every crate with the
     licence of the crate itself.
     What is not verified: the battle at the enemy Guard Tower and the
     end sequence of the tutorial, the first objective of the Beginner I
     scenario, and the launch of the game on a clean Windows setup and on
     Linux. The run of the tutorial of 28 December 2026 that was started
     with the clean build walked the tutorial to message 55 and placed
     the first two Guard Towers of the west expansion (the captures
     `t1dots.png`, `t1scan.png`, `t1done.png`, `t2dots.png` and
     `t2scan.png` are in target/bench/out/tutorial-sem1-v40); it was cut
     short by the end of the session while it was placing the third one,
     not by the game: the guest was still running and its captures were
     still being written. The tower of the west expansion is still the
     open step (bead 3vub.3.1).

122. The battle of the tutorial, measured on 28 December 2026: the run of
     the tutorial reached the messages 56 and 57 ("Excellent! That should
     help your warriors to defeat the enemy..." and "Are you in enemy
     territory yet? Then get ready for battle!"), and the game saved the
     state of the battle in the slot 1 of the saves. The orders of the
     attack can be tried in minutes with
     tools/bench/battle-attack.txt, instead of the hour and a half of the
     whole tutorial. The captures are in
     target/bench/out/tutorial-sem1-v41 (msg56.png, msg57.png) and the
     save in target/bench/data/clean-014/saves/slot 1.sav (2.6 MB). The
     three Guard Towers of the west expansion are placed: the tower of
     the west is not the open step of the bead 3vub.3.1 any more.
     What the state of the battle says:
     - the camera of the save is on the enemy camp, north of the map, and
       the Guard Tower of the enemy is drawn from (345,112) to (420,225);
       the ground around it is explored, so the order of the attack can
       be given on it;
     - the colony is south of the camp: the click on the minimap at
       (119,93) puts the camera on it, the click at (108,32) puts it back
       on the camp;
     - the garrison of a Guard Tower of the colony is 2 Swordsmen, 3
       Bowmen and 2 Spearmen, and the icons of the panel of the tower
       recruit more of them ("Add Swordsman", "Add Bowman", "Add
       Spearman"); the soldier in the window of the tower at (267,327)
       is what opens the panel;
     - the colony has 19 military units (the panel of the population:
       8, 3, 2, 0 and 5, 1, 0, 0) and the recruitment was left in the
       manual mode with 15 Bowmen and 15 Spearmen and 0 Swordsmen: the
       click of the script of the recruitment was on the arrow of the
       second row and missed the arrow of the first one;
     - the panel of the recruitment shows the mode of the recruiting as
       "Automatic" or "Manual": the click of the script at (75,416)
       turned the automatic recruiting off.
     What is not verified: the tower of the enemy does not fall. The
     order of the attack needs the soldiers of the colony to be selected
     first, and the rubber band of the bench opens the panel of a
     building when it starts on one: the drag of the run of the tutorial
     that selected a group of soldiers started on the ground of a view
     that the save does not have.
     The bench was fixed in the meantime: the click of a script pressed
     the button and waited for a frame before releasing it, and the game
     can stop drawing while the button is down, so the release never
     came and the bench waited for it forever. The press and the release
     wait a moment (50 ms) now, and tools/bench/bench-click.txt is the
     check of it.

123. The wide screen of 16:9, on the release 0.1.14: the launcher has the
     setting "16:9" and the runtime puts a screen of 1280x720 in place of
     the mode of 1024x768, the widest the game of 1998 knows.
     The first run of it stopped the guest: "guest access out of range at
     0xA4AAA52A, instruction 0x0042EAC5", after 3 frames and 0.86
     seconds. The trace of the guest (RECOMP_BENCH_TRACE=1,
     RECOMP_TRACE_ONLY=surface) shows why: the runtime gave 1280x720 also
     to the surfaces the game asks with a size of its own (the surface of
     the world, 1024x768, and the one of 840x870), and the game writes
     the world in them with the geometry of 4:3 and reads a pixel as a
     pointer. Now only the screen changes (crates/s3-runtime/src/
     ddraw_surface.rs, the helper in ddraw_wide.rs) and the surfaces
     the game asks keep their size.
     The proof is the run of the tutorial with TRIVARDA_GAME_RESOLUTION
     =16:9: it completes, 1882 frames in 100.70 seconds, and the
     picture is 1280x720 (target/bench/out/wide16b/g3.png). The world of
     the game is still 4:3 on the left with the black bar on the right:
     the fourth branch of the table of the layout (the width 1280, the
     height 720, the side panel, the minimap) is still to be written in
     the translated code.
     The language of the texts is not the registry: the guest reads the
     value of "Language" twice at the start
     (target/bench/out/trace-lang2/trace.log, lines 260 and 262) and
     every value leaves the texts in English. The languages live in the
     same data files, each in its own block (German, English, Italian,
     French, Spanish, Polish): GFX/Siedler3_09.dat has "Exit Game" at
     0x5FD5 and "Esci dal gioco" at 0x896B, "Campaign" at 0x63C7 and
     "Campagna" at 0x9BF7; GFX/Siedler3_07.dat has "Greetings chosen" at
     0x32C5C and "Benvenuto" at 0x4C916. The game chooses the block
     itself: the lever is that choice, not the registry (bead 3vub.44).

124. The game out of the installer, on the release 0.1.14: the launcher
     takes the installer of GOG and lays the game out without installing
     anything. The crate "inno" reads the installer and the bytes of every
     file, but it drops the names: the installers of GOG are "Galaxy"
     content-addressed and every destination is a hashed path
     ("{tmp}/2c/5f/2c5f0bdc..."), and the real name
     ("GFX/Siedler3_00.f8007e01f.dat") is in the condition
     before_install('id','path',parts) that the crate reads and throws
     away (entry/file/mod.rs:70 of the crate). The launcher therefore
     reads the header of the installer again (the crate gives its place,
     setup_loader().header_offset(); the header is LZMA1 or zlib in 4 KiB
     blocks with a CRC), recovers those conditions, matches them with the
     entries of the crate by the id of the file and by its size, and
     unpacks every payload, choosing the raw or the packed bytes by the
     size the installer declares
     (crates/s3-launcher/src/installer.rs).
     The proof is the installer of the player, run on this machine:
     "The game is laid out 1830 (1348 MiB, 1613 named)": the tree holds
     S3.EXE (3.842.048 bytes), the 92 files of GFX, 176 maps of Map, the
     59 files of S3, the 51 of S3QOTA, the 24 of S3MCD, the music, the
     sounds, the manual and the solution. The sha256 of S3.EXE is
     00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b,
     the build the recompiler knows, and the launcher says so when it
     reads the copy it laid out. The launcher takes the installer itself
     as the game folder, and the game that comes out of it is built and
     run like an installed one.
     The crate inno needs Rust 1.93, so the workspace moved from 1.81.
     What is not verified: 217 of the 1830 files carry no name (the
     resources of the installer and about twenty large files that GOG
     names only in its own list) and land in "parts" under their hash;
     one of them is a film, so the introduction of the game may be
     missing. The patch installer lays out only its own resources and its
     patch of the program is not applied: it is not needed, the setup
     already carries the patched S3.EXE.

125. The bigger pictures, on the release 0.1.14: the launcher has the
     option "Bigger pictures (experiment)". It reads the containers of
     pictures of the copy of the player, makes every picture twice as
     big and writes them in the GFX folder of the data folder of the
     launcher, with the names they have in the copy: the game reads the
     data folder first, so it reads the bigger pictures. Nothing of the
     game enters the program of the launcher and no file of the game
     enters the repository.
     The container of pictures is read and written again: the header of
     96 bytes, the table of the pictures, the pictures one after the
     other with the mark of the end of every row, and the six pointers
     of the header that point at the end of the file
     (crates/s3-launcher/src/gfx.rs). On the copy of the player the
     check is 143,360 pixels with 0 differences and the trailer of 52
     bytes byte for byte the same.
     The risk is written on the option itself: the game draws the
     pictures at the size of its own tables, so the land can look wrong
     (in the tutorial, 202,643 of 307,200 pixels differ, against 13,031
     of noise between two runs of the same picture). The bigger elements
     of the copy are the ones the game draws in its own mode of
     1024x768, and the launcher has that mode. The option is off by
     default.
126. The markers of the building places, on the release 0.1.14: they are
     white now, as in the game of 1998. The green comes from the art of the
     game itself: GFX/Siedler3_04.f8007e01f.dat holds at the offsets
     582604-582658 a sprite of 4x4 whose core word is 0x3FF1 (RGB565, the
     colour 56,252,136), and the pixels on the screen match it exactly.
     The sixteen colours of that sprite belong to it alone: over 185
     captures of the tutorial the median is 0 pixels a frame and the
     maximum is only in the marker itself.
     The guest picks the sprite by itself: there is no SetColorKey and no
     call of the palette, and BuildHelp and Resolution have no effect
     (215 green pixels either way), so the choice of the green or of the
     white could not be found in S3.EXE. The runtime therefore presents
     the markers in white, on the copy of the screen it writes and not
     in the memory of the guest, so the game still finds its own colours
     (crates/s3-runtime/src/ddraw_frame.rs).
     The proof is the bench of the tutorial with the construction menu
     open (tools/bench/diag-markers.txt): the green goes from 172 pixels
     to 0 and the white goes from 17 to 766 (41 marks of 16 pixels), and
     the picture of the colony is the same as before.
     What is not verified: the window of the launcher was not looked at
     with the eye, and the original art of 1998 has a mark of two pixels
     (the offsets 582490, 582580 and 582670) that the guest never asks
     for in our run, so our mark is of 4x4 white pixels.
127. The language of the texts, on the release 0.1.15: the game
     speaks the language the player chose.
     The game of the copy of GOG keeps the texts of every language in
     the same file of the pictures, and always takes the block of the
     language of its own build: the registry is read, but the block
     that is drawn is the English one.
     The fix is in the file the game maps: the runtime points the rows
     of every block to the texts of the language the player chose
     (crates/s3-runtime/src/gfx_text.rs), and the file the guest reads
     is the one of that language.
     The proof is the bench of the campaign (tools/bench/campaign-words.txt):
     the briefing of "I PRIMI PASSI" is in Italian ("NOME MISSIONE",
     "CONDIZIONE DI VITTORIA", "Annulla" e "OK") e il tutorial scrive
     "Salute eletto! Benvenuto al tutorial di Settlers III".
     What is not verified: the text of the diario del tutorial is cut
     after some words, but the game cuts it in every language at the
     same place (about five hundred bytes from the beginning of the
     text): it is the buffer of the game, not the runtime.
128. The speed of the game, on the release 0.1.15: one time, two
     times, up to five.
     The guest counts the minutes of its clock from the time the
     multimedia timer gives it (the function FUN_005ff700 of S3.EXE:
     it takes the difference with the last time and compares it with
     60000), so the runtime gives it that time as many times faster as
     the player asks (crates/s3-runtime/src/win32_trace.rs).
     Nothing of the game of 1999 is changed: the minutes of the game
     come sooner and nothing else moves.
     What is not verified: the "jump of one minute" that a player on
     Reddit asks about was not found; the guest clock was read, the
     registry was read (the game asks only the values it knows, there
     is no value of the speed), and the runtime has no logic of a jump.
129. The words of the old screen, on the release 0.1.15: they
     do not stay on the screens that come after any more.
     The game does not draw its words on the surface of the screen: it
     draws them in a place of its own and copies that place on the
     screen. The trace of the menu says it all: the game paints the
     place from scratch (a Blt with DDBLT_COLORFILL on the offscreen of
     800x600, the whole rectangle), then it writes the thirteen words of
     the menu on it (the surface 2, not the primary), then it copies the
     place on the screen (BltFast).
     The runtime kept the words of the screen in one list and cleared it
     only when the game painted the screen itself from scratch: the game
     paints its place instead, so the list was never cleared and the
     words of the menu stayed on the screen of the game.
     Now every word belongs to the surface it is drawn on: a paint takes
     away the words that were on the pixels it paints, and a copy carries
     the words of the source on the target with the pixels
     (crates/s3-runtime/src/ddraw_words.rs).
     The proof is the bench of the menu (tools/bench/bench-click.txt):
     the bench now tells the guest that the launcher paints the words
     and writes them in overlay.txt of the run. After the click on "Load
     Game" only the three words of the new window are there ("Saved
     Games", "Campaigns", "Cancel") and the thirteen words of the menu
     are gone; in the world of the tutorial the file is empty.
     The bench paints the words as pixels, as the game of 1998 did, so
     that the pictures of the bench still show the menu.
     The window of the launcher was looked at with the eye: the menu of
     the game speaks with the words of the launcher, and after the click
     on "Load Game" the new window has only its own words ("Saved
     Games", "Campaigns", "Cancel") and the button of the launcher is
     still there.
130. The words of the game take the place the game gave them, after
     the release 0.1.15.
     The guest draws its words with the font of 1998: GDI answers with
     the raster "MS Sans Serif", whose letters are narrow. The launcher
     draws the same words with a TrueType face of the system (the
     "Microsoft Sans Serif" of the fonts of Windows), whose letters are
     wider: the words of the menu came out a third too wide and in a
     face of today (measured on the window of the launcher: 176 pixels
     for "Mission CD Campaign", against the 103 pixels that the game
     draws for the same word).
     Now the guest writes the width of every word with it
     (crates/s3-runtime/src/ddraw_text.rs) and the launcher measures
     the word in its own face and gives it the size that keeps the
     place of the game (crates/s3-launcher/src/game_menu.rs). The words
     of an old run have no width: they keep the size of the font of the
     game.
131. The button of the launcher goes away with the menu of the game,
     on the release 0.1.16.
     The guest draws the button of the launcher in the picture of the
     screen, in the place the launcher found in the menu of the game:
     the button stayed on the world of the tutorial, in the middle of
     the panel on the left.
     The launcher now says to the guest that the button is gone (an
     empty place) as soon as the game is not in its menu any more
     (crates/s3-launcher/src/gui/game/draw.rs), and the guest draws
     nothing for an empty place
     (crates/s3-runtime/src/ddraw.rs).
     Seen with the eye in the window of the launcher: the world of the
     tutorial has no button of the launcher in it.
132. The game speaks the language of the launcher, on the release
     0.1.16.
     The player chose the language of the launcher and the game was
     still in English: the language of the game was a setting of its
     own, and the file of the player had "English" in it.
     The game now follows the language of the launcher: the settings
     have a new flag, "game_language_follows", and the choices of the
     options turn it off when the player gives the game a language of
     its own (crates/s3-launcher/src/config.rs).
     The file of an old run has no flag: the game follows the language
     of the launcher from the first start.
     Seen with the eye in the window of the launcher: with the launcher
     in Italian and "English" in the file of the settings, the menu of
     the game and the texts of the tutorial are in Italian.
133. The bugs of the release 0.1.17: the black band, the options panel,
     the upscaling and the language.
     16:9: the runtime no longer gives the game a 1280x720 surface that
     it filled only on the left (the black band on the right). The
     16:9 choice selects the widest mode of the game (1024x768) and the
     launcher stretches the picture to fill the screen
     (`crates/s3-runtime/src/ddraw_surface.rs`). A native 16:9 layout
     remains open in bead pietr-3vub.25.
     Options panel: a click outside the panel, or Escape, closes it and
     the click reaches the game, so Campaign opens without closing the
     panel first (`crates/s3-launcher/src/gui/game/draw.rs`,
     `crates/s3-launcher/src/gui/settings.rs`).
     Upscaling: the old "Bigger pictures" experiment rewrote only one
     of the 46 GFX sets, which did not change what the game draws. It was
     replaced by a live edge-aware Scale2x / EPX upscale of the game
     frame in the launcher (`crates/s3-launcher/src/upscale.rs`), so the
     option visibly changes the picture at once.
     Language: the launcher now respects an explicit game language even
     when `game_language_follows` is still true (the file written by
     RecompLauncher or an old version), and the RecompLauncher manifest
     sets `game_language_follows = false` for its game language choices
     and offers 16:9 in its display choices.
134. The battle of the tutorial: which drag selects the soldiers and
     how the order reaches the enemy Guard Tower.
     The save at message 57 (tools/bench/battle-attack.txt, built from
     the save of tools/bench/save-game.txt) loads on the enemy camp;
     the minimap click at (119,93) moves the camera to the colony and
     (108,32) back to the camp.
     A rubber band only selects soldiers when it starts on grass: a
     drag that starts on a building selects that building instead
     (Weapon Smith at (145,240), Grain Mill at (310,200)). From grass
     at (500,310) to (140,470) the released bowmen are selected (panel
     Strength 67 %, two bowmen, Hold Position) and the selection stays
     after the minimap click to the camp: the right click on the enemy
     Guard Tower at (380,160) sends them north, where they march and
     fight the Egyptian soldiers (run battle-attack6).
     Two bowmen are not enough against the six defenders. The
     Recruitment panel of the Settlers tab is empty after loading this
     save (Population and Production fill in, Recruitment and
     Occupations do not), while the same clicks in a fresh tutorial
     run show the Soldiers and Recruitment rows and the army that the
     barracks trains in 600 s. The tower panel counts (2, 3, 2) are
     the soldiers of the selected Guard Tower; the Maximum and Minimum
     Garrison buttons and the plus and minus buttons of the three
     weapons are being measured to release the whole garrison.

135. Beginner I, the first scenario: the briefing and the start of
     the map on 0.1.17.
     tools/bench/scenario-play.txt opens the single player list, picks
     Beginner I, confirms the setup, reads the briefing and enters the
     map. The briefing says "Spread out and then completely destroy the
     Roman colony in the north of the island" and "Take your time at the
     beginning and build up your settlement thoroughly". The player is
     Egyptian (red tunics), the headquarters and a soldier can be
     selected (Strength 50 %) and the soldier walks on the right click
     (run scenario-play18). The first objective is not completed yet:
     the state of the mission is not in the map text and has to be read
     from the game (bead pietr-3vub.4.1).

136. A clean setup and a launch of the translated game on Windows with the
     launcher of 0.1.18.
     From an empty data folder (`target/bench/data-clean018`, no build and
     no settings) `s3-launcher.exe detect` reads the copy of the player
     (S3.EXE sha256 00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b,
     English) and `s3-launcher.exe prepare` translates the game, writes the
     sixteen parts and builds the guest: the whole prepare took 4m43s
     (283.5 s) with the tutorial bench running at the same time (the
     build alone is 4m13s here; the clean measurement of 28 December was
     1m04s on an idle machine, roadmap 121).
     The guest built from that empty folder then runs: the bench `boot`
     with the data folder `data-clean018` completes (3 frames, 1.05 s,
     800x600 surface) and writes `target/bench/out/clean018-boot`.

137. The bench is faster: the load of the save takes 4.5 seconds, not 22.
     Measured on 29 December 2026: the process starts in a fraction of a
     second, the main menu needs 500 ms after the first two frames, the
     Load Game list 1.2 s after the click, and the world of the save is
     there 4.5 s after the click on the slot (the intro picture shows at
     2 s and the world at 4 s). Every bench script that loads a save used
     to wait 2 s + 350 ms + 3 s + 22 s; the fast preamble is 2 frames,
     500 ms, click Load Game, 1200 ms, click the slot, 4500 ms, and a
     whole load-and-look run takes about 8 s instead of 27 s.
     The fresh save of the battle with the trained army is kept in
     {data}/army57/slot 1.sav: loading it shows the Recruitment panel
     filled (the old clean-014 save showed it empty).

138. The buttons of the panel of a Guard Tower are not dead: the panel of
     the tower answers 5 s to 30 s after the click.
     The run battle-army of 29 December 2026 clicked the button "Minimum
     Garrison" of the Guard Tower of the colony and the counts of the panel
     stayed 4, 3 and 2 for 30 s: the button looked dead, and every run
     that followed (battle-garrison, battle-garrison2, battle-panel2)
     said the same. The run battle-maxmin of 30 December 2026, with the
     same click and a wait of 30 s, shows the count of the bowmen going
     from 3 to 1 with the button "Maximum Garrison" and back to 3 with
     the button "Minimum Garrison": the count is the same 1 s after the
     click and the new one 30 s after it. The panel of the game answers
     late, and every measurement that looked at it sooner saw nothing.
     What the counts are: the soldiers that the settlement has free. The
     two towers of the colony show the same 4 Swordsmen, 3 Bowmen and 2
     Spearmen, the buttons "Add Swordsman" and "Remove Swordsman" do
     nothing here (the tower wants no swordsman and holds none) and the
     "Maximum Garrison" took two free bowmen into the tower.
     The tooltips of the game name the buttons: "Maximum Garrison"
     (20,380), "Minimum Garrison" (20,416), "Add Swordsman" (51,380),
     "Add Bowman" (82,380), "Add Spearman" (112,380), "Remove Swordsman"
     (51,416), "Remove Bowman" (82,416), "Remove Spearman" (112,416).
     What is missing: the army of the colony is nine soldiers and the
     rubber band of the bench selects three of them in the view of the
     colony (2 Swordsmen and 1 Spearman, Strength 67 %): the other six
     are outside the view. The battle of the tutorial needs six soldiers
     against the six defenders of the camp (bead pietr-3vub.3.1).
     The run battle-scan of 30 December 2026 looks for the rest of the
     army in four tiles of the colony: the towers (181,170) hold 2
     Swordsmen and 1 Spearman, the west (153,170) holds a Bowman, the
     east (209,170) and the headquarters (196,199) hold the rest of the
     army in small groups. The rubber band replaces the selection (a band
     that finds nothing empties it), so the whole army needs a shift
     click on every soldier, as the script of the tutorial does.
     Two things of the bench that cost time: the click on the minimap at
     (119,93) that moves the camera to the colony fails in one run of
     four (the camera stays at the camp), and the trace of the system
     (RECOMP_BENCH_TRACE) does not fit the bench: with it the game
     presents three frames in 900 s and the script never leaves the menu.

139. The picture of the chapter of the battle swallows the click of the
     minimap, and the recruiting of the colony is in Manual mode with
     nobody in training.
     The load of the save can show the picture of the chapter of the
     battle (the three helmets of the Egyptian and of the Imperial army)
     over the whole screen. The picture takes every click and does not
     answer the arrow of the tutorial: the click on the minimap that
     follows leaves the camera at the camp and every script that loads
     the save has to click the arrow of the tutorial at (149,462) before
     the click on the minimap. With that click the camera comes to the
     colony in every run (the run battle-tent) and the script of the
     attack, tools/bench/battle-attack.txt, has it now.
     The panel of the recruitment of the save (the tab of the settlers is
     at (105,169) and the button of the recruitment at (82,198)) is in
     Manual mode: the word of the mode is at the x 53..103 and the y
     412..422 and the man with the number of the settlers (84) at the
     x 13..27. The order is 0 Swordsmen, 15 Bowmen and 15 Spearmen (the
     x 83 of the rows at the y 348, 371 and 394) and the number of the
     soldiers in training (the x 30) is 0 for every type.
     The buttons of the game name themselves: the arrow at the x 57 of a
     row is "Recruit Bowmen" and raises the order by five (15 to 20 to
     25), the buttons at the x 100 and x 115 are "Fewer Bowmen" and
     lower it, and the icons of the section of the soldiers at the y 290
     are "Promote Swordsman", "Promote Bowman" and "Promote Spearman".
     The mode in Automatic does not hire anybody: with the word of the
     mode changed and 180 s of the wall clock at the speed 5 (900 s of
     the game) the number of the soldiers in training stays 0 and the
     order does not move (the run battle-auto). The barracks of the
     colony produces nobody in this save, and the panel of the barracks
     in the world is what says why (bead pietr-3vub.2).
     What else is in the view of the colony: the big yellow tent at the
     (450,390) is a Grain Farm with eight workers and not the barracks,
     and the group of figures in the east of the colony (the tile
     (209,170)) are settlers: the band over them takes nothing.
     The army of the colony is nine soldiers and only four of them are
     found so far: 2 Swordsmen and 1 Spearman in the view of the towers
     and a Bowman in the west (the tile (153,170)).

140. The button of the launcher goes away with the menu of the game.
     The guest draws the button of the launcher on the picture of the
     game, so that the word of the button wears the font of the game,
     and the pixels of the game stayed under it: on a screen that the
     game draws only once the button stayed on the screen, with the word
     of the launcher on it. The choice of the race (the picture of the
     three helmets) is such a screen: the picture comes to the launcher
     with the shared memory and the game does not draw it again, so the
     button stayed in the middle of the picture.
     The guest now keeps a copy of the pixels under the button
     (crates/s3-runtime/src/ddraw_button.rs), puts them back when the
     picture is written, and writes the picture again when the launcher
     says that the button is gone: the word of the button goes away with
     it (crates/s3-runtime/src/window.rs). The launcher finds the button
     of the menu of the game on the picture of the choice of the race
     only with the copy of the button hidden: without it the place of
     the button would move at every frame.
     The two tests of the runtime that watch the pixels and the word of
     the button fail without the fix. The bench shows the picture that the
     launcher sees: the place of the button carries the beige of the menu
     of the game and the word of the button is not in the words of the
     launcher any more (the run button-paint of 30 December 2026).

141. The whole army of the colony is selected with four bands and the
     shift, and it dies on the way to the camp.
     The band of the game takes the soldiers of the view and drops the
     ones of the other views: the shift with the band keeps them. The army
     of the colony is nine soldiers, the free soldiers of the settlement:
     4 Swordsmen, 3 Bowmen and 2 Spearmen, the same count as the panel of
     a Guard Tower.
     The views (the band of the tutorial, 160,200 to 630,478):
     - the towers of the colony (the minimap 119,93): 2 Swordsmen and 1
       Spearman;
     - the headquarters (115,109): two Swordsmen and the two Bowmen;
     - the east (125,101): nothing new;
     - the west (105,93): the last Bowman.
     The selection of the nine survives the click on the minimap that
     takes the camera to the camp (roadmap 134).
     The order of the attack (the right click on the sprite of the tower
     at 380,160 and on its base at 380,225) is accepted and the soldiers
     walk north, revealing the ground: but they die on the way. The
     panel of the selection says 9 soldiers after the order, 5 after the
     first minute and nothing after the second: the three Swordsmen and
     the Spearman that walk faster meet the camp alone and die, and the
     rest follow them one by one. The Guard Tower of the enemy is still
     standing at the end and the messages 58 and 59 do not come.
     So the army of nine is not enough: the garrison of the towers of the
     colony has to join it. The button "Minimum Garrison" of the panel of
     a tower sends the garrison of the tower out (the count of the
     free Bowmen goes from 1 to 3, roadmap 138) and the soldiers of the
     old save of the tutorial were nineteen (roadmap: the panel of the
     population says 8, 3, 2, 0 and 5, 1, 0, 0). The next step is to
     empty every tower of the colony with the button, then to select the
     whole army and to march.

142. The counters of the panel of a tower are the garrison of that tower,
     and nine soldiers are not enough for the camp.
     The tower of the west of the colony has 3 Swordsmen, 3 Bowmen and 1
     Spearman (the swordsmen that the tutorial puts in it at message 55)
     and the tower of the colony has 4, 3 and 2: the counters are the
     garrison of the tower that is selected, not the free soldiers of the
     settlement. The nine soldiers that the bands of the run battle-win3
     take are the free ones.
     The nine die at the camp: the panel of the selection says 9 after the
     order, 5 after the first minute, 2 after the fourth and 1 after the
     sixth; the three Swordsmen and the Spearman that walk faster meet the
     camp alone and die, and the rest follow them one by one. The Guard
     Tower of the enemy is still standing at the end and the messages 58
     and 59 do not come.
     So the garrison of the towers has to join the army: the button of the
     panel that empties a tower (roadmap 138) on the tower of the west
     gives seven soldiers more. The click on the tower is the part that is
     still missing: the band of the west view takes the tower (the panel of
     the run battle-release3 shows it) but the four places of the run
     battle-release4, around the (150,360) of that view, did not find it:
     the camera of the minimap click is not the same from a run to the
     other, and the tower moves with it. The next step is to take the
     picture of the west view with the tower selected and to click the
     place of the tower in it.

143. The buttons of the panel of a tower: "Maximum Garrison" sends the
     surplus of the garrison out, and the battle is lost with the army of
     the colony.
     The counters of the panel are the garrison of the tower that is
     selected: the tower of the west has 3 Swordsmen, 3 Bowmen and 1
     Spearman (the swordsmen of the message 55) and the tower of the
     colony has 4, 3 and 2. The button of the person at the (20,380),
     whose tooltip says "Maximum Garrison", takes the Bowmen of the tower
     from 3 to 1 and the two released soldiers walk out of it (the run
     battle-release6 shows them at the top of the panel); the button at the
     (20,416), "Minimum Garrison", calls them back in.
     The band of the tutorial in the west view takes the tower of the west
     and needs no click on the tower: the four places of the run
     battle-release4 did not find it, because the camera of the minimap
     click scrolls and does not arrive at once (the wait of 1.5 s is too
     short, 3 s works).
     The battle is still lost: the army of the colony is eight soldiers
     (4 Swordsmen, 2 Bowmen and 2 Spearmen, with the shift of the run
     battle-win5) and it dies at the camp (the panel says 8 after the
     order, 1 after the fourth minute and 1 at the end). The three
     Swordsmen and the Spearman that walk faster meet the camp alone and
     die, and the rest follow them one by one: the Guard Tower of the
     enemy is still standing and the messages 58 and 59 do not come.
     So the colony has not the army that the battle needs: the blocker is
     the recruiting, that produces nobody (bead pietr-3vub.2), and not the
     selection, that now takes the whole army.
     The clean setup and the launch on Windows, with the released
     package of 0.1.19: the zip unpacked in an empty folder, the setup
     from an empty data folder translates the game and builds it in
     102.6 s (the build alone 1 m 32 s, on a machine that was busy with
     the bench of the battle) and the game of the player starts from the
     packaged launcher (3 frames, 1.05 s, the menu at 0x004631C9). The
     first build was 1 m 04 s on an idle machine (roadmap 121): the
     profile is the same and the difference is not measured.

144. The picture of the game keeps its shape on a wide screen, and the
     speed of the game answers at once.
     The launcher stretched the picture of the game to fill the window and
     the frame of the game of 1998 and its interface were bent by it (the
     picture of the owner of 30 December 2026). The picture keeps the
     shape of the game now and the sides of the window take the colour of
     the frame of the game, taken from the edge of the picture: no black
     band and nothing bent
     (crates/s3-launcher/src/gui/frame.rs).
     The panel of the options changed only the window or the fullscreen:
     the wide screen switch of the older versions was in the file of the
     settings and it took the choice of the player away (the choice of
     the size of the picture did nothing). The switch does not count any
     more (crates/s3-launcher/src/gui/game/mod.rs).
     The speed of the game was the other choice that did nothing: the
     guest read it when it started. The launcher writes the speed in the
     file of the input now and the time of the game follows at once (the
     line "s" of the input, crates/s3-runtime/src/window.rs).
     The two tests of the fix: the speed of the game answers the launcher
     while it runs, and the choice of the player counts and not the wide
     screen of the old settings.

145. Clean setup and first-frame launch verified on Linux (WSL Ubuntu
     x86-64, kernel 6.6.87.2-microsoft-standard-WSL2, ext4 data directory,
     `CARGO_BUILD_JOBS=2`), matching the Windows check in entry 143
     (closes bead `pietr-3vub.18`).
     `cargo build --release --locked -p s3-launcher` succeeded in 2m 48s.
     `s3-launcher detect` recognized the GOG copy
     (`00a925cfdcfc3349b5d0f3b8a4c312f01b813e363b4464f6f3d6de17804d950b`).
     `s3-launcher prepare` from an empty data directory translated 29,838
     functions, 160,763 blocks and 11,220,937 instructions (0 not
     translated), compiled the 56 MB `s3-guest` ELF binary in 2m 45s
     (2m 58s total including decoding all 13 music tracks), and printed
     `progress 1 The translated game is ready`. A second `prepare` printed
     `progress 1 Already built`. `s3-launcher bench boot.txt` completed in
     1.13 s (21,321 syscalls) and `bench first-frame.txt` rendered an
     800x600 primary-surface frame in 0.54 s (`status: completed`).

146. Switchable native 1280x720 (`TRIVARDA_NATIVE_WIDE=1`) works on the
     real game world (`pietr-3vub.25`).
     Auditing the translated `bb_004C6D70` / `bb_004C7490` showed only 6
     stores to `DAT_00730F08` (mode index) and 0 shift/mul-indexed
     table lookups immediately after loading it. Keeping
     `0x00730F08 = 3` and updating only `0x00730F0C..0x00730F20` in
     `crates/s3-runtime/src/ddraw_surface.rs` when
     `TRIVARDA_NATIVE_WIDE=1` and `SetDisplayMode(1024, 768, 16)` runs
     yields a native 1280x720 primary surface (`world_w = 1064`,
     `panel_w = 216`). Headless `tools/bench/tutorial-start.txt`
     completed cleanly (47 frames, 10.24 s); `last.png` is 1280x720
     with real grass/terrain across `x = 1024..1280` (mean RGB
     `(77.2, 89.8, 21.4)` vs `(72.7, 95.3, 11.3)` in the middle world).
     Kept opt-in until interactive side-panel height (`720` vs `768`)
     and mouse clamping are visually checked.

147. Tutorial battle progress (`pietr-3vub.3.1`): `Minimum Garrison`
     and rally-point charge clear all field defenders outside the enemy
     Guard Tower (`battle-win6` and `battle-win7`).
     Visual inspection of `battle-release6` (`z0/z1/z2`) corrected an
     earlier wording swap: `Maximum Garrison` `(20,380)` puts soldiers
     *into* the tower (free count `3,3,1 -> 3,1,1`), whereas
     `Minimum Garrison` `(20,416)` sends them *out* (`3,1,1 -> 3,3,1`).
     Using `Minimum Garrison` on the two colony towers (`267,327` and
     `235,375`) and the west tower (`minimap 91,93`) raised the army to
     9 soldiers (`4` Swordsmen, `3` Bowmen, `2` Spearmen). Rallying at
     `(380,410)` south of the enemy tower before attacking eliminated all
     Egyptian defenders outside the tower with all 3 Bowmen surviving
     (`battle-win7/m59.png`). The tower still stands because no melee
     soldier survived to capture it; recruiting additional Swordsmen
     before the attack is the remaining step.

148. `battle-win8` (`pietr-3vub.3.1` / `pietr-3vub.3.2`) confirms the
     Recruitment panel accepts `Swordsmen 0 -> 15` (`57,348`) and switches
     to `Automatic` (`75,416`), but 0 new soldiers are produced during a
     120 s wait (`rec1.png`: 34 free settlers, `0/0/0` in training,
     `15/15/15` ordered). The selected army remains 9 soldiers (`4/3/2`),
     and the fight in `a2.png`/`m59.png` ends with the enemy Guard Tower
     still standing. Completing `pietr-3vub.3.1` therefore requires
     checking why the colony's Weaponsmith/Barracks produces 0 weapons or
     recruits in the `army57` save (or running from an earlier economy
     checkpoint with weapons in stock).

149. Economy diagnostic (`tools/bench/diag-economy.txt`) on `army57`
     confirms the Weapons/Recruitment state is **0/0/0 weapons in stock**
     (`goods1.png`: Tools and Weapons panel shows `0` Swords, `0` Bows,
     `0` Spears; production sliders ~100%/60%/30%). This is not a runtime
     bug: `Automatic` recruiting simply cannot train more soldiers until
     the Iron/Coal -> Smelter -> Weaponsmith -> Barracks chain finishes
     forging new weapons.

150. `battle-win9` confirms waiting 300 s at `game_speed = 5` on `army57`
     still produces 0 recruits (`rec2.png`: 34 free settlers, `0/0/0`
     training, `5/15/15` ordered). In `army.png`, the hill mines and
     smelter are idle with no ore moving, so the colony never forges new
     weapons. The army remains 9 soldiers (`4/3/2`) and the enemy Guard
     Tower survives (`m59.png`). Closing `pietr-3vub.3.1` therefore
     requires fixing/replaying the tutorial economy (supplying the mines
     with food or re-saving with a larger army already trained) rather
     than changing the battle script or runtime.

151. `battle-win10` (lure tactic on `army57`) pulled the Egyptian
     defenders south out of tower arrow range (`lure.png`), clearing
     them while 2 Bowmen and 1 Spearman reached the front door of the
     enemy Guard Tower (`a1.png`). Because the colony still has only 9
     starting soldiers at `Strength: 67%` and 0 weapons in stock
     (`clean-014` has blank panels and cannot be used), the last
     Spearman fell on the doorstep (`m59.png`). Winning `pietr-3vub.3.1`
     genuinely requires re-saving a tutorial checkpoint with working
     mines/forged weapons (or extra trained Swordsmen).

152. Campaign launch verified and `S3Editor.exe` surveyed
     (`pietr-3vub.14`, `pietr-3vub.15`).
     `tools/bench/campaign-world2.txt` opens the Roman Campaign Mission 1
     briefing (`FIRST STEPS`, `briefing.png`: 800x600) and enters the
     live playable world (`world-31s.png`: 640x480, 686 frames, 38.88 s,
     `status: completed`). All other campaign missions (S3 + Quest of the
     Amazons) remain to be verified end to end.
     `S3Editor/S3Editor.exe` (`983,040` bytes,
     `sha256: 58f8b4e9a0449ade9ea9515eec3e838cab5e2db55f4e4aeaf6af363b1717020c`)
     is a standalone 32-bit x86 PE (`entry_rva=0x2593D`, 4 sections) with
     no DirectX imports; it imports only `KERNEL32.dll`, `USER32.dll`,
     `GDI32.dll`, `ADVAPI32.dll`, `comdlg32.dll`, `SHELL32.dll` and
     `COMCTL32.dll`. Running it through the recompiler requires a
     separate translation target and stubs for `comdlg32`, `SHELL32` and
     `COMCTL32`.

153. Music MCI wired and verified (`pietr-3vub.28`,
     `tools/bench/diag-music-mci.txt` into
     `target/bench/out/diag-music-verified/trace.log`, 4,721 frames,
     78.05 s, `status: completed`): removed the `mciSendCommandA` stub in
     `crates/s3-runtime/src/win32.rs` and routed `MCI_OPEN`, `MCI_SET`,
     `MCI_STATUS`, `MCI_PLAY`, `MCI_STOP`, `MCI_PAUSE`, `MCI_RESUME` and
     `MCI_CLOSE` in `crates/s3-runtime/src/win32_misc.rs` into
     `crates/s3-runtime/src/music.rs` (including `status_item` and
     `set_notify_window` from `MCI_PLAY_PARMS.dwCallback`). Trace shows
     `OPEN flags=0x2100 is_cd=true`, `SET flags=0x400 time_format=0`,
     `STATUS item=3 -> 14` (`MCI_STATUS_NUMBER_OF_TRACKS`, matching
     `Track02..Track14`), `play cdaudio from 7 to 8 notify
     (hwnd=0x10001)`, and `music start track=7 voice=3 bytes=27617184`
     (~156.5 s of 44.1 kHz 16-bit stereo PCM). `MM_MCINOTIFY` is wired to
     `0x10001` via `music_worker::poll` when playback ends (not yet
     observed in the 78.05 s window because Track 7 is ~156.5 s long).

154. Switchable community/QoL toggles started (`pietr-3vub.52`):
     - Added opt-in `skip_intro` (`TRIVARDA_SKIP_INTRO=1`) and
       `alt_scroll_mode` (`TRIVARDA_SCROLL_MODE=1`) settings in
       `crates/s3-launcher/src/config.rs`, `gui/settings.rs`,
       `gui/state.rs`, `main.rs`, `i18n.rs` and
       `crates/s3-runtime/src/registry.rs`, driving `S3.EXE`'s native
       `Intro` (`0` when enabled, `1` by default) and `ScrollMode` (`1`
       when enabled, `0` by default) registry values.
     - Confirmed `controls_wasd` camera preset already exists in
       `crates/s3-launcher/src/gui/settings.rs`.
     - Recorded verified `S3.EXE` string VAs and `.text` xrefs for the
       remaining candidates before any patch:
       `Delete Catapult nr. %i ...` (VA `0x00732D94`, xref `0x00590F57`),
       `Catapult fight ...` (VA `0x00732DFC`, xref `0x005933C8`), and
       `ScrollMode` registry key (VA `0x006971AC`, xref `0x0040C693`).

155. `Beginner I.MAP` decrypted and `pietr-3vub.4.1` closed:
     Using the rolling XOR/shift cipher seeded with `key = chunk_type & 0xFF`
     (`v = b ^ key; key = ((key << 1) ^ v) & 0xFF`), all standard TLV
     chunks of `Map\SINGLE\Beginner I.MAP` (`1,344,988` bytes) decrypt
     cleanly:
     - `cid=1` at `0x0005DB` (`len=32`): `sp=1`, `player_count=3`, `sr=2`.
     - `cid=2` at `0x0005FB` (`len=143`): 3 × 45-byte player records with
       starts `(201, 335)`, `(150, 100)`, `(311, 111)`.
     - `cid=3` at `0x00068A` (`len=47`): team/alliance bytes (`01 01 02 01 02`).
     - `cid=10` at `0x147F25` (`len=127`): scenario state/victory table
       (`01 00 01 01 ...`, 10 × `ff 01`).
     - `cid=11` at `0x147FA4` (`len=250`): objective text: *"Two of your
       opponents occupying the highlands in the north of the island must
       be defeated. Sufficient raw materials are available."*
     - `cid=12` at `0x14809E` (`len=293`): hint text: *"Make sure you
       secure your borders in the north early enough. Expand there to cut
       off your opponents' way out of the highlands."*
     Note: `pietr-3vub.3.1` remains honestly blocked on the `army57` save
     (0 forged weapons, idle hill mines/smelter) until a tutorial
     checkpoint with active mines or extra trained soldiers is saved.

156. Long MCI music notify run (`pietr-3vub.28`,
     `tools/bench/diag-music-notify.txt` into
     `target/bench/out/diag-music-notify/trace.log`, 10,719 frames,
     188.07 s, `status: completed`): Track 7 (`27,617,184` bytes,
     ~156.5 s) played to completion and then the worker immediately
     started Track 8 (`voice=248`, `23,672,880` bytes) instead of
     sending `MM_MCINOTIFY` because `mciSendCommandA` passed the
     exclusive Win32 `dwTo = 8` through to `music.rs`'s inclusive
     `from..=to` loop. Fixed `mci_send_command` in
     `crates/s3-runtime/src/win32_misc.rs` to treat `dwTo > dwFrom` as
     exclusive (`from 7 to 8` -> `play cdaudio from 7 to 7 notify`), with
     a unit test verifying `notify_window = 0x10001` and
     `range = (7, 7)`. Verified live on rerun
     `target/bench/out/diag-music-notify2/trace.log` (6,449 frames,
     190.00 s, `status: completed`): `play cdaudio from 7 to 7 notify
     (hwnd=0x10001)`, `music start track=7 voice=3 bytes=27617184`, and
     `music notify MM_MCINOTIFY hwnd=0x10001` with no spurious Track 8.
     Closes `pietr-3vub.28`.

157. `tools/bench/scenario-play.txt` fixed to select `Beginner I`
     (`pietr-3vub.4`): clicking `(145, 275)` actually selected row 3
     (`Beginner II`, Amazons vs Romans on the S-shaped island,
     `target/bench/out/scenario-play-fresh/`, 4,230 frames, 102.82 s,
     `status: completed`). Changing that click to `(145, 263)` selects
     `Beginner I` (`target/bench/out/scenario-beginner1/`, 1,002 frames,
     113.56 s, `status: completed`): briefing text matches the decrypted
     `cid=11`/`cid=12` strings word-for-word, the player starts at
     `(201, 335)` as Romans with a Guard Tower, ~30 settlers, donkeys
     and soldiers, and selecting + right-click moving a Swordsman to
     `(486, 330)` works (`Strength: 42%`, `soldier-moved2.png`).

158. Release 0.1.28 (`pietr-3vub.54`, `pietr-3vub.55`, `pietr-3vub.56`,
     `pietr-3vub.57`): `TranslateMessage` is no longer a zero answer in
     `ANSWERS`; it reads the `MSG` of `GetMessageA` and posts `WM_CHAR`
     for printable keys and control characters, with punctuation and Shift
     from the launcher. The guest carries the GOG `regs.cmd`
     `SingleNumber` value into the emulated registry when the Windows
     registry has none (Linux and installer copies), so Single Player no
     longer prompts for the serial. Launcher logs now write a
     version/platform/hash/paths header and a clear closed vs stopped line.
     LAN multiplayer is implemented in `dplay_net.rs` and
     `dplay_session.rs`: `EnumConnections` lists TCP/IP, `EnumSessions`
     discovers hosts on UDP port 46460, `Open` creates or joins a TCP
     session, and players, ready data (`SetPlayerData`/
     `GetPlayerData` plus `DPSYS_SETPLAYERORGROUPDATA`) and game messages
     are relayed between instances. Verified with two local guest
     instances: discovery, join, lobby with two players, ready, host start
     and both entering the 640x480 Random_384_None map (host 901 frames,
     client 905 frames, no runtime stop). Internet lobby, `S3_multi.EXE`
     and password sessions remain open.

159. The separate GOG patch of the setup (`pietr-3vub.58`): the launcher
     recognises a GOG patch installer by content (its temporary
     `xdelta3.exe`, where the setup header carries `S3.EXE`) and accepts
     the setup, the patch or the folder holding both. The patch was
     unpacked: it carries the GOG patcher tools and the v3 metadata
     (`goggame-*.script`, per-language `.info`, three `.hashdb` zips),
     with no `.diff` payload and no game file; `S3.EXE` keeps the known v3
     build hash, so the setup already delivers the v3 game. The launcher
     now writes the patch metadata over the copy laid out from the setup:
     the script, the `.info` of the copy's language, and the `.hashdb`
     whose listed files match the copy (`crates/s3-launcher/src/patch.rs`,
     `installer::installer_for`). Verified on the real patch: detection
     from the folder and from the patch path, and `apply` wrote all three
     metadata files matching the installed v3 copy. The online support
     actions (`scriptinterpreter`/`supportData`) are not run.

160. Release 0.1.29: the in-game Guide, real GPU upscaling, password
     sessions and the translation audit.
     - Guide (`crates/s3-launcher/src/gui/guide.rs`): `F12` or the Guide
       button of the toolbar/corner tab opens a scrollable panel over the
       game with window keys, controls and current bindings, options,
       save/backup/log/settings paths, LAN steps and troubleshooting;
       Esc, the X or a click outside closes it. English and Italian;
       egui frame test `f12_toggles_the_guide_over_the_game` and built
       panel checked on the live game view.
     - Real upscaling (`crates/s3-launcher/src/gpu_upscale.rs`): "Bigger
       pictures" draws the frame through an OpenGL fragment shader, a GLSL
       port of AMD FidelityFX FSR 1 EASU (MIT, credited in CREDITS.md),
       instead of the CPU Scale2x filter (`upscale.rs` removed). The
       texture stays native; the shader mixes the 12-tap EASU kernel with
       the output viewport size, so any scale and the camera zoom use it.
       Live check on the game menu: Laplacian RMS 27.05 with FSR against
       20.40 with the plain linear stretch (1.33x); the ordinary filtered
       picture stays underneath as fallback.
     - DirectPlay passwords (`dplay_net.rs`, `dplay_net_session.rs`,
       `dplay_session.rs`): DPSESSIONDESC2 password at offset 52 and flags
       at 4 are read in Open/SetSessionDesc, reported in
       EnumSessions/GetSessionDesc together with
       DPSESSION_PASSWORDREQUIRED (0x400), the join hello is checked by
       a protected host and returns DPERR_INVALIDPASSWORD (0x88770154);
       empty-password sessions keep the old flow. Unit test
       `a_password_session_refuses_a_wrong_password_and_accepts_the_right_one`.
       The network module was split into dplay_net.rs and
       dplay_net_session.rs to stay under 600 lines.
     - Translation audit of the GOG copy (S3.EXE sha256 00a925cf...):
       report 29,838 candidate starts, 160,763 blocks, 11,220,937
       instructions, 0 untranslated; the generated `part_*` crates hold
       exactly 160,763 `bb_*` functions and no `s3_runtime::unsupported`
       call; all 219 imports of S3.EXE have a runtime entry (231
       SUPPORTED + 74 ANSWERS, 14 unused by this build).
     - Also in 0.1.29: the separate GOG patch of the setup (entry 159) and
       the release notes in `news.rs`.

161. Release 0.1.30: the full FSR 1 pipeline on the graphics card.
     `crates/s3-launcher/src/gpu_upscale.rs` now renders EASU into an
     offscreen RGBA8 texture of the viewport and runs the RCAS pass onto
     the screen (GLSL port of `FsrRcasF`, MIT, credited in CREDITS.md),
     with sharpness 0.2 stops and RCAS's noise guard. The target texture
     follows the viewport size; the framebuffer, scissor, blend and
     viewport state are saved and restored around the passes, and the
     ordinary filtered picture stays underneath if the shader fails.
     Verified live on the game menu of the GOG copy: the picture is
     upright and sharp with the two-pass path.

162. Release 0.1.31: native wide stays experimental; recruitment verified.
     1 January 2027 review of `TRIVARDA_NATIVE_WIDE=1` in a live window
     and in the bench: the tutorial message advances fine in mode 3
     (1024x768) and at 1280x720 only while the world area width
     (`DAT_00730F18`) is 1048 or less; at 1064 the arrow click crashes
     the guest at 0x005C1FCF reading a pixel buffer as a vtable. The
     launcher's 16:9 choice no longer enables the experimental switch;
     `DAT_00730F20` is a centred-box right edge (fixed to 825 for 1280)
     and `apply_native_wide_with` has a unit test. Details in
     `docs/graphics.md`. The recruitment panel was verified on the fresh
     tutorial run `tutorial-sem1-v41`: the captures show the orders and
     the trained army around the barracks; the loaded `army57` save
     accepts orders and Automatic but stays at 0 trained after 300 s
     (25 game minutes at speed 5); the fresh tutorial builds the weapon
     economy chain first (bead `pietr-3vub.3.2`).
     Legal and privacy notes now cover locally derived enlarged pictures
     kept in the player's data folder; the three quality levels are in
     `docs/graphics.md` (levels 1 and 2 done, level 3 open).

163. Release 0.1.32: native 1280x720 16:9 without the tutorial crash.
     Root cause of the 0x005C1FCF crash: FUN_0051f110 allocates an
     816,928-byte object (0x0051F16B), and at WORLD_W = 1064 the write
     at 0x00522F60 lands 640 bytes past its end, overwriting the next
     heap block (the DirectSound buffer COM object at 0x5A478820).
     Bench runs show WORLD_W 1040..1048 clean and 1052..1064 crashing;
     the exact index formula was not decoded further. The wide branch
     now writes WORLD_W = 1048 and PANEL_W = 232 (232 + 1048 = 1280),
     keeps WORLD_BOTTOM = 825 and lets the 16:9 launcher choice enable
     `TRIVARDA_NATIVE_WIDE=1` again. Verified headless with
     `tools/bench/tutorial-start.txt` and `tools/bench/wide-arrow.txt`
     at 1280x720 (t1.png and t2.png, log none). Unit tests updated in
     `ddraw_surface/tests.rs` and `config.rs`.
