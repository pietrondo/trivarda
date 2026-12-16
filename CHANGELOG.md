# Changelog

## Not released yet

- A click on the menu of the game no longer stops the run. Every entry
  of the menu is a rectangle that the game tests with `PtInRect`
  (`0x00415800`) when the mouse comes; the shim read the two words of
  the point as a pointer and declared two arguments where the game
  pushes three, so the first click read the memory at `0x000000A0` —
  the x of the click, 160 — and the run ended with `guest access out of
  range at 0x000000A0` (`crates/s3-runtime/src/win32.rs`, the `PtInRect`
  shim and its count). The point comes by value now and the call takes
  its three words off the stack; the test is
  `the_point_of_p_in_rect_comes_by_value` and the runtime has 83 tests.
  With the same click (160, 556) the run ends `status: completed`,
  `frames: 3`, 11.06s where it stopped at 8.05s; the trace shows
  `wndproc 0x0201` with lParam `0x022C00A0` and 22 calls of `PtInRect`
  with (160, 556), and the picture is still the menu. Why the entry
  does nothing (clicked, or held for 500ms) is not proven and nothing
  was changed for it.
- The menu of the game shows its text. The device context of a surface
  (`GetDC`, the handle `0x00010001`) belonged to no surface and
  `TextOutA` and `DrawTextA` answered without writing a pixel;
  `BltFast`, the seventh method of the surface, answered that it worked
  and copied nothing, so the picture of the offscreen surface never
  reached the screen. The device context is now the surface that asked
  for it, the two calls of the text write the letters of a table of
  eight pixels (`crates/s3-runtime/src/font.rs`, Arial at nine pixels)
  in the colour of `SetTextColor`, and `BltFast` copies the part of
  the source that its rectangle names (`crates/s3-runtime/src/ddraw.rs`).
  With that the menu of the game appears: the script of eight seconds
  ends with `status: completed`, `frames: 2`, `last_address:
  0x004631C9` and 26042 calls of the system, and `pngstat` on the
  picture counts 480000 pixels, 479871 not black (99.97%) and 5837
  colours. The runtime has 82 tests; the two new ones are
  `the_text_of_the_game_becomes_pixels_on_the_surface_of_its_device`
  and `the_game_presents_its_picture_with_the_fast_copy`. (Commit
  `959e634`.)
- The loop of the network of the menu. `0x0045F4C0` calls
  `0x00470E10` only while `0x005C1440` answers yes, and the answer is
  the count of messages that `IDirectPlay4::GetMessageCount` wrote in
  the place the game gives it: the runtime writes zero there
  (`crates/s3-runtime/src/dplay.rs`), so the loop is skipped. The
  branch at `0x0045F5AF` that puts the state to 6 is reached only when
  `0x00470E10` returns 1, a code that comes from a message of the
  network. No cause is proven yet for the state that stays at 3 and
  nothing is changed. The host of s4-native, a recompilation of the
  fourth game (MIT licence, read and not run), answers the same count
  with the length of the queues of its session: no session, no queue,
  zero.
- Two labels of the menu showed only the letters that fell outside their
  box: the routine `0x0041B980` centres the text with the height that
  `GetTextMetricsA` gives (`((bottom - top) - tmHeight) / 2 + top`)
  and the runtime answered `tmHeight = 88`, so every label stood 28
  pixels above its box, out of the clip region that the runtime ignores,
  and the box drawn later covered it. `GetTextMetricsA` answers 16 now,
  the height that `GetTextExtentPoint32A` gives, and the labels are
  centred in their boxes (`crates/s3-runtime/src/win32.rs`, one test).
