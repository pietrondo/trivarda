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
| `prepare` | The setup step: `s3-launcher setup` translates the copy and builds it |
| `start` | The game: `s3-launcher run` starts the translated game |
| `config` | The settings of the launcher, in `{data}/settings.toml` |
| `settings` | The language of the launcher and the language of the game, in the launcher's page |
| `folders` | The saves and the logs of the player |
| `actions` | A button that opens the folder of the saves |

## The data folder

Everything the launcher writes is in the data folder of the player:

| System | Data folder |
|---|---|
| Windows | `%APPDATA%\\the-settlers-3-recomp` |
| Linux | `~/.local/share/the-settlers-3-recomp` |
| macOS | `~/Library/Application Support/the-settlers-3-recomp` |

The translated game is in `build` inside it. It holds the game's code, so
it stays on the machine of the player and is never shared.

## The setup step

The setup step needs a Rust toolchain (`cargo`) on the machine, because
the translated game is Rust source that is compiled there. The step writes
`build/report.md` when it is done, which is the file the manifest names
as the sign that the setup has run.

## The badge

The [README](../README.md) has the badge of RecompLauncher. When the
recomp is listed on <https://recomplauncher.com>, the badge is changed to
the page of the recomp.
