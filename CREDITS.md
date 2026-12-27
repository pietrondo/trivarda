# Credits

The Settlers 3 Recomp is written by Pietro Capriata and by the people who
help in the issues and in the pull requests.

## The model

The method and the shape of the project follow
[ReSettlered IV](https://github.com/fthomys/ReSettlered4) and
[ReSettlered II](https://github.com/fthomys/ReSettlered2) by fthomys,
under GPL-3.0-or-later: recompilers that translate the code of the game
on the player's machine, with a runtime that answers the calls of the
platform. The code here is new.

## Third party code

| What | License | What it does |
|---|---|---|
| [Capstone](https://www.capstone-engine.org/) (through the `capstone` crate) | BSD-3-Clause | Reads the x86 code of the game |
| [sha2](https://github.com/RustCrypto/hashes) (through the `sha2` crate) | MIT OR Apache-2.0 | Checks the copy of the game |
| [Rust](https://www.rust-lang.org/) and its crates | MIT OR Apache-2.0 | The language the project is written in |

The licenses of the crates are in their own repositories and in the
`Cargo.lock` of this project.

## The game

*The Settlers III* and *Quest of the Amazons* were made by Blue Byte, now
part of Ubisoft. The GOG release is sold by GOG.com. The game, its name,
its logo and its contents belong to their owners. Nothing of them is part
of this project.
