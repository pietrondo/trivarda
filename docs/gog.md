# The GOG release

## The product

| What | Value |
|---|---|
| Name | The Settlers 3 - Ultimate Collection |
| Product id | 1207659185 |
| Slug | `the_settlers_3_ultimate_collection` |
| Store page | <https://www.gog.com/en/game/the_settlers_3_ultimate_collection> |
| System | Windows |
| Game version | 1.60, the patch 1.6 of the game |

The game version 1.60 is the last patch of *The Settlers III - Gold
Edition* and *Quest of the Amazons* together. GOG has shipped it in
several builds:

| Build | When |
|---|---|
| 1.60 | 2018 |
| 1.60 hotfix | 2018 |
| 1.60 v2 | 2019 |
| 1.60 v3 win11 fix | 2025 |

The launcher checks the copy it finds and says whether it is the build the
recompiler knows. A build it does not know is translated anyway, but the
translation may be wrong.

The copy is looked for in the usual places of GOG and on every drive of
the machine, because GOG installs the game wherever the player made it.

## The languages

GOG sells the English, the German and the Polish texts of the game, each
in its own installer. The launcher reads the language from the GOG
information file of the copy and writes it in its settings. The files of
the pictures hold the texts of every language in one table, so the game
can speak another language than the copy: the runtime gives it the block
of the language the player chose (`docs/languages.md`).

## The files of a copy

| Path | What it is |
|---|---|
| `S3.EXE` | The game. 32 bit PE, the file the launcher translates |
| `S3_multi.EXE` | The same game with the serial number check |
| `S3.DAT`, `S3CD1.DAT`, `S3CD2.DAT` | Small data files of the game |
| `S3MCD1.DAT`, `S3QOTA1.DAT` | Data files of *Quest of the Amazons* |
| `S3GOLD1.DAT`, `S3GOLD2.DAT` | Data files of the gold edition |
| `GFX\` | The pictures of the game, one file per chapter |
| `S3\` | The maps and the data of *The Settlers III* |
| `S3QOTA\` | The maps and the data of *Quest of the Amazons* |
| `SND\` | The sounds of the game |
| `MUSIC\` | The music, as OGG files |
| `SOLUTION\`, `TIPS\`, `MANUAL\` | The manual and the tips in the browser |
| `S3Editor\` | The map editor of the game |
| `goggame-1207659185.info` | What GOG installed, with the languages |

### The separate patch of the setup

GOG ships the v3 build as a full setup and, for the copies of v2, a
separate patch installer (`patch_...exe`). The launcher recognises the
patch by its content: it is an Inno installer that carries `xdelta3.exe`
in its temporary files, while a setup of the game carries `S3.EXE` in its
header. The path given to the launcher may be the setup, the patch or the
folder that holds both (`installer::installer_for`).

The patch was unpacked to check it: it contains the GOG patcher tools and
the new GOG metadata (`goggame-*.script`, per-language `.info`, and three
`.hashdb` databases) and no game file or `.diff` payload. Its `xdelta3` and
`VPatch` tools are part of the GOG patcher template and are not run. The
game files of v2 and v3 are the same (`S3.EXE` has the known build hash),
so the setup already gives the v3 game; the launcher writes the patch's
metadata over the copy laid out from the setup: the new script, the `.info`
of the copy's language and the `.hashdb` whose listed files match the copy
(`crates/s3-launcher/src/patch.rs`). The online support actions of the
patch (`supportData` of `goggame-*.script`) are not needed by Trivarda and
are not run.

The two executables are the same program with seven bytes apart: one has
the string `SingleNumber`, the other `SerialNumber`. GOG starts
`S3.EXE`, the one without the serial number check.

### Single player and the serial number

The game reads the installed copy's `SingleNumber` value for single-player
scenarios. On Windows the guest reads it from the 32-bit Windows registry;
when the registry has no value (on Linux, or for a copy laid out from the
installer) it reads the `regs.cmd` next to `S3.EXE`, the GOG installer
script that writes the same registry value. It does not write to the real
registry, hardcode or ship a serial, or change the game's validation. If
neither source has the value, the game shows the serial prompt; the runtime
now turns typed keys into `WM_CHAR` messages, so the field accepts input.
An existing translated build needs to be prepared again from the GOG folder
to pick up this change.

LAN multiplayer works through the `Multi-player Game: LAN` menu of
`S3.EXE`: the runtime provides a TCP/IP DirectPlay service provider, finds
hosts with a UDP query on port 46460, opens a TCP session, and relays
players (including their ready data) and game messages between Trivarda
instances. Host and client were verified entering the map together.
Password-protected LAN sessions are supported: `Open` and `SetSessionDesc`
read the password of `DPSESSIONDESC2`, `EnumSessions` and `GetSessionDesc`
report `DPSESSION_PASSWORDREQUIRED`, and a wrong password returns
`DPERR_INVALIDPASSWORD` (covered by a host/join test). The separate
`S3_multi.EXE` shortcut with the serial check and Internet multiplayer are
not supported; the LAN menu does not ask for a serial when `SingleNumber`
comes from the copy.

The standalone scenario bench reproduced a stop before map selection.
The GDI text measurement handler read the display context as the
string pointer and wrote a size to the count output. The runtime now
uses the [documented Win32 arguments](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-gettextextentexpointa).
The regression test exercises a partial fit and all three outputs.
See [bench.md](bench.md) for the standalone scenario check.

## What the launcher reads

- `S3.EXE`: the file that is translated and the file whose hash is
  checked.
- `goggame-*.info`: the languages of the copy.
- `GFX`, `S3`, `S3QOTA`, `SND`: checked to be there, because the game
  cannot run without them.

## What the launcher writes

Nothing in the game folder. Everything goes into the
[data folder](../README.md#where-the-launcher-writes).

## Scenario map enumeration

The map-type tab opened without a runtime stop but displayed an empty list.
Two independent Win32 regressions were reproduced with synthetic fixtures:
FindNextFileA returned zero after writing the next entry, and the wildcard
enumerator returned dot entries even for an extension-only filter. Success
now returns nonzero; end of search returns zero with ERROR_NO_MORE_FILES.
Extension-only searches return only matching entries, with case-insensitive
matching for the original map extension. On the rebuilt GOG English 1.6
copy, the scenario list shows Beginner I, II and III. A baseline trace
shows a search for the single-player map wildcard, a single FindNextFileA
call and then FindClose. This verifies map enumeration and display, not
loading or input on the map.
