# RecompLauncher

The file `recomplauncher.json` at the root of the project tells
RecompLauncher how to set the game up and how to start it. The format is
the one of the
[RecompLauncher SDK](https://recomplauncher.com/sdk); the schema is
<https://recomplauncher.com/schema/recomplauncher.json>.

## What the file says

| Part | What it does |
|---|---|
| `inputs` | The one input is the folder GOG installed the game in. The launcher checks that `S3.EXE` is in it |
| `prepare` | The setup step: `s3-launcher prepare --game=...` translates the copy and builds it, with no window |
| `start` | The game: `s3-launcher play --game=...` starts the translated game in its window, and `opens` says that the player sees the game, not the window of the launcher |
| `config` | The settings of the launcher, in `{data}/settings.toml`, with the folder of the copy in `game_folder` |
| `settings` | The language of the launcher and the language of the game, in the launcher's page |
| `folders` | The build, the saves and the logs of the player |
| `saves` | Where the game keeps its saves: the launcher backs them up and carries them to the account of the player |
| `actions` | Buttons that open the folder of the saves and of the logs |
| `exit_codes` | What the player reads when the game stops with an error |

## The data folder

Everything the launcher writes is in one folder: the data folder. Under
RecompLauncher it is the `{data}` of the game, given in the environment
as `RECOMPLAUNCHER_DATA`, so everything stays with the game. Outside it,
the launcher uses the usual place of the system:

| System | Data folder |
|---|---|
| Windows | `%APPDATA%\the-settlers-3-recomp` |
| Linux | `~/.local/share/the-settlers-3-recomp` |
| macOS | `~/Library/Application Support/the-settlers-3-recomp` |

The translated game is in `build` inside it. It holds the game's code, so
it stays on the machine of the player and is never shared.

## The setup step

The setup step needs a Rust toolchain (`cargo`) on the machine, because
the translated game is Rust source that is compiled there.

It runs with no window, asks nothing and says what it is doing with the
lines RecompLauncher reads:

```
progress 0.2 Translating the code of the game
progress 0.6 Building the translated game
progress 1 The translated game is ready
```

- when the build of that copy is already there, it prints
  `progress 1 Already built` and ends at once;
- when the copy is wrong, it prints `wrong-input game ...` and ends with
  a code that is not zero;
- it keeps what it made in `build`, but still reads assets from the
  original GOG folder. Keep that folder after setup; do not copy it into
  the release or delete it after building;
- `build/build.version` is written when the build is finished, and it is
  the file the manifest names as `done`.

## The Rust toolchain

The translated game is Rust source, so it is compiled on the machine of
the player. When that machine has no Rust, the setup step installs a
portable toolchain inside the data folder with the official rustup
installer, from the official servers of the Rust project.

| Point | What it means |
|---|---|
| Nothing is bundled | The release holds the launcher only. The toolchain is never shipped: it is downloaded by the player, on their machine |
| The licences | Rust is MIT or Apache-2.0, and rustup is MIT. No rights are asked and no licence has to be accepted |
| Standalone | `CARGO_HOME` and `RUSTUP_HOME` point to `<data>/toolchain/cargo` and `<data>/toolchain/rustup`; nothing is written to the user profile or the system |
| No rights of the administrator | rustup runs as the player, never as the administrator |
| Windows | The GNU toolchain is taken, because it carries its own linker and needs no Visual Studio, whose licence is a EULA |
| The tick of the player | In the setup screen there is a tick, "Install the Rust toolchain". It is off until the player ticks it, and then the toolchain is downloaded |

The setup step says what it does while it works, and it ends with the
reason when it cannot go on.

## The cloud saves

The launcher copies the saves of the game after every session: the last
ten stay on the computer of the player, and a player who signs in can
send them to their account and pick them up on another computer.

Two places are declared, in this order:

| Place | What it holds |
|---|---|
| {data}/saves | the saves of the game: the folder `Save` of the original program is redirected here |
| {data}/settings.toml | the settings of the launcher |

The rules of the SDK, and they are the reason the order is written
down:

- the number of the entries and their order must not change between
  releases: a backup and a cloud save match the copies by position, so
  the first entry always means the same place;
- the old place is never kept in the list, only the new one;
- the cache of the game is never copied, so a shader cache does not
  fill the copies of the saves;
- for the build of Android the saves have to be in the shared storage
  of the phone (the place a file manager opens) and the manifest has to
  say so with `android_saves` and `android_saves_shared`: there is no
  build for Android yet, so the two keys are not there.

## The badge

The [README](../README.md) has the badge of RecompLauncher. When the
recomp is listed on <https://recomplauncher.com>, the badge is changed to
the page of the recomp.