- The window tells the application that it is active, and the text of the
  game reads its own arguments. `ShowWindow` sent `WM_SHOWWINDOW`,
  `WM_NCACTIVATE`, `WM_ACTIVATE` and `WM_SETFOCUS` and never
  `WM_ACTIVATEAPP` (`0x001C`), so `CApplication::SetActiveAll`
  (`0x005B5620`) was never called and the state of the drawing thread
  stayed at 3 without calling its present. The message is sent now with
  the wParam 1 right after `WM_SHOWWINDOW`. With it the thread of the
  surfaces draws the text of the screen: thirteen calls of
  `GetTextExtentPoint32A` and of `GetTextMetricsA`, thirteen of
  `TextOutA` and one of `DrawTextA` on the offscreen surface
  `0x10613C40`. Three of those calls read their arguments in the wrong
  way: `GetTextExtentPoint32A` read its text from the device
  (`0x00010001`) and wrote the size on the third argument, the length of
  the text, and the run stopped at `0x0041BC48` with `guest access out
  of range at 0x00010001`; `GetTextMetricsA` wrote the metrics on the
  device and the run stopped at `0x0041BD62` with the same address;
  `DrawTextA` was declared with six arguments instead of the five of
  `wingdi.h`, so the stack of the game went off by four bytes and the
  call at `0x0041D772` stopped at `0x00416080` with `guest access out
  of range at 0x0000030C`. The metrics are written on the second
  argument, the extent reads the text from the second argument and writes
  the size on the fourth, and `DrawTextA` takes five arguments
  (`crates/s3-runtime/src/win32.rs`, four tests). The `first-frame` and
  `boot` scripts end with `status: completed`, `frames: 1`,
  `last_address: 0x004631C9`, and the picture is still black: the state
  of the drawing thread stays at 3.
- The mouse at the window: moving the mouse sends `WM_MOUSEMOVE` to
  the windows of the game, and a click no longer stops the run.
  `ClientToScreen` read its first argument, the handle of the window
  (`0x00010000`), as the point to put the mouse into and wrote there:
  the bench stopped with `guest access out of range at 0x00010000` at
  `0x0045B672`, inside `0x0045B630`, the procedure of
  `WM_LBUTTONDOWN`. The point is the second argument and the window
  sits at the corner of the screen, so the call answers 1 and moves
  nothing. With that, the messages `0x0200`, `0x0201` and `0x0202`
  reach the procedure and the game answers them with `SetEvent` on
  `0x9101` from `0x00430B64`; the screen is still black.
- DirectPlay and its lobby: the runtime answers `CoCreateInstance` with
  the objects of the classes of DirectPlay and of the lobby, in the
  memory of the guest, with the tables of DirectPlay 4 and of the lobby
  2. No address to play at is given and no other player is found. The
  lobby gives the game the settings of a connection of DirectX 3, a
  session of 68 bytes and the name of a player; the game changes them
  and asks for them back. The game goes past `CDirectPlay::DPConnect`,
  `DPLConnect`, `DPLGetConnectionSettings` and
  `DPLSetConnectionSettings`.
- DirectInput: the runtime answers `LoadLibraryA` with `dinput.dll` and
  `GetProcAddress` with `DirectInputCreateA`, and it builds the object
  of DirectInput and the devices in the memory of the guest, with the
  tables of their methods. The mouse and the keyboard are always there
  and nothing is ever pressed. The game goes past
  `CDirectInputDevice::Create`.
- The sounds: the runtime answers DirectSound. The game asks for it at
  run time, with `LoadLibraryA` and `GetProcAddress`, and it talks to the
  object with the tables of COM. The runtime builds the object of
  DirectSound and the ones of the buffers of sound in the memory of the
  guest, gives the game the place to write its samples and answers that
  a sound is finished as soon as it starts. No sound is heard. The game
  goes past `CDirectSound::Connect`.
- The message loop: the runtime keeps the data of a window
  (`GetWindowLongA` and `SetWindowLongA`), finds the procedure of a
  window by the name of its class (`RegisterClassA` and
  `RegisterClassExA` follow the pointer of the name) and sends
  `WM_NCCREATE` and `WM_CREATE` to that procedure when
  `CreateWindowExA` makes the window, with the description of the
  window the game reads. The game keeps its object with its window and
  `ShowWindow` gets the handle `0x00010000`; the callback window of
  `CDAUDIO` reads its object from `lpCreateParams`. The game starts
  two threads and waits in `GetMessageA` (`0x0060D775`).
- The threads of the game: `CreateThread` gives every thread a stack
  and a block of its own (TIB) and starts it with its argument, and the
  runtime runs them one at a time (`crates/s3-runtime/src/threads.rs`).
  The calls that wait let the next thread go on (`GetMessageA`,
  `Sleep`, `WaitForSingleObject`, `WaitForMultipleObjects`,
  `MsgWaitForMultipleObjects`, `ExitThread`) and the events of the
  game wake the threads that wait for them. `PostMessageA` at
  `0x004985BA` posts the message `2051` to the window of the game; the
  thread that waits in `GetMessageA` wakes up with it, calls
  `TranslateMessage` (`0x0060D983`) and `DispatchMessageA`
  (`0x0060D9AA`), and the procedure of the window runs.
