# Architecture

## What this project is

The Settlers 3 - Ultimate Collection is a Win95 program: a 32 bit PE file
(`S3.EXE`) that calls Win32 and draws with DirectDraw. This project turns
that program into Rust, on the player's machine, and runs it on Windows and
Linux without Wine.

The parts:

| Part | Where | What it does |
|---|---|---|
| The launcher | `crates/s3-launcher` | Its window finds the copy of the game, checks it, translates it, builds it, starts it |
| The recompiler | `crates/s3-recomp` | Reads the PE file, walks the code and writes Rust |
| The runtime | `crates/s3-runtime` | Holds the guest state and answers the Win32 calls |

The launcher copies the runtime and the PE reader into the crate it builds
(`crates/s3-launcher/src/setup.rs`), so the built program needs nothing
but the Rust standard library.

## The translation

The game is not run by an interpreter. Its instructions become Rust
statements, and the Rust compiler does the rest. The steps:

1. **Read the PE file** (`s3-recomp::pe`). The reader takes the DOS
   header, the PE header, the sections and the import table. It is a
   standalone file, so it can be copied into the crate that is built on the
   player's machine.

2. **Walk the code** (`s3-recomp::analyze`). The walk starts at the entry
   point and follows the calls. Every function is split into basic blocks:
   a block ends at a jump, at a return or at the end of the code. The
   blocks a function jumps to are walked too.

3. **Write Rust** (`s3-recomp::codegen`). Every basic block becomes a Rust
   function that takes the guest state and returns where to go next:

   ```rust
   #[allow(dead_code)]
   fn bb_00401000(cpu: &mut Cpu) -> Flow {
       let __v = cpu.r(Reg::Eax);
       cpu.sr(Reg::Eax, __v);
       Flow::Next(0x00401005)
   }
   ```

   The registers, the flags and the memory are the fields of `Cpu`. The
   arithmetic is in the runtime, so the flags are the same everywhere.

4. **Run it** (`s3-runtime`). The guest memory is flat: the loaded module
   at its own address, a heap above it, the thread information block and a
   scratch area for strings at the top. The Win32 calls the game makes are
   answered by `s3-runtime::win32`, with the arguments taken from the
   guest stack the way stdcall does it. Live DirectDraw frames reach the
   launcher over zero-copy shared memory (`s3-runtime::frame_shm`, falling
   back to `frame.raw` standalone), and DirectSound buffers mix through
   the zero-dependency PCM engine (`s3-runtime::audio`, `winmm` `waveOut`
   on Windows).

5. **Read and write the files of the game**. The game reads from its own
   folder, which the launcher opens as the working directory of the
   translated game. What the game writes goes into the data folder of the
   launcher, which it gets in the environment variable `RECOMP_DATA_DIR`.
   The copy of the player is only ever read.

The generated game is compiled with `opt-level = 3` for every
crate. The rare stops of `s3-runtime` (memory out of range and stack
pointer outside its stack) are `#[cold] #[inline(never)]` helpers, which
keeps the hot paths small enough for LLVM to optimize and inline without
duplicating the error formatting. On the test machine this cut the
tutorial probe's active frame interval from 29.5 s to 9.0 s (about 40 fps
against 12). The size-optimized build of the blocks (`opt-level = "z"`)
was measured and rejected: it made the game four times slower (8.5 fps
against 41 at 1024x768), and the whole build with `opt-level = 3`
compiles in 1m04s, faster than the 1m49s of the size-optimized one.
Details are in entries 86 and 120 of [roadmap.md](roadmap.md), and the
pipeline through the code of the game is in [development.md](development.md).

## What is not translated yet

An instruction the translator does not know becomes a call to
`crate::unsupported`, which stops the game and says at which address it
stopped. The list of them is in the translation report, in the data folder
of the player. Nothing is guessed: an address is never guessed, and a
missing import stops the game with the name of the import.

The audit of 1 January 2027 (release 0.1.29, `docs/roadmap.md` entry 160)
found the report with 29,838 candidate function starts, 160,763 basic
blocks, 11,220,937 instructions and 0 untranslated entries. The generated
`part_*` crates hold exactly 160,763 `bb_*` functions and no call to
`s3_runtime::unsupported`, and every one of the 219 imports of `S3.EXE`
has an entry in the runtime `SUPPORTED` / `ANSWERS` tables. A path that
only runs when the game asks for a function at run time remains the
moment-to-moment check: an unknown target stops the game and says its
address.

The rules of the translation:

- Only 32 bit x86 is translated, the same as the game.
- The operations on 8, 16 and 32 bits are the operations of the processor,
  with the flags of the size that was used.
- The instructions with a memory target are translated through the runtime,
  so the flags are the same as for a register.
- The segments `fs` and `gs` point at the thread information block of the
  runtime.
- The string instructions (`movs`, `stos`, `scas`) are translated,
  with and without `rep`.
- An indirect call or jump reads its target at run time and looks it up
  among the generated blocks or import trampolines. It does not interpret
  the bytes of a target that has not been discovered.
- Function discovery follows direct calls and known switch tables, and
  considers code pointers found in PE sections. The pointer scan includes
  the last complete word of each section; incomplete trailing bytes are
  ignored.

### Measuring coverage

The translation report counts discovered starts, emitted blocks and visits
by the decoder. Starts found by pointer heuristics are candidates, not an
authoritative symbol list; overlapping walks can visit an instruction
more than once. A report entry can come from data mistaken for code.
Neither the instruction count nor subtracting the reported failures gives
a completion percentage for the original game.

Separate confirmed game targets missing from translation, actual
unsupported instructions and missing runtime imports. A menu or tutorial
run is only one integration check. Use separate runs for campaign,
standalone scenario, combat and save/load, and verify that each run
reaches its intended screen or state, not just that the script exits.

For comparison, [N64Recomp](https://github.com/N64Recomp/N64Recomp)
uses symbol metadata and function lookups for indirect calls.
[XenonRecomp](https://github.com/hedge-dev/XenonRecomp) uses executable
metadata and static analysis, with explicit corrections for ambiguous
function boundaries and jump tables. Both approaches motivate validating
targets instead of treating every byte in a code section as code.

## Why the translation happens on the player's machine

The translation is made from the player's own copy of the game. Nothing of
the game is in this repository and nothing of it is in a release, so the
project never distributes the game's code. See [LEGAL.md](../LEGAL.md).

The price is that the player needs a Rust toolchain to build the
translated game. When the machine has none, the launcher installs it there
with rustup, from the official servers of the Rust project, and says what
it is doing while it works. Nothing of the toolchain is in the release:
see [development.md](development.md).
