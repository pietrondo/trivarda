# TODO

High-level open work. The detailed log of changes and measurements is in
[docs/roadmap.md](docs/roadmap.md); the task tracker is Beads (`bd ready`).

## Before the next release

- [ ] Win the battle at the enemy Guard Tower of the tutorial and verify
      the end sequence (the messages 58 and 59). The tutorial reaches the
      message 57, the instructions of the battle, and the game saves the
      state of the battle in the slot 1 of the saves: the orders of the
      attack are tried in minutes with `tools/bench/battle-attack.txt`.
      What is missing is the selection of the soldiers of the colony: the
      rubber band of the bench opens the panel of a building when it
      starts on one (roadmap 122).
- [ ] Complete a first objective of the Beginner I scenario and verify
      saving and reloading a game. The scenario loads and the games save
      and reload in `{data}/saves`; what is missing is one objective
      played to the end (beads `pietr-3vub.4` and `pietr-3vub.4.1`).
- [ ] Validate a clean setup and a launch on Windows: the setup from an
      empty folder and the portable zip of the release are checked, the
      launch of the installed game is not (roadmap 121).
- [ ] Keep the first build of the translated game as fast as possible;
      the launcher tells the player that compiling can take several
      minutes. The build of the translated game takes 1m04s from an empty
      folder: it is the profile that is left to keep fast (roadmap 121).

## After 0.1.1, by parts

Each part below is work of its own, with its own proof. The first part
of the list is the one being worked on now.

- [ ] **The game of the player**: the campaigns of The Settlers III and
      of Quest of the Amazons from the beginning to the end, the map
      editor, the gamepad and the remappable controls, the monitor modes
      and the widescreen. The 16:9 runs in the launcher: the screen is
      1280x720 and the world is still 4:3, waiting for the fourth branch
      of the table of the layout (bead `pietr-3vub.36`).
- [ ] **The sound**: the music of the CD is in the runtime and the
      effects go through DirectSound, but the game has not been heard
      playing the tracks of the copy of the player yet (bead
      `pietr-3vub.28`).
- [ ] **The picture**: the renderer on the graphics card, with the
      DirectDraw surfaces and blits on the GPU (the measured share of the
      copy and of the snapshot is in roadmap 86), and the bigger
      pictures of the copy derived on the machine of the player (beads
      `pietr-3vub.25`, `pietr-3vub.26` and `pietr-3vub.29`).
- [ ] **The input and the network**: the DirectInput devices pressed by
      the player, and the DirectPlay multiplayer with a real address to
      play at and another player.
- [ ] **The files of the game**: the bodies of the pictures of `GFX`
      and of the maps, which are written down and checked but not
      decoded yet (`docs/formats.md`).