- The blocks of the game end at every call, direct, indirect or through
  the table of the imports, and the game goes on at the address after
  the call in the block of that address. A thread can wake up inside a
  call and `run_from` goes on with the address the function comes back
  to when it is code of the game. Before this the thread stopped at
  `0x0060D77B` after the wait, and then the return of the function it
  was in ended the thread at `0x00404AE7`.
- The surface of DirectDraw has the 36 methods of the v1 interface of
  `ddraw.h` with the number of arguments each of them takes, and
  `DDSURFACEDESC` is the description of 108 bytes: the format of the
  pixels at +72 and the caps at +104. `QueryInterface` writes the
  object where the game asks for it: the game was reading the value
  that was left in the slot, the object of `CDirectDraw` at
  `0x10613F50`, and called the address `0x00664628`. The primary
  surface the game asks with `DDSCAPS_PRIMARYSURFACE` has the mode of
  800x600 the game asked for, and the screenshots come from it.
  `DirectDrawEnumerateA` calls the game back with the four arguments
  of Windows.
- The arguments of the calls of GDI are the ones of `wingdi.h`:
  `CreatePen` took four arguments instead of three and the stack of
  the game went off by four bytes, so the `ret 8` at `0x0041674F`
  took the pointer of the heap `0x10613C40` for the address to come
  back to. `CreatePen`, `LineTo`, `MoveToEx`, `GetTextMetricsA`,
  `GetTextExtentExPointA`, `TextOutA` and `CreateDIBSection` now have
  the numbers of the header.
- The messages of the network: `IDirectPlay4::Receive` answers
  `DPERR_NOMESSAGES` (`0x887700BE`) and `GetMessageCount` writes 0
  where the game reads it. Before this every answer was a message of
  an unknown player and the game spun on the lock of its thread: 10000
  `EnterCriticalSection` in a second and 3.46 million calls of the
  system in 30 seconds.
- The timers of the multimedia library run their procedures:
  `timeSetEvent` calls the procedure of `0x0060D640` after its
  milliseconds, and again when it is periodic; `timeKillEvent` stops a
  timer.
- `ShowWindow` tells the procedure of the window that the window is on
  the screen: `WM_SHOWWINDOW`, `WM_NCACTIVATE`, `WM_ACTIVATE` and
  `WM_SETFOCUS`.
- The first frame: `Blt` with `DDBLT_COLORFILL` fills the surface with
  the colour at +80 of the `DDBLTFX` the game passes, and the bench
  presents the picture when the surface is the primary. Before this the
  call had no source and the runtime did nothing. The `first-frame`
  script ends with `status: completed`, `reason: script complete`,
  `frames: 1`; the picture is black.
- The state of the boot: the game opens its window, runs its threads and
  its message loop, and the bench ends with `status: completed`,
  `reason: script complete`, `frames: 1`, 24404 calls of the system in
  1.03s and `last_address: 0x004631C9`. The picture of the primary
  surface of 800x600 is black: the colour the game fills it with.
- The whole game is translated: 30036 functions, 160994 basic blocks and
  11433945 instructions. The tables of the jumps and the addresses of the
  methods that the game pushes as numbers are followed too, so nothing
  of the game is left out.
- The runtime answers the calls of Windows as Windows does: the locale
  writes the code page in the buffer of the game, the types of the
  characters go in the table of the game, the name of the program ends
  with a zero and the environment comes in wide letters when it is asked
  in wide letters.
- The locale of the runtime is the whole one of Windows: the names of the
  days and of the months, the separators of the numbers, the money and
  the formats of the dates, with the values of en-US. The C library of
  the game was stopping on the ones that were missing.
- The registry of the game is in the runtime: the key of Blue Byte
  with the settings the game reads and the ones it writes. The game was
  stopping at the start-up, because it did not find its settings and
  threw a C++ exception.
- The sizes of the registry are read and written where Windows writes
  them: `lpcbData` and `lpcchName` point to the size of the buffer, and
  the runtime was reading the size of the size. The game was reading
  the settings at the address 0.
