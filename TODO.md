# TODO

High-level open work. The detailed log of changes and measurements is in
[docs/roadmap.md](docs/roadmap.md); the task tracker is Beads (`bd ready`).

## Before the 0.1.0 release

- [ ] Rerun `tutorial-sem1` with the faster build, win the battle at the
      enemy Guard Tower and verify the end sequence (v19 finished its
      script at message 22; see roadmap 87).
- [ ] Complete a first objective of the Beginner I scenario and verify
      saving and reloading a game.
- [ ] Validate a clean setup and launch on Windows and Linux (portable
      zip, Linux tarball and AppImage).
- [ ] Keep the first build of the translated game as fast as possible; the
      launcher tells the player that compiling can take several minutes.

## After 0.1.0

- [ ] Renderer on the GPU: DirectDraw surfaces and blits on the graphics
      card (the measured copy/snapshot share is in roadmap 86).
- [ ] Sound: DirectSound/Miles, music, effects and voice output.
- [ ] DirectPlay multiplayer and DirectInput devices.
- [ ] Formats of the files of the game (GFX pictures, maps, `S3` data).
- [ ] Campaigns of The Settlers III and Quest of the Amazons, the map
      editor, gamepad and remappable controls, monitor modes and widescreen.
