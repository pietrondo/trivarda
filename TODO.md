# TODO

High-level open work. The detailed log of changes and measurements is in
[docs/roadmap.md](docs/roadmap.md); the task tracker is Beads (`bd ready`).

## Before the next release

- [ ] Win the battle at the enemy Guard Tower of the tutorial and verify
      the end sequence (the messages 58 and 59). The tutorial reaches the
      message 57, the instructions of the battle, and the game saves the
      state of the battle in the slot 1 of the saves: the orders of the
      attack are tried in minutes with `tools/bench/battle-attack.txt`.
      The rubber band selects released soldiers only from grass, the
      selection persists across the minimap and the right click on the
      enemy Guard Tower sends them north to fight (roadmap 134,
      battle-attack6). What is missing is the army: two bowmen are not
      enough against the six defenders. The Recruitment panel (Settlers
      tab) is empty after loading the save, while the same clicks in a
      fresh tutorial run show the Soldiers and Recruitment rows and train
      the army in 600 s. The Guard Tower panel buttons (Maximum and
      Minimum Garrison, plus and minus of the three weapons) work, but
      the panel of the game answers 5 s to 30 s after the click, so every
      run that looked at it sooner saw nothing (roadmap 138). The counts
      of the panel are the garrison of the tower that is selected, and
      the button "Maximum Garrison" sends the surplus of the garrison out
      (roadmap 143). The whole army of the colony is selected with four
      bands and the shift (roadmap 141): 4 Swordsmen, 3 Bowmen and 2
      Spearmen. It is not enough: the army dies at the camp, one by one
      as it arrives, and the Guard Tower of the enemy is still standing.
      The blocker is the recruiting, that produces nobody: the panel is in
      Manual mode with 15 Bowmen and 15 Spearmen ordered and none of them
      in training, in Automatic too (roadmap 139, bead pietr-3vub.2).
- [ ] Complete a first objective of the Beginner I scenario and verify
      saving and reloading a game. The scenario loads, the briefing says
      to destroy the Roman colony in the north of the island and a soldier
      can be selected and moved (roadmap 135, run scenario-play18); the
      games save and reload in `{data}/saves`. What is missing is the
      state code of the mission (not in the map text) and one objective
      played to the end (beads `pietr-3vub.4` and `pietr-3vub.4.1`).
- [ ] Validate a clean setup and a launch on Windows: the setup from an
      empty folder and the portable zip of the release are checked, the
      launch of the installed game is not (roadmap 121).
      Checked with the released package of 0.1.19: the zip unpacked in
      an empty folder, the setup from an empty data folder translates and
      builds the game in 102.6 s and the game of the player starts from
      the packaged launcher (3 frames, 1.05 s, the menu at 0x004631C9).
      The launch of the game in the window of the player is still to see
      with the eyes (roadmap 143).
- [ ] Keep the first build of the translated game as fast as possible;
      the launcher tells the player that compiling can take several
      minutes. The build of the translated game takes 1m04s from an empty
      folder: it is the profile that is left to keep fast (roadmap 121).
      The build of the 0.1.19 took 1m32s on a machine that was busy with
      the bench of the battle: the profile is the same and the difference
      is not measured (roadmap 143).

## After 0.1.1, by parts

Each part below is work of its own, with its own proof. The first part
of the list is the one being worked on now.

- [ ] **The game of the player**: the campaigns of The Settlers III and
      of Quest of the Amazons from the beginning to the end, the map
      editor, the gamepad and the remappable controls, the monitor modes
      and the widescreen. The 16:9 choice asks the game for its widest
      mode (1024x768) and the launcher stretches the picture: the world
      is still 4:3, waiting for a native 16:9 layout and the graphics to
      draw it (beads `pietr-3vub.25`, `pietr-3vub.36`).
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