- The exceptions of C++: the runtime walks the chain of the handlers
  of the thread, builds the record of the exception and the context of
  the thread and gives them to the handler of the translated C
  library, the way Windows does. The game goes on where the handler
  says.
- The handlers of the exceptions are found by the translator: the game
  pushes them right before it sets the chain of the thread, and they
  were left out when they did not start on a word. The functions that
  set the chain are only reached by the exceptions themselves, so the
  translator looks for them by their shape.
- The game finds its data: it asks where its program is, and the
  runtime answers with the whole path. The attributes of the files
  and the listing of the folders are the ones of the machine, and the
  long path of Windows is understood.
- The stack of the guest is watched: when it leaves the place where it
  belongs, the game stops there and says how it got there.
- The licence of the project is GPL-2.0-or-later, so the code of the
  other recompilers under GPL-2 can be used.
- The launcher says where the game program is built, so it can be
  started by hand too.
- The code of the game is built as many crates: sixteen crates of
  blocks, the core that runs them and the runtime, so the compiler
  works on all of them at the same time. The build of the translated
  game takes about three minutes.
- The calls of Windows take their arguments off the stack, the way the
  game expects: `wsprintfA` and `wvsprintfA` were left to the
  caller, and the stack of the game went off by twelve bytes at every
  call. The game was crashing while it wrote the report of its errors.
- The maps of the multiplayer are found with the name of the mission:
  the game asks for `448-2-Island 3.map` and the copy of the game has
  `448-2-island_3.map`. The runtime looks for the file that answers
  to the name of the mission.
- The registry of the game has the three values that it asks for and
  that were not there: `InPatch` of the key of the patches,
  `SystemBackBuffer` of the general settings and `Seed` of the class
  of DirectDraw. The query that failed left the error of a file that is
  not there, and the game threw an exception at the start-up.
- The handle of a key that the game creates comes back in the eighth
  argument, where Windows puts it. The runtime wrote it in the seventh,
  the place of the security attributes: the game read zero as the handle
  of the key of the patches, asked the registry with it, and the C library
  of the game threw a C++ exception at the start-up. The game goes on
  now: it reads its settings, opens the key of the patches and looks for
  the files of the patch.
- `RtlUnwind` takes the frame where the unwinding stops, the address the
  game comes back to, the record of the exception and the context of the
  dispatcher. The runtime was taking the address the game comes back to
  as the record of the exception, and the flag of the unwinding was
  written four bytes after it, in the code of the C library of the game.
  The game stops at 0x00623DEE all the same: the record of the exception
  was not the reason the `catch` was not taken.
- The chain of the handlers of the thread is left as it is when the
  exception is given to them: Windows asks every handler of the chain,
  one after the other, and the frames are all there when the stack is
  unwound. The runtime was taking the frames out of the chain as it
  asked them, so the unwinding of the stack found no frame at all and
  the clean up of the frames between the exception and the `catch` never
  ran.
- The unwinding of the stack takes the frames out of the chain before it
  asks their handlers, and it asks them with the context of the thread
  and with the dispatcher of the system, the way Windows does.
- The size of a block of the heap is the size that was asked for, and a
  block that grows keeps the content it had: the game asks the size of
  the blocks thousands of times while it arranges the heap of its
  library.
- The memory that `VirtualAlloc` gives starts on a page, as Windows
  does: the game counts the pages of its own pool with that alignment.
- A fault of the guest says what the memory around the registers held,
  so the reason of the fault can be read from the log of the run. The
  descriptor of the pool of the game and the table of its pages are
  written down in full, with the pages that it committed.
- The pool of the memory of the game was read with the decompiler of
  Ghidra: the manager of the pool is the function at `0x00628866`, it
  takes the size of a block and gives the address of a page of one of
  the pieces of the arena. The instruction that faults, `0x00628B23`,
  is `mov [ecx+edx-4], ecx`: the pool writes at the end of the page
  what is left of it, and what it has in hand is the address of a
  block, because the list of the blocks of the piece was built in the
  wrong place: the translator multiplied the number of an `imul` with
  three operands by itself, and the list was built in the middle of the
  arena of the pool, where the game had its own data.
