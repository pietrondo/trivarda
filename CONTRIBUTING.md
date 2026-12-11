# Contributing

Issues and pull requests are welcome.

## Before a pull request

- `cargo test` is green.
- The docs are current: the page of what changed is changed in the same
  commit.
- Nothing of the game is in the change.
- The change is the smallest one that works.

## What helps most

- An instruction the translator does not know yet, with the address and
  the bytes. The list is in `build/report.md` in the data folder.
- A Win32 call the runtime does not answer yet, with the name of the
  import.
- A bug in the translation, with the address and what the game should do.

## The work is tracked with beads

The open work is in the tracker of the project:

```
bd list
bd create "What to do" -t task
bd close <id>
```
