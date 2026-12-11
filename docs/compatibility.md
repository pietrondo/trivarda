# Compatibility

This file lists the launcher ecosystems a static recompiler can plug into,
what each one needs from us, and what we already ship.

Nothing here touches the translation of the game. Every hook is a manifest
or a package around the translation, so adding one never changes the
translated code.

## What we do now

| Hook | Where | What it is |
| --- | --- | --- |
| RecompLauncher manifest | `recomplauncher.json` | inputs, prepare, start, config, settings, folders, actions |
| recomp.fyi description | `.recomp.json` | what the project is, for the board |
| Launcher program | `crates/s3-launcher/` | the window, the `prepare` and `run` commands |
| Lutris entry | `packaging/lutris/` | how Lutris starts the game on Linux |
| Release packages | `tools/package.ps1` | the folder of a release, the same on every system |
| Release workflow | `.github/workflows/release.yml` | Windows zip, Linux tar.gz and Linux AppImage |
| Data folder | `RECOMPLAUNCHER_DATA`, or the usual place | the build, the saves and the logs of the player |

The release folder carries `recomplauncher.json` next to the launcher, so
the manifest travels with the package and RecompLauncher finds it in the
release.

## RecompLauncher

RecompLauncher is a launcher for recompiled PC games. It installs and
updates them and shows a catalog of the ones that exist
(https://recomplauncher.com). The code is at
https://github.com/elripalda/RecompLauncher.

The hook is a manifest, `recomplauncher.json`, whose schema is at
https://recomplauncher.com/schema/recomplauncher.json. The format is
described in
https://raw.githubusercontent.com/elripalda/RecompLauncher/main/docs/ADD-SUPPORT.md
and in
https://raw.githubusercontent.com/elripalda/RecompLauncher/main/docs/DEVELOPERS.md.

The manifest may sit in the repository or in the release package. The
catalog entry of ReSettlered IV says `launcher_from: "release"`
(https://recomplauncher.com/pc-catalog-web.json), and its own notes say
the zip, the AppImage and the tarball carry the manifest
(https://raw.githubusercontent.com/fthomys/ReSettlered4/main/docs/launcher.md).

To be listed, a project sends it in on
https://recomplauncher.com/submit?platform=pc, in four steps: the
project, easy setup, details and art, review. A free developer account on
https://recomplauncher.com/dev is needed for a project on GitHub, and it
is approved by hand. The catalog is published as JSON at
https://recomplauncher.com/pc-catalog-web.json: it holds 2883 entries, of
which three are for Settlers games (JSettlers, Freeserf.net and
ReSettlered IV). Our project is not among them. The SDK is free and open
(https://recomplauncher.com/sdk).

A project can also ship a plugin, a `.rlplugin` file with a
`plugin.json`, that adds a page to the launcher
(https://raw.githubusercontent.com/elripalda/RecompLauncher/main/docs/PLUGINS.md).

| Point | Answer |
| --- | --- |
| What it is | a launcher and a store of recompiled PC games |
| Hook | `recomplauncher.json`, in the repo or in the release package |
| Do we touch the translation | no |
| Effort | S, the manifest is already there, only the submission is missing |

## recomp.fyi, the recomp.board

This is a file, not a launcher. A project writes `.recomp.json` at the
root of its repository and says what it is: the game, the platform it
works from, the kind of work, the status, the targets and the toolchain.
The specification is at https://recomp.fyi/spec and the JSON schema at
https://recomp.fyi/schema/v1.json. The board that reads the files is at
https://recomp.fyi/.

Every field is optional, but a new row needs `game`, `system` and
`type`, where `type` is `recomp`, `port` or `decomp`
(https://recomp.fyi/schema/v1.json).

There is a `launchers` field: a list of up to four files that tell a
launcher how to set the game up and start it, each with a `path` and an
`in`, which is `repo` or `release` (https://recomp.fyi/spec). The
name and the layout of such a file are the project's own choice.

A row is created either by committing the file, which needs no account,
or by the forms on https://recomp.fyi/add.

| Point | Answer |
| --- | --- |
| What it is | a description file every list can read |
| Hook | `.recomp.json` at the root of the repository |
| Do we touch the translation | no |
| Effort | S, one small file, and it can name our manifest |

## recomp.party

This is a tracker of playable recompilations and source ports
(https://recomp.party/). It scans GitHub every day and opens a pull
request for every new project it finds, and a person reviews it. A
project that is not found can be suggested with the form at
https://github.com/alfaiotadev/recomp.party/issues/new?template=suggest-project.yml.
The data is in the repository
(https://github.com/alfaiotadev/recomp.party).

The list of projects is in `data/projects.yaml`
(https://raw.githubusercontent.com/alfaiotadev/recomp.party/main/data/projects.yaml).
The only Settlers projects in it are `fthomys/ReSettlered2` and
`fthomys/ReSettlered4`. Our repository is in neither that file nor
`data/launcher.json`, both checked on 11 December 2026.

In `data/launcher.json` the entry of ReSettlered IV carries
`easy: true` and `own: true`
(https://raw.githubusercontent.com/alfaiotadev/recomp.party/main/data/launcher.json).
What those two flags mean exactly is not documented in the file, so it is
not verified.

| Point | Answer |
| --- | --- |
| What it is | a tracker that lists playable recomps |
| Hook | the repository itself, plus the suggestion form |
| Do we touch the translation | no |
| Effort | S, one form |

## Lutris

Lutris is a launcher for Linux games. A game is a YAML entry in
`~/.local/share/lutris/games/`.

The peer project s4-native uses it: its script
https://raw.githubusercontent.com/rengare/s4-native/master/tools/install_s4.sh
looks for the entry `settlers-iv-decomp-native-*.yml` and repoints its
`exe:` line at the binary it built. The instructions are in
https://raw.githubusercontent.com/rengare/s4-native/master/docs/BUILDING.md.

| Point | Answer |
| --- | --- |
| What it is | a launcher for Linux games |
| Hook | a `.yml` entry in the Lutris games folder |
| Do we touch the translation | no |
| Effort | S, one YAML file, M with an install script |

## Heroic

Heroic is a launcher for GOG games. It is not a place where a recomp is
published, but it is a place where the copy of the player lives.

ReSettlered IV reads the file `gog_store/installed.json` of Heroic,
and the same file of the Flatpak of Heroic, to offer the copy with "Use
this copy"
(https://raw.githubusercontent.com/fthomys/ReSettlered4/main/docs/launcher.md).
It does the same with the Lutris entries.

| Point | Answer |
| --- | --- |
| What it is | a launcher that owns the GOG copy of the player |
| Hook | read `gog_store/installed.json` and offer that copy |
| Do we touch the translation | no |
| Effort | S, a read-only search of one folder |

## Steam Deck and Linux

There is no manifest for a handheld. "Steam Deck" is only a name of a
target in the specification of `.recomp.json`
(https://recomp.fyi/spec). RecompLauncher records the handheld support of
a game in its catalog as a `handheld` field with the list of devices
(https://recomplauncher.com/pc-catalog-web.json).

Our AppImage already runs on a Steam Deck, because it is a Linux build
with the libraries it needs. Proton is not a case here: our Windows
build is a native program, not a Windows game that needs translation. We
found no Proton convention for static recompiles, so how Proton should
treat our build is not verified.

| Point | Answer |
| --- | --- |
| What it is | the same Linux build, played with a controller |
| Hook | none, the AppImage of the release is enough |
| Do we touch the translation | no |
| Effort | S for the label, M for the gamepad support |

## Batocera

Batocera is a system for TVs and handhelds that starts games from a
controller, with no desktop. The specification of `.recomp.json` names
it as a system that installs a game from a launcher file, and asks that
the setup step of such a file runs with no window, asks nothing, prints
its progress as text, ends with 0 and can be run again
(https://recomp.fyi/spec).

Our setup step already does that: `s3-launcher prepare` runs with no
window and prints the lines the launcher reads
(`docs/recomplauncher.md`).

The format Batocera reads is not fixed: the specification says the name
and the layout of a launcher file are the project's own choice
(https://recomp.fyi/spec). What Batocera accepts concretely is not
verified.

| Point | Answer |
| --- | --- |
| What it is | a console-like system that installs games from launcher files |
| Hook | a launcher file, whose format is the project's choice |
| Do we touch the translation | no |
| Effort | M |

## Flatpak and AppImage

An AppImage is a portable Linux program. We already ship one
(`.github/workflows/release.yml`), and ReSettlered IV ships one as well
(https://raw.githubusercontent.com/fthomys/ReSettlered4/main/docs/launcher.md).

A Flatpak is a packaging format for Linux. RecompLauncher ships a
Flatpak of the launcher itself, under `packaging/flatpak`
(https://github.com/elripalda/RecompLauncher). That is the launcher, not
the games it launches. We found no registry or convention that publishes
a recompiled PC game as a Flatpak, so this is not verified.

| Point | Answer |
| --- | --- |
| What it is | packaging formats for Linux programs |
| Hook | the AppImage we already have, a Flatpak if we want one |
| Do we touch the translation | no |
| Effort | S for the AppImage, M for a Flatpak |

## RetroArch, EmulationStation and itch.io

These take the ROMs of console systems, or a program to run. Our game is
a PC game that the player owns as a folder.

RecompLauncher itself looks for console ROMs in the folders of the
emulators Dolphin, PCSX2, RPCS3, RetroArch, Cemu and Ryujinx, to find
the copy of the player
(https://raw.githubusercontent.com/elripalda/RecompLauncher/main/docs/GAME-SCANNER.md).
Our copy comes to us as the folder of the input of the manifest
(`recomplauncher.json`), so no ROM hook is needed.

We found no convention for static recompiles on itch.io, so that is not
verified.

| Point | Answer |
| --- | --- |
| What it is | launchers and stores for console ROMs |
| Hook | none, our copy is a folder |
| Do we touch the translation | no |
| Effort | none |

## RecompStore

RecompStore is the store of apps, emulators and tools behind
RecompLauncher (https://recompstore.com/). Its form asks what the project
is, a game port, an emulator, an app or a tool, and wants the release
file the store installs, and it can find a project on GitHub
(https://recomplauncher.com/submit?platform=pc).

Whether a PC recomp is accepted here, and what the entry needs, is not
verified.

| Point | Answer |
| --- | --- |
| What it is | a store, mostly of PS5 homebrew apps |
| Hook | a release file on GitHub, plus the form |
| Do we touch the translation | no |
| Effort | L, the fit for a PC recomp is not clear |

## The list of recompiled games

An open dataset of fan projects that turn console games into native
programs, published as JSON and CSV
(https://github.com/wangxiaoxiang5599/recompiled-games-list). The data is
in `data/recompiled-games.json`
(https://raw.githubusercontent.com/wangxiaoxiang5599/recompiled-games-list/main/data/recompiled-games.json).
Its README says the list is checked every day. Whether a project can add
itself is not verified.

| Point | Answer |
| --- | --- |
| What it is | a dataset of recomp projects |
| Hook | the repository, seen by the daily check |
| Do we touch the translation | no |
| Effort | S, if the list accepts entries from a project |

## aLobby

The aLobby is the multiplayer lobby of Settlers 3
(https://lobby.siedler3.net/). It has its own launcher, with patches and
a wider screen mode.

There is no manifest we could plug into: the hook would be the network
of the game, not a launcher file. A search found a repository named
`adrianer/alobby-src`, but its README was not reachable, so the layout
of that source is not verified.

| Point | Answer |
| --- | --- |
| What it is | the online lobby of Settlers 3 |
| Hook | the network of the game, not a launcher file |
| Do we touch the translation | yes, for online play |
| Effort | L, and it is not a packaging question |

## Recommended next steps

- Add `.recomp.json` at the root of the repository, with `game`,
  `system` and `type` (S). Done.
- Name `recomplauncher.json` in the `launchers` list of that file (S).
  Done.
- Send the project in on https://recomplauncher.com/submit?platform=pc,
  after a release (S).
- Suggest the project on recomp.party with its form (S).
- Ship a Lutris entry, a `.yml` in the games folder of Lutris (S).
  Done.
- Look for the copy of the player in the folder of Heroic, and offer it
  (S).
- Write a launcher file for Batocera, in a format it accepts (M).
- Put the gamepad support of the Linux build in, for the Steam Deck (M).
- Publish a Flatpak of the launcher, if the Linux build needs one (M).
- Look at RecompStore, and at the list of recompiled games, before
  deciding (M).