- The multiply of the processor with a number is translated the way the
  processor reads it: `imul` with three operands multiplies the source
  by the number. The game went past the pool of its own library, that
  was stopping it at `0x00628B21`, and it stops now at `0x0061BB51`,
  where the C library of the game looks at the record of an exception
  that is not there.
- The size of a region of the memory is a whole number of pages, as
  Windows gives it: the runtime was saying that a region was 32 bytes
  long, a size that Windows never gives.

- The record of the exception and the context of the thread have the
  layout of Windows: the address of the exception is at the twelfth
  byte of the record, the number of the parameters at the sixteenth and
  the parameters from the twentieth, and the context is the whole one,
  with the registers where Windows puts them. The runtime was writing
  everything four bytes further and the context was too small, so the
  C library of the game did not recognize the exception of C++ and let
  it go on to the next handler.
- The pointers that the C library of the game checks before it copies
  the object of the exception are answered: `IsBadReadPtr`,
  `IsBadWritePtr` and `IsBadCodePtr`. The game recognizes now the
  exception of C++ (`0xE06D7363`, three parameters, the magic
  `0x19930520`), gives it to the four handlers of the chain of the
  thread, and the fourth one finds its `catch`.
- The number of the arguments of `IsBadReadPtr` and `IsBadWritePtr` is
  the one of Windows, that is two: the third value that the C library
  pushes under them is the register that it saves, not an argument. The
  runtime took three arguments, the stack of the game went off by four
  bytes at every call of the C library, and the `catch` read the size
  of the copy of the object of the exception from a leftover of the
  stack. The game goes on now: it finds the `catch`, copies the object
  of the exception with its copy constructor and goes on.
- The game does not stop at `0x0060F010` any more. The block of the
  handler of the exceptions of the game was missing: the walk of the
  translator stopped at the first byte it could not read, and the table
  of jumps that comes after the function of the handler is data, not
  code. The whole function was lost with it, and the game stopped on
  its address. The walk of the translator ends the block where the code
  ends now: the handler is translated, and the game goes on to the
  message box of the error it did not handle and to the exit of the C
  library.
- The cases of a switch are found even when the table of the jumps does
  not begin at the address the jump names: the compiler of the C library
  puts the table next to it, and the jump reads it with an index that
  starts before it. The table was given up at the first word that was
  not code, and the cases of six switches of the `memmove` and of the
  `memcpy` were never visited.
- The address of a function that the game pushes is followed even when it
  does not start on a word: the handler of the exit of the C library is a
  single `ret` at `0x0061E6E2`, and the translator was leaving it out.
  The report of the translation does not change: the instructions that
  are not translated are still 416, and none of them is on the path
  that the game runs, they are the data of the program that the walk of
  the translator reads as code.
- The game does not stop on a missing block any more: it goes on to the
  end of the path of the error it did not handle and calls
  `ExitProcess(-1)`, where the runtime stops it. The exception of C++
  is still not taken by any handler of the chain of the thread: the four
  handlers answer that they do not take it, the game shows the message
  box of the error and goes out.
- The game can run the game: the lock that holds the dispatcher of
  the translated program is let go before the game runs, and a handler
  of an exception can run while another one is running. The runtime
  was keeping the lock for the whole run of the game, and the
  unwinding of the stack stopped there, without a word: the game did
  not come back from the handler of `0x00652D3A` and the run hung.
- The unwinding of the stack asks the handlers of the frames that are
  left with the frame they belong to, the way Windows does: the C
  library of the game reads the level of the frame from it, and it was
  reading the level of the frame where the unwinding stops. The clean
  up of the frames between the exception and the `catch` runs now: the
  game leaves its sections and closes the keys of the registry.

- The caller watches the function it calls: a function of the game can
  go on by itself, the way the catch of an exception does, and the frame
  of the caller is then gone with it. The translator called the catch
  landing pad like any other function, and the caller went on with the
  epilogue that is dead in the original program, where the registers are
  lost: the search of the catch ended at 0x00623DEE. The calls ask now
  the runtime if the game is where the call comes back to: the caller
  goes on with its own code when it is, and the game goes on where the
  function it called went when it is not. The game goes past
  0x00623DEE.
