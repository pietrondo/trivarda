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
| `start` | The game: `s3-launcher run --game=...` starts the translated game |
| `config` | The settings of the launcher, in `{data}/settings.toml`, with the folder of the copy in `game_folder` |
| `settings` | The language of the launcher and the language of the game, in the launcher's page |
| `folders` | The build, the saves and the logs of the player |
| `actions` | Buttons that open the folder of the saves and of the logs |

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
- it keeps what it made in `build`, so a new release can build again
  without asking for the copy (`keeps_copy` in the file);
- `build/build.version` is written when the build is finished, and it is
  the file the manifest names as `done`.

## The badge

The [README](../README.md) has the badge of RecompLauncher. When the
recomp is listed on <https://recomplauncher.com>, the badge is changed to
the page of the recomp.