- The handle of a library that the game imports is never zero: Windows
  has loaded the libraries of the program, and the game asks for them by
  name. The runtime answered zero to every library but the program
  itself, and the game went into the branch of the error
  (`hKernel != NULL`) and threw a C++ exception that no handler of the
  chain of the thread took: it ended with `ExitProcess(-1)`. The
  runtime answers now with the handle of every library the game imports,
  and with zero for the ones it does not.
- The translator follows the addresses that the game keeps in a
  register, and not only the ones it pushes and calls: a function of
  the game keeps the address of the code that follows and gives it
  back, and the game calls it. The block was not translated and the
  game stopped on the address `0x00411642`. The functions go from
  29890 to 30042 and the blocks from 106835 to 107856; the
  instructions that are not translated are still 416.
- The bench builds the launcher every time: the launcher carries the
  runtime inside it, so a change of the runtime that is not built into
  it would be measured with the runtime of before.

- The game can be read with a decompiler: Ghidra with the server of
  `rea`, which writes the pseudocode of the functions of the game in
  the data folder.

## 0.1.0, first milestone

- The whole code of the game is translated: 22751 functions, 82980 basic
  blocks, 1682681 instructions. The functions the game calls without a
  name (the tables of the objects and the callbacks) are found by
  reading the pointers of the data of the program.
- The maths of the processor: the coprocessor of the numbers, with its
  stack of eight numbers, the multiplications with the two halves, the
  turns, and the flags that go in and out of the byte of the flags.
- DirectDraw is in the runtime: the tables of the methods of the
  version 1.0, the surfaces, the blit and the flip. The picture the game
  draws is written in the data folder.
- The window of the launcher shows the game: the picture it draws, and
  the mouse and the keys of the player go to the game.
- Every call of Windows the game imports has an answer: the number of
  the arguments comes from a table, and the calls that do not matter
  answer with a fixed value.
- The runtime is a crate of its own: a change in it does not make the
  whole translated game be built again.
- The translation of the whole game takes about forty seconds and the
  build about ten minutes: the code of the game is five megabytes of
  Rust.

- The translated game compiles again: the generated code is split in
  files, so the compiler works on them in parallel, and the whole build
  takes about twelve seconds instead of a minute.
- The import table of the game is repaired: every function of the
  system has an address, so the game can call it through a pointer.
- The call of the system leaves the address of the return where it
  belongs, so the stack of the guest is right again and the arguments
  of the calls arrive where they should.
- The runtime answers more of the calls of Windows: the heap, the
  memory of the program, the locale, the environment, the threads.
- With `RECOMP_TRACE=1` the guest says every call of the system it
  makes, with its arguments.
- The folder of the release: the launcher, the file of RecompLauncher,
  the readme and the licences, the same on every system.
- The file `.recomp.json` and the entry of Lutris: the project is found
  by the other lists of recomps too.
- The document of the compatibility: what every launcher ecosystem
  needs from us.
- The document of the improvements: what a 2026 version can be, for the
  picture, the sound, the speed and the texts.

- The launcher has a window: the player chooses the folder of the game,
  checks the copy, translates it, builds it and starts it, without the
  command line. The window speaks English and Italian.
- The setup step runs with no window for RecompLauncher: it prints the
  lines of its progress, keeps what it built, and builds again without the
  copy of the player.
- Everything the launcher writes is in one folder, the one RecompLauncher
  gives the game.
- The window and the setup step install the Rust toolchain when the
  machine has none, with rustup. Nothing is bundled with the launcher and
  no right is asked: Rust is MIT or Apache-2.0.
- The repository is scanned with betterleaks and gitleaks, in the build
  and before every commit.

- The launcher finds the player's copy of *The Settlers 3 - Ultimate
  Collection*, checks it and reads the languages it carries.
- The recompiler reads the game's PE file, walks its code from the entry
  point and writes Rust: one function per basic block.
- The runtime carries the guest state and answers the Win32 calls the game
  makes.
- The setup step translates the copy, builds the result on the player's
  machine and writes a translation report.
- The launcher speaks English and Italian.
- The RecompLauncher file lets the launcher set up and start the game.
- The runtime answers 43 of the Win32 calls the game makes; the others stop
  the game with the name of the call that is missing.
- The repository is scanned with gitleaks, in the build and before every
  commit.
- The open work is tracked with beads, the export is in
  `.beads/issues.jsonl`.
