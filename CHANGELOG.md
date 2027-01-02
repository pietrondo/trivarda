# Changelog

## 0.1.32, 2 January 2027

- 16:9 is now a native 1280x720 layout (world area 1048 px, side panel
  232 px, mode 3 tables). The crash at `0x005C1FCF` was a heap overflow in
  `FUN_0051f110`'s 816,928-byte object when the world width was over 1048
  (the write at `0x00522F60` runs 640 bytes past the block at 1064 and
  corrupts the next heap object). The launcher turns the native wide
  layout on again for the 16:9 choice; menu-to-game start and the first
  tutorial arrow were verified headless at 1280x720.

## 0.1.31, 1 January 2027

- The 16:9 setting no longer enables the experimental native wide layout:
  at 1280x720 the tutorial message crashed the guest at `0x005C1FCF` when
  the world area was wider than 1048 pixels. 16:9 keeps using the widest
  mode (1024x768) stretched to fill the screen. The experimental
  `TRIVARDA_NATIVE_WIDE=1` switch remains env-only, keeps the 370 px UI box
  centred (`0x00730F20 = 825` for 1280) and has a unit test.
- The recruitment panel was verified on the fresh tutorial run: the
  captures show the recruit orders and the soldiers trained around the
  barracks (bead `pietr-3vub.3.2`).
- Legal and privacy notes now cover enlarged pictures derived locally by
  the player from the copy, which stay in the player's data folder.

## 0.1.30, 1 January 2027

- "Bigger pictures" now runs the whole FSR 1 pipeline on the graphics card
  in two passes (`crates/s3-launcher/src/gpu_upscale.rs`): FSR 1 EASU
  upscales the frame into an offscreen texture of the viewport and FSR 1
  RCAS sharpens it onto the screen, with the sharpness at 0.2 stops
  (`RCAS_SHARPNESS`) and the adaptive noise guard of RCAS. The offscreen
  texture follows the size of the viewport, and the ordinary filtered
  picture stays underneath as fallback. Verified live on the game menu of
  the GOG copy.

## 0.1.29, 1 January 2027

- The launcher recognises a separate GOG patch installer
  (`patch_...exe`) by its content (its temporary `xdelta3.exe`, where the
  setup header carries `S3.EXE`) and accepts the setup, the patch or the
  folder holding both (`installer::installer_for`). The patch carries the
  v3 metadata and no game file; the launcher writes its script, the
  `.info` of the copy's language and the matching `.hashdb` over the copy
  laid out from the setup (`crates/s3-launcher/src/patch.rs`).
- The game view has a Guide: the "Guide" button of the toolbar or of the
  corner tab, or `F12`, opens a panel with the window keys (fullscreen,
  zoom, scroll), the game controls with the current bindings, the
  options, the save, backup, log and settings paths, the LAN multiplayer
  steps and troubleshooting. It closes with `Esc`, a click outside or the
  X (`crates/s3-launcher/src/gui/guide.rs`, English and Italian).
- "Bigger pictures" now upscales the frame on the graphics card with a
  GLSL port of AMD FidelityFX FSR 1 EASU
  (`crates/s3-launcher/src/gpu_upscale.rs`, MIT, credited in
  `CREDITS.md`) instead of the CPU Scale2x filter: straight edges stay
  sharp and diagonals stay smooth at any window size and with the camera
  zoom. On the game menu the FSR frame measured 1.33x the edge energy
  (Laplacian RMS) of the plain linear stretch. Drivers without the shader
  interface keep the ordinary filtered picture.
- DirectPlay LAN sessions support the password of `DPSESSIONDESC2`:
  `Open` and `SetSessionDesc` carry it, `EnumSessions` and `GetSessionDesc`
  report `DPSESSION_PASSWORDREQUIRED`, the join handshake checks it and a
  wrong password returns `DPERR_INVALIDPASSWORD` (`dplay_net.rs`,
  `dplay_net_session.rs`, `dplay_session.rs`). Sessions without a password
  keep the old join flow. Internet multiplayer and `S3_multi.EXE` remain
  open.
- Translation audit of the GOG copy with this source: 29,838 candidate
  function starts, 160,763 blocks, 11,220,937 instructions and 0
  untranslated entries. The generated code contains 160,763 `bb_*`
  functions (all of them) and no call to `s3_runtime::unsupported`; all
  219 imports of `S3.EXE` have an entry in the runtime's `SUPPORTED` /
  `ANSWERS` tables.

## 0.1.28, 1 January 2027

- Fixed typing in the game: `TranslateMessage` now turns key-down messages
  into `WM_CHAR` for letters, digits, punctuation, Enter, Tab, Backspace and
  Escape (`crates/s3-runtime/src/win32_window.rs`,
  `crates/s3-runtime/src/window_keys.rs`), and the launcher sends punctuation
  keys and Shift presses (`crates/s3-launcher/src/gui/keys.rs`,
  `crates/s3-launcher/src/gui/game/draw.rs`). The serial and name fields now
  accept input.
- Carried over `SingleNumber` from the GOG copy's `regs.cmd` when the Windows
  registry has no installed value (Linux and copies laid out from the
  installer), so Single Player no longer shows the serial prompt on those
  systems (`crates/s3-runtime/src/registry_regs.rs`). The Windows registry is
  still read first when present; no serial is hardcoded or shipped.
- Improved launcher logs: each start writes the launcher version, OS/arch,
  SHA-256 of the game and paths; spawn failures are logged; normal close and
  stopped status are distinguished and localized, with the exit code in the
  log. The guest end line says "the guest ended".
- Added LAN multiplayer through a TCP/IP DirectPlay provider
  (`crates/s3-runtime/src/dplay_net.rs`,
  `crates/s3-runtime/src/dplay_session.rs`): `EnumConnections` lists TCP/IP,
  `EnumSessions` discovers hosts on UDP port 46460, `Open` creates or joins
  a session over TCP, and players, player data (including ready), and game
  messages are relayed between Trivarda instances. Verified with two local
  guest instances: discovery, join, lobby with two players, ready, host
  start and both instances entering the map. Internet lobby, the separate
  `S3_multi.EXE` shortcut and encrypted/password sessions are not supported.

## 0.1.27, 1 January 2027

- Added opt-in native `S3.EXE` registry toggles `fog_speed` (`1..=5`,
  default `1`), `build_help` (default `true`), and `tips_and_tricks`
  (default `true`), wired through `Settings::apply_guest_env` and
  `s3_runtime::env_flag`.
- Added smooth GPU camera zoom in the launcher (`Ctrl+Wheel` from
  `1.0x` to `3.0x`, `Ctrl+0` to reset) in
  `crates/s3-launcher/src/gui/game/draw.rs` with viewport clipping so
  pointer coordinates remain aligned.
- Added automatic save backup rotation (`backup_saves` in
  `crates/s3-launcher/src/config.rs`), copying `{data}/saves/*.sav`
  into `{data}/saves/backups/` on launch and retaining the latest 5
  backups per slot.
- Made `stretch` scale mode genuinely fill the viewport while keeping
  `fit` and `original` aspect-ratio preserving; fixed
  `apply_native_wide` to return `(1280, 720)` only when guest layout
  globals are updated; fixed `alu_shl` carry bit and `alu_imul`
  sign-extension for `size < 4` in `crates/s3-runtime/src/cpu_alu.rs`.
- Applied `/ponytail-audit` cleanup (removed dead `widescreen` field,
  `edge_colour`, and `game.edge`; extracted `apply_guest_env` and
  `env_flag`; simplified `mci_play_command`; silenced test warning in
  `game_menu.rs`).
- Closed `pietr-3vub.53` per owner request with verified findings kept
  in bead notes (`0x78E0` seams and `0x0290`/`0x065E` shoreline pixels).

## 0.1.26, 31 December 2026

- Replaced single-pixel edge sampling in
  `crates/s3-launcher/src/gui/frame.rs` (`edge_colour`) with solid
  black and filled the entire `available` viewport behind the game
  picture in `crates/s3-launcher/src/gui/game/draw.rs` so bright edge
  pixels never produce yellow sidebars or leak UI below the frame.
- Filed P1 bug `pietr-3vub.53` tracking diagonal cyan water stripes and
  subtle tile-edge seams observed in live gameplay and headless
  `Beginner I`/`II` captures.

## 0.1.25, 31 December 2026

- Fixed `tools/bench/scenario-play.txt` to select `Beginner I`
  (`(145, 263)`) instead of `Beginner II` (`(145, 275)`), and verified
  the live Roman `Beginner I` settlement (`pietr-3vub.4`,
  `target/bench/out/scenario-beginner1/`, 1,002 frames, 113.56 s):
  briefing matches decrypted `cid=11`/`cid=12` word-for-word, Swordsman
  selects (`Strength: 42%`) and moves to `(486, 330)` (`docs/roadmap.md`
  entry 157). Defeating the two northern highland opponents remains
  open.
- Fixed exclusive Win32 `dwTo` handling in `mciSendCommandA`
  (`crates/s3-runtime/src/win32_misc.rs`) so `from 7 to 8 notify` plays
  Track 7 only and delivers `MM_MCINOTIFY` (`hwnd=0x10001`) instead of
  starting Track 8; verified live in `diag-music-notify2` (6,449 frames,
  190.00 s). Closes `pietr-3vub.28` (`docs/roadmap.md` entry 156).
- Added opt-in `scroll_speed` (`TRIVARDA_SCROLL_SPEED`, `1..=10`,
  default `5` -> native `ScrollSpeed`) and documented community bugfix
  candidates in `pietr-3vub.52`.
- Preserved high-contrast 1-pixel UI corners, bitmap text, and menu
  borders in `crates/s3-launcher/src/upscale.rs`
  (`UI_CONTRAST_THRESHOLD = 110`) while keeping EPX smoothing on organic
  terrain/sprite edges.

## 0.1.24, 31 December 2026

- Added opt-in launcher toggles `skip_intro` (`TRIVARDA_SKIP_INTRO=1`
  -> native `Intro = 0`) and `alt_scroll_mode`
  (`TRIVARDA_SCROLL_MODE=1` -> native `ScrollMode = 1`), keeping the
  original game defaults when off (`crates/s3-launcher/src/config.rs`,
  `gui/settings.rs`, `gui/state.rs`, `main.rs`, `i18n.rs`,
  `crates/s3-runtime/src/registry.rs`; `pietr-3vub.52`,
  `docs/roadmap.md` entry 154).
- Recorded verified `S3.EXE` virtual addresses and `.text` xrefs for
  upcoming switchable community fixes (`Delete Catapult` VA
  `0x00732D94` / xref `0x00590F57`, `Catapult fight` VA `0x00732DFC` /
  xref `0x005933C8`, `ScrollMode` VA `0x006971AC` / xref `0x0040C693`).
- Decrypted `Map\SINGLE\Beginner I.MAP` with the rolling XOR/shift
  cipher seeded by `key = chunk_type & 0xFF`, locating the player
  starts (`cid=2` at `0x0005FB`), state table (`cid=10` at `0x147F25`),
  objective text (`cid=11` at `0x147FA4`), and hint (`cid=12` at
  `0x14809E`). Closes `pietr-3vub.4.1` (`docs/roadmap.md` entry 155).

## 0.1.23, 31 December 2026

- Wired `_inmm.dll!mciSendCommandA` (`MCI_OPEN`, `MCI_SET`, `MCI_STATUS`,
  `MCI_PLAY`, `MCI_STOP`, `MCI_PAUSE`, `MCI_RESUME`, `MCI_CLOSE`) into
  `crates/s3-runtime/src/music.rs`, including `dwCallback` ->
  `notify_window` forwarding and `status_item` responses. Verified on
  `tools/bench/diag-music-mci.txt` (4,721 frames, 78.05 s):
  `STATUS item=3 -> 14`, `play cdaudio from 7 to 8 notify
  (hwnd=0x10001)`, and `music start track=7 voice=3 bytes=27617184`
  (`pietr-3vub.28`, `docs/roadmap.md` entry 153).
- Decoded the remaining 16 `GFX` section-16 byte-run frames
  (`105,784/105,784` total) and the 3-line rolling XOR/shift `MAP` chunk
  payload cipher (`250/250` OK on chunk 1); enforced in
  `tools/check-formats.py` and documented in `docs/formats.md` (closes
  `pietr-3vub.29`).
- Verified native `1280x720` side-panel bottom rows (`y = 708..719`) in
  `docs/graphics.md` (`pietr-3vub.25`) and checked off the three
  display/widescreen roadmap items in `docs/roadmap.md`.
- Verified Roman Campaign Mission 1 (`FIRST STEPS`) briefing (`800x600`)
  and live world (`640x480`, 686 frames, 38.88 s) via
  `tools/bench/campaign-world2.txt`, and surveyed `S3Editor.exe` PE32
  imports (`pietr-3vub.14`, `pietr-3vub.15`, `docs/roadmap.md` entry
  152).
- Documented tutorial battle diagnostics (`battle-win6`..`battle-win10`
  and `diag-economy`, `docs/roadmap.md` entries 147–151).

## 0.1.22, 31 December 2026

- Added switchable native 16:9 (`1280x720`) layout layered on Mode 3
  (`1024x768`) via `TRIVARDA_NATIVE_WIDE=1` (`crates/s3-runtime/src/ddraw_surface.rs`),
  keeping `DAT_00730F08 = 3` so all 453 reads of the mode index remain
  within valid tables while updating the five layout globals to `1280x720`
  (`world_w = 1064`, `panel_w = 216`). Verified headless on
  `tools/bench/tutorial-start.txt` (47 frames, 10.24 s, `1280x720` with
  live terrain across `x = 1024..1280`, no black bar; `docs/roadmap.md`
  entry 146, `pietr-3vub.25`).
- Wired `TRIVARDA_NATIVE_WIDE=1` in both `s3-launcher run` and GUI
  `s3-launcher play` when `game_resolution = "16:9"`; other modes remain
  unchanged.

## 0.1.21, 31 December 2026

- Verified clean setup and first-frame launch on Linux (WSL Ubuntu x86-64,
  ext4, `CARGO_BUILD_JOBS=2`), matching the Windows check from 0.1.19:
  `prepare` translates 29,838 functions / 160,763 blocks / 0 untranslated,
  builds the 56 MB `s3-guest` binary in 2m 45s (2m 58s including 13 music
  tracks), reports `Already built` on rerun, and renders an 800x600 first
  frame in 0.54 s (closes `pietr-3vub.18`, `docs/roadmap.md` entry 145).
- Decoded and verified the `GFX` container index and pixel encodings
  across all 91 non-PE files (637 section tables, 18,414 offsets, 470
  RGB565 landscape tiles, 3,234 section 15 RLE images, 298,472 frame
  headers and 192,688 section 17/18 RLE frames) and the plaintext TLV
  chunk framing of all 250 `MAP` files (3,615 chunks, 250 EOF markers,
  0 errors). Enforced in `tools/check-formats.py` and documented in
  `docs/formats.md` (`pietr-3vub.29`).
- Documented the full 15-global layout table written by `FUN_004c7490`
  (`0x00730F08..0x00730F40`) and reference counts (459 to `0x00730F08`,
  177 to `0x00730F0C..0x00730F28`) in `docs/graphics.md` (`pietr-3vub.25`).
- Fixed bugs from repository audit: explicit `game_language` is now kept
  even when `ui_language` is Italian, CLI `run` and GUI `play` share the
  same language rule, `read_rect` clamps negative signed coordinates to 0,
  guest allocators use checked arithmetic, Unix `FrameShm::open` verifies
  file size before `mmap`, `GetFileTime` fails properly on invalid
  handles, `write_file` avoids copying guest bytes, `MixerState::add_pcm`
  avoids double allocation, `setup::run` skips music decoding on failed
  builds, `toolchain::install` downloads into a private temp directory and
  cleans up, `main()` skips saving `settings.toml` on read-only commands,
  `Launcher.log` is capped at 256 KiB in memory, `Pe::section_of` uses
  64-bit end arithmetic, legacy TOML fallback preserves `[controls]`, and
  15 unused `crates/s3-recomp/examples/tmp*.rs` scratch files were removed.

## 0.1.20, 30 December 2026

- The picture of the game keeps its shape on a wide screen. The launcher
  stretched it to fill the window, and the frame of the game of 1998 and
  its interface were bent by it. The picture keeps the shape of the game
  now, and the sides of the window take the colour of the frame of the
  game: no black band and nothing bent
  (crates/s3-launcher/src/gui/frame.rs).
- The speed of the game answers at once: the player changes it in the
  panel of the options and the time of the game follows, with no restart
  (the line "s" of the input of the guest,
  crates/s3-runtime/src/window.rs).
- The choice of the player on the size of the picture counts again: the
  wide screen switch of the older versions was in the file of the
  settings and it took the choice away (crates/s3-launcher/src/gui/game/mod.rs).

## 0.1.19, 30 December 2026

- The button of the launcher goes away with the menu of the game. The
  guest draws the button on the picture of the game, and the pixels of
  the game stayed under it: on a screen that the game draws only once
  (the choice of the race, for example) the button stayed on the screen
  with the word of the launcher on it. The guest now keeps a copy of the
  pixels under the button and puts them back when the picture is
  written, and the word of the button goes away with the button
  (crates/s3-runtime/src/ddraw_button.rs).
- The bench of the battle of the tutorial: the picture of the chapter of
  the battle (the three helmets) covers the screen when the save loads
  and swallows every click, so the script of the attack clicks the arrow
  of the tutorial at (149,462) before the click on the minimap
  (tools/bench/battle-attack.txt). The panel of the recruitment of the
  save is in Manual mode, with 15 Bowmen and 15 Spearmen ordered and none
  of them in training: the "Recruit" arrow raises the order and the
  "Fewer" buttons lower it (docs/roadmap.md).

Open after this release: winning the tutorial battle at the enemy Guard
Tower, the first objective of Beginner I, decoding the body of the GFX
containers, and a native 16:9 layout.

## 0.1.18, 29 December 2026

- The manifest `.recomp.json` is 2846 bytes again, under the 8 KB limit of
  recomp.board, and validates against the v1 schema (issue #2, fixed in
  1965c18).
- `docs/antivirus.md` records the VirusTotal verdicts of the 0.1.17
  AppImage (sha256 73c87911f7c708e7da3b48e32bbd0af29e3e9738e7c7cd68156363214375a6c1):
  Microsoft Defender Trojan:Script/Wacatac.C!ml and Acronis (Static ML),
  with the digests of the 0.1.17 release.
- `tools/bench/battle-attack.txt` now documents the battle save: the
  rubber band selects released soldiers only from grass, the selection
  persists across the minimap, and the right click on the enemy Guard
  Tower sends them north to fight (roadmap 134).
- `docs/roadmap.md` records the battle bench findings (134) and the
  briefing and start of Beginner I (135).

Open after this release: winning the tutorial battle at the enemy Guard
Tower, the first objective of Beginner I, decoding the body of the GFX
containers, and a native 16:9 layout. The visual check of 0.1.17 in the
real window is still to do.

## 0.1.17, 29 December 2026

- The wide screen of 16:9 no longer leaves a black band on the right.
  The runtime stopped replacing the surface of the screen with a
  1280x720 surface that the game filled only on the left: the 16:9
  choice now asks for the widest mode of the game (1024x768) and the
  launcher stretches the picture to fill the screen
  (crates/s3-runtime/src/ddraw_surface.rs). The native 16:9 layout with
  its own pictures is still open (pietr-3vub.25).
- The panel of the options closes when the player clicks outside it (or
  presses Escape), and that click reaches the game: clicking Campaign
  opens the campaign without closing the panel first
  (crates/s3-launcher/src/gui/game/draw.rs).
- "Bigger pictures" now works: the old experiment rewrote only one of
  the 46 GFX containers and did not change the picture on the screen. It
  is replaced by a live edge-aware upscale (Scale2x / EPX) of the game
  frame in the launcher: straight edges stay sharp and diagonals become
  smooth, and the change applies at once
  (crates/s3-launcher/src/upscale.rs).
- The game language chosen for the game is respected even when
  `game_language_follows` is still true in settings written by another
  launcher or an older version; the launcher language row keeps the
  game language in step (crates/s3-launcher/src/config.rs).
- The RecompLauncher manifest offers 16:9 in its display choices, sets
  `game_language_follows = false` for the game language choices, and
  writes the defaults of the display and language settings
  (recomplauncher.json).
- Documentation updated: README, docs/graphics.md, docs/languages.md,
  docs/recomplauncher.md and docs/roadmap.md.

## 0.1.16, 29 December 2026

- The words of the game take the place the game gave them. The guest
  draws its words with the font of 1998, a raster of the system; the
  launcher draws them with a TrueType face of the system, whose letters
  are wider: the words of the menu came out a third too wide and in a
  face of today. The guest writes the width of every word with it
  (crates/s3-runtime/src/ddraw_text.rs) and the launcher gives the word
  the size that keeps its place (crates/s3-launcher/src/game_menu.rs).
- The button of the launcher goes away when the game leaves its menu.
  The guest draws that button in the picture of the screen, in the place
  the launcher found in the menu: the button stayed on the world of the
  tutorial, in the middle of the panel. The launcher says to the guest
  that the button is gone as soon as the game is not in its menu.
- The game speaks the language of the launcher. The player chose the
  language of the launcher and the game was still in English, because
  the language of the game was a setting of its own. The game follows
  the language of the launcher now, and the player can still give the
  game another language in the options.

## 0.1.15, 28 December 2026

- The game speaks the language the player chose. The game of the copy of
  GOG keeps the texts of every language in the same file of the pictures,
  and always takes the block of the language of its own build: the
  runtime now points the rows of every block to the texts of the language
  the player chose (crates/s3-runtime/src/gfx_text.rs). The menu, the
  briefing of the mission and the texts of the tutorial are in Italian
  when the player asks for Italian, and stay in English when the player
  asks for English.
- The words of the menu do not stay on the screens that come after. The
  game writes its words in the place it draws in and copies that place
  on the screen: the words travel with the copy, and the words that were
  on the pixels the game paints again are gone with them. Before, the
  words were cleared only when the game painted the screen itself from
  scratch, and the game paints its own place instead: the menu stayed on
  the screen of the game. The bench of the menu writes the words of the
  screen in `overlay.txt`: after the click on "Campagna" only the three
  words of the screen of the races are left ("Romans", "Egyptians",
  "Asians"), the briefing of the mission has only "Annulla" and "OK",
  and the world of the tutorial has none.
- The launcher has a new option, the speed of the game: one time, two
  times, up to five. The game counts the minutes of its clock from the
  time the multimedia timer gives it, and the runtime gives it that time
  as many times faster as the player asks: the minutes of the game come
  sooner, and nothing of the game of 1999 is changed. The choice is read
  when the game starts.
- The panel of the options shows the speed of the game on the same line
  of its name, so that every section of the options is there without
  scrolling: the words of the game are long, and the section of the
  sound had gone under the edge of the panel.
- The launcher does not take a path of the game for the language of its
  words any more: a path that was not put in quotes has spaces in it, and
  the spaces were written in the settings of the player.
- The bench paints the words of the game as the game of 1998 did, and
  writes them in the folder of the run: the bench sees the words of the
  screen, like the launcher does.
- The window of the launcher was looked at with the eye: the menu of the
  game speaks with the words of the launcher, and the screen that comes
  after has only its own words.

## 0.1.14, 28 December 2026

- The launcher takes the installer of GOG in place of the copy of the
  game: it lays the game out in the data folder of the launcher, with the
  names the installer gives its files, and the copy that comes out of it
  is used like any other copy. The command is `install`, and the window
  of the launcher has the button "Install from installer".
- The wide screen of 16:9 does not crash the game any more. The runtime
  gave the game a screen of 1280x720 in place of the mode of 1024x768,
  but it also changed the surfaces the game asks with a size of its own:
  the game wrote the world in them with the geometry of 4:3 and went
  outside the memory. Now only the screen changes, and the game runs:
  a bench of the tutorial at 16:9 completes 1882 frames and the picture
  is 1280x720.
- The setting of 16:9 asks the game for its widest mode (1024x768) and
  the runtime puts a screen of 1280x720 in its place: the game of 1998
  knows three modes and the wide one is the fourth branch of the table
  of the layout, to be written in the translated code.
- The click of a bench script does not wait for a frame between the press
  and the release of the button: the game can stop drawing while the
  button is down, and the release never came, so the bench waited for it
  forever.
- The setup of the game from an empty folder is measured: the launcher
  reads the copy of the player, translates the code and builds it, and
  the whole build of the translated game takes 1m04s. The launcher says
  "Already built" when it is called again on the same folder.
- The portable package of Windows is checked against the contract of
  RecompLauncher, with the schema of the launcher: the archive holds the
  launcher, the manifest, the readme and the licences, and the manifest
  is the one of the repository.
- The page of the credits names every crate the project uses, with the
  licence of the crate itself: the window of the launcher (eframe, egui,
  glow, winit), the decoder of the music (lewton) and the reader of the
  settings (toml_edit) were missing.
- The pages of the development and of the architecture say the profile of
  the build that the code really uses: the whole translated game is
  compiled with `opt-level = 3`, which is also the fastest build (1m04s
  against 1m49s of the size-optimized one).
- The paths of the saves of the game are checked as Windows checks them:
  the trailing dots and spaces go away, the reserved names (CON, PRN, COM1, LPT1, ...)
  are refused, and a path cannot leave the data folder of the launcher.
- A write that stops halfway tells the game how many bytes were written, and
  a handle that does not exist answers with the error of Windows instead of
  the quiet of a success.
- The import table of a PE is read only inside the data of its sections: a
  file that lies about the size of the directory or about the name of a
  function is refused instead of being half read.
- The bench script can press F1, F2 and F3.
- The launcher takes the installer of GOG and lays the game out without
  installing anything: the command `install` and the button "Install from
  installer" in the launcher. The copy that comes out is the one the
  recompiler knows (sha256 00a925cf...d950b) with its 92 pictures, its
  176 maps, its music and its manual. The crate inno reads the installer
  and the launcher recovers the names of the files, that the crate
  throws away.
- The launcher has the option "Bigger pictures (experiment)": it makes
  the pictures of the copy of the player twice as big and writes them in
  the data folder, and the game reads them from there. The game draws
  them at the size of its own tables, so the land can look wrong: the
  option is off by default and says so.
- The markers of the building places are white, as in the game of 1998:
  the guest draws his own green sprite and the runtime presents the
  markers in white. The green goes from 172 pixels to 0 and the white
  from 17 to 766 in the bench of the tutorial.

## Unreleased

## 0.1.13, 28 December 2026

- The words of the game are back. The guest writes them down instead of
  drawing them in the picture, and the launcher paints them with its own
  font, at the size of the window: the text of the menu is sharp, in the
  language of the game, and it stays on the screen until the game draws
  the screen again.
- The button of the launcher in the menu of the game says "Opzioni" with
  the same sharp font as the other words of the menu.
- The words of the launcher are light on the dark panel: before, the
  words of the toolkit were dark grey on the dark brown of the panel and
  could not be read. The words of the gold button stay dark.
- The field of the folder of the game leaves the room for the "Sfoglia…"
  button, the folder the player types is kept for the next time the
  launcher opens, and the escape key closes the browser of the folders.
- A music track that the decode cuts short is written aside and moved in
  place: a half track did not stay on the disk and the music stayed quiet.
- The launcher says when the browser did not open the page.
- The fullscreen chosen in the options is still there the next time the
  launcher opens.
- The button of the launcher in the menu of the game is drawn by the game
  itself, with the font of the game: the launcher only says where it is
  and what it says. The place of the button is measured on the picture of
  the menu, so the button has the measures of the buttons of the game and
  it does not cover a voice of the menu any more. The click on it opens
  the panel of the options.
- The file of the input of the game starts empty: the lines of the last
  sessions, the old clicks among them, do not come back at the start of
  the next one.

## 0.1.12, 27 December 2026

- The buttons of the launcher are a small tab in the corner of the
  screen, in the colours of the menu of the game. The picture of the game
  is not covered until the player puts the pointer on the tab: before,
  a corner of three hundred pixels woke up the buttons under the pointer
  of the player.
- The button of the launcher in the column of the menu of the game lights
  up when the pointer is on it, the way the buttons of the game do, and
  the pointer becomes a hand.
- The panel of the options says what the game reads and when: the
  language and the resolution of the game are read once, when the game
  starts, and the F1 of the game does not change them while it runs. The
  other choices (the size of the picture, the filter, the sound, the
  window) apply at once.
- What is not in this release: the bigger pictures of the copy. The game
  draws the world at 1024x768 with the double-size pictures of the copy,
  but the F1 of the game asks the runtime there for a block of 2,4 GB that
  the heap of the guest cannot give, and the game stops: three runs of the
  bench, three stops. The pictures the launcher enlarges are still the ones
  of 800x600 (the menu) and of 640x480 (the tutorial).

## 0.1.11, 27 December 2026

- The panel of the options wears the colours of the game: the beige of the
  menu, the gold of the selected choices and the face of the game (MS Sans
  Serif) for its words. Every choice has its name above it, so nothing lies
  on anything else, and the panel scrolls when it is longer than the screen.
- The button of the options in the column of the menu of the game is drawn
  with the face of the other buttons of the game.
- The game starts on Linux. The game asks for the paths of Windows, with the
  signs of the Windows, and the files of the copy are found whatever the
  case of their name (GFX/Siedler3_00.f8007e01f.dat is the same file as
  GFX\Siedler3_00.f8007e01f.dat). The music plays even when the machine
  has no sound card, so the game does not wait for a sound that never comes.
- The panel of the options is in the middle of the screen and never bigger

  than it: the player does not lose the lines at the top and at the bottom.

  The buttons of the launcher are in the corner on the right, so they do

  not cover the column of the buttons of the menu of the game.

- The game does not stall when it starts: the picture of the screen is written
  once per frame and not at every turn of the guest, and the sound of the CD
  does not hold the mixer of the game.
- The log of the launcher goes on the disk, in the folder of the logs of the
  data folder: the player can send that file when the game does not start.
  The code of the game that stops and the warning of a game that draws
  nothing in twenty seconds are in it too.
- The Italian of the manifest of RecompLauncher: the words of the lines of
  the launcher are the ones of the Italian catalogue of the launcher.
- The game is faster: the code that the launcher translates is compiled with
  the optimisation of the release and not with the size of the binary. The
  bench says 41 frames a second at 1024x768 and 84 at 640x480.
- What is not in this release: a wide world. The launcher stretches the
  picture to fill the screen, but the world of the game is still 4:3: the
  mode of the screen of the game is in the code the launcher translates, and
  a fourth mode would need new pictures of the game, which this project
  does not ship. docs/graphics.md says what a wide mode would need.

## 0.1.10, 26 December 2026

- The resolution of the game is a choice of the player: the launcher writes the
  value `Resolution` of the registry of the game, and the game starts in the
  mode asked (640x480, 800x600 or 1024x768). The pictures of the copy are
  already there: the files `GFX\Siedler3_XX.f8007e01f.dat` hold the ones of
  the widest mode, and the game loads them. The bench says so: the menu stays
  at 800x600 and the world is drawn at 1024x768.
- The language of the game is a choice of the player: the menu speaks English,
  German, French, Italian, Spanish or Polish, with the texts the copy has. The
  texts of the tutorial and of the missions stay in the language of the copy.
- The options of the launcher have their own button in the menu of the game:
  the launcher looks at the picture, finds the column of the buttons of the
  menu and the free place between them, and draws there a button with the
  colours of the game and the word of the language the game speaks. The click
  on it opens the panel of the options and never reaches the game.
- What is not in this release: the Italian of the launcher of RecompLauncher
  (the words of its manifest are still shown as they are written) and a wide
  world: the launcher stretches the picture to fill the screen, but the world
  of the game is still 4:3.

## 0.1.8, 26 December 2026

- The window of the launcher does not overlap its texts any more: the line of
  the image filter had "Sharp" and "Smooth" drawn on top of each other.
- The floating buttons of the fullscreen ("Stop the game", "Back to the
  launcher", "Options") do not cover the game any more: they show only when
  the pointer is near the top left corner of the screen, or while the panel of
  the options is open.
- The wide screen is a choice of the player: the new "Fill the whole screen"
  option of the preferences of the launcher scales the picture of the game to
  the whole screen, stretched, so a 4:3 game fills a 16:9 monitor without the
  black bars of the sides. The option is off by default, and the scaling of the
  window keeps its two choices (original and fit to the window): the wide screen is
  an option of its own.
- What is not in this release: a wide world with the pictures of the game. The
  game has three modes of its own and keeps drawing the one it chose: the
  runtime can change the numbers of the layout, but not the pictures of the
  mode. docs/graphics.md says what a wide mode would need.
- The language of the game is a choice of the player: the menu speaks Italian or
  English, with the texts the game has in GFX/Siedler3_09.dat. The texts of the
  tutorial and of the missions stay in the language of the copy: they live in
  GFX/Siedler3_07.dat, which keeps every language, but the game still takes the
  English block. docs/languages.md says the scope of the language of the game.

## 0.1.7, 26 December 2026

- The launcher is now built without the symbols: the file of the release is
  smaller and plainer, and the next release is a new file for the antivirus.
- Microsoft Defender marks the AppImage of the releases 0.1.6 and 0.1.7 with
  its machine learning (Trojan:Script/Wacatac.C!ml): it is a false positive. The
  launcher alone is not marked, the tarball and the zip of 0.1.6 are not marked, and
  the AppImage of 0.1.3 and 0.1.4 are not marked either. docs/antivirus.md says
  what we checked and how to report it.
- The README says plainly that the game is playable: the menu, the maps of
  the copy, the tutorial and the save games work. What is still open is the
  battle at the enemy Guard Tower, the campaigns from the beginning to the
  end, and the graphics work (the 16:9 mode and the bigger pictures).
- RecompLauncher reads the README before it lists a game: the README of
  this release says that the game is playable, and the launcher of the
  release is built without the symbols, so the antivirus has less to
  complain about.

## 0.1.6, 26 December 2026

- What is not verified in this release: the battle at the enemy Guard Tower
  and the final sequence of the tutorial are still open (the run v39 of the
  bench is at the recruitment of the soldiers of the barracks). The music of
  the game has not been heard yet: the device of MCI is in the runtime, but
  no run of the bench has listened to a track. The audio output of Linux has
  not been run, because there is no Linux here: the code compiles for
  x86_64-unknown-linux-gnu and nothing more is known.

- The music of the game is in the runtime: the device of MCI (open, close,
  play, stop, pause, resume, seek, status, set and window) answers the
  commands of the game and sends the message MM_MCINOTIFY to its window,
  so the game waits for the end of a track the way it does with the CD. The
  samples of a track are PCM and the game has no decoder, so the launcher
  decodes the thirteen OGG tracks of the copy of the player with lewton
  (MIT) when it prepares the game, and writes them in the data folder: the
  copy of the player stays untouched. The setup takes 52 seconds more and
  the data folder grows of 301 MB, the samples of the thirteen tracks. On
  Linux the samples go to the sound server through paplay (PulseAudio) or
  aplay (ALSA), with the same mixer of Windows.

- The calls the game makes through a pointer have been audited: the
  translated guest has 2,593 calls with no name (2,088 tables of methods,
  430 of the register, 47 global variables, 50 and 25 other loads, 3 with
  an index) and 5,939 different destinations, all of them the start of a
  translated block, with three exceptions that no jump of the guest
  reaches. The tool that does the audit is tools/bench/audit-calls.py.

- The formats of the files of the game are written down in docs/formats.md
  and checked by tools/check-formats.py, which reads the copy of the
  player and fails when a rule does not hold: the header of the pictures
  of GFX and the name that carries their size, the header of the sounds,
  the header of the maps, the chunks of the voices and of the films and
  the magic of the music. The bodies of the pictures and of the maps are
  not decoded yet.

- The manifest of RecompLauncher declares where the game keeps its saves
  (`saves`), so the launcher backs them up and carries them to the account
  of the player: the cloud saves of the page of the recomp. It also says
  that Play opens the game and not the window of the launcher (`opens`),
  so the box of the page of the recomp has all four rows: Easy Setup,
  Straight to Game, Game Settings and Cloud Saves.

- The manifest says that Play opens the game and not the window of the
  launcher (`opens`), so the box of the page of the recomp has all four
  rows: Easy Setup, Straight to Game, Game Settings and Cloud Saves.
- The manifest of RecompLauncher now declares where the game keeps its
  saves (`saves`), so the launcher backs them up and carries them to the
  account of the player: the cloud saves of the page of the recomp.
- The documentation of RecompLauncher says how the saves are declared
  and why their number and their order must not change between
  releases.

## 0.1.4, 26 December 2026

- What is not verified in this release: the battle at the enemy Guard Tower
  and the final sequence of the tutorial. The run v36 of the bench of 26
  December reaches the message 57 and draws the enemy tower (its sprite goes
  from the point (345,112) to the point (420,225) of the screen), but the
  tutorial does not leave the state of the west expansion: the third Guard
  Tower of the expansion is still fragile, the camera of the run puts the
  valid spot of the tower outside the window of the script, the tower is not
  built, the score stays under 170 and the message of the battle never
  arrives. The order of the attack now lands on the sprite of the tower, and
  the tower is not destroyed yet.

- The README no longer says that the game is not playable. It states what is
  playable today (the menu of the game, the list of the single-player maps, the
  Beginner maps, the tutorial up to the battle instructions at the enemy Guard
  Tower, saving and reloading in `{data}/saves`) and what is still unfinished.
- What the tutorial checks, read with rea and Ghidra 12.1.2 on S3.EXE: every
  step of the tutorial asks the same question, FUN_00514bf0(row, column,
  size, type, owner), which walks the list of the world at world+0x110a58c
  and looks for a building of the given type, owned by the given player, on
  the tile (row+row_offset, column+column_offset) of the grid of the world
  (the record of 0x18 bytes at world+0x6744f, the index row*0x300+column).
  The table of the steps is in the roadmap (entry 110): the state 0x44 wants
  three Guard Towers of the type 0x0f of the player 0, the state 0x45 wants
  seventeen buildings (two of the type 0x0f, fourteen of the type 0x10 and
  one of the type 0x12), and the state of the tutorial is not a constant of
  the program: the scenario file carries it in its text, after the token
  "Single".


- The tutorial script of the bench places the three Guard Towers of the
  west expansion on the westernmost valid spot of their view and
  retries the placements that used a fixed spot: in The Settlers 3 a
  click on a tile where a settler stands is refused, so the outcome of
  a placement depends on where the settlers are.

- The waits of the tutorial script of the bench are in time again (543
  in milliseconds, 97 in seconds and one in frames), after the conversion to
  the frames of the run v27 that the placement of the Guard Towers on the
  westernmost valid spot replaced. The bench runs at a speed that changes
  with the load of the machine (the run v27 did 134468 frames in 5236.84 s,
  25.7 fps, and the run v28 did 291861 frames in the same 5233 s of script,
  55.8 fps), so a wait in frames lets the game advance by a different number
  of frames in every run. The run v28 placed no Guard Tower at all for that
  reason: the camera of the right button drags ended in another place, the
  explored territory and the valid spots of the tower were another ones and
  the fixed windows of dotnear found no dot (20 green dots where the run v27
  had 52, and the camera over the fog). At the main menu the game presents
  only three frames in 24 s and then stops (bench diag-menuframes of 24
  December), so a wait in frames there blocks forever, as it happened to the
  run v29, which produced no screenshot in nine minutes.

- What the tutorial expects at the battle, read with rea and Ghidra
  12.1.2 on S3.EXE: the message 57 is the state 0x24e of FUN_00511c50 and
  its case is the 99, which calls FUN_00514a00 to count for every player
  the buildings still standing of the type 0x0f (Guard Tower), 0x10 and
  0x12 (the list of the world+0x3a0, the records of 0x3a bytes, the owner
  byte at world+0x1499e64, the type byte at world+0x1499e6a, the byte at
  world+0x1499e85 that skips the destroyed buildings). The battle ends
  when the Egyptian Guard Tower is destroyed and the colony still has a
  Guard Tower standing: the flag DAT_00730f64 is the condition of the
  message 57, and the messages 58 and 59 are timers after it.


## 0.1.3, 24 December 2026

- What is not verified in this release: the launcher screen modes
  (`fullscreen`/`windowed`), the widescreen stretch, the live volume and
  the mute, the remappable keys and the XInput gamepad support all
  arrived after 0.1.2 and no bench run exercises them; the battle at the
  enemy Guard Tower and the final sequence of the tutorial are not
  verified either: the bench reaches messages 56 and 57 and stops there,
  and the last run (v28) placed no Guard Tower at all and stops one
  message earlier.

- Tutorial bench run v28 waits 900 s for the barracks of message 47 to
  train, with the click on the measured ground contact (395,243) and the
  wider selection drag of run v27, but it places no Guard Tower at all:
  the panel keeps the count 3 from the first placement phase to the end,
  the score never reaches 170 and the tutorial never leaves the message
  "Expand to the west and find the gold." (every frame from
  `msg55b.png` to `final.png` shows it; `status: completed`, 291861
  frames, 6133.60s). The dot windows of the script (T1 210,113, T2
  210,297, T3 426,69) are tuned to one scroll offset and the drags of
  the right button scroll by a distance that changes from run to run, so
  the placement of the three towers is still fragile: the runs v25, v26
  and v27 placed them and reached messages 56 and 57. The hypothesis of
  the 900 s wait (a bigger army from the barracks) is not tested yet.

- Tutorial bench run v27 repeats the march with the click on the measured
  ground contact of the tower and a wider selection drag: four soldiers
  reach the Egyptian camp, the tower is still standing and the tutorial
  still stops at message 57, so the colony needs more soldiers.

- Tutorial bench run v26 reaches the enemy camp of the tutorial map: the
  army is selected with the bench `drag` command and marches north into
  the unexplored ground, which lights up and shows the Egyptian Guard
  Tower (ground contact (395,243) of the view of the minimap click
  (108,32)). The run v25 clicked a guessed pixel 148 px below the tower,
  so nothing moved. The tutorial still stops at message 57: the colony
  has two free soldiers at that point and they lose against the six
  Egyptian soldiers that defend the tower.

- Tutorial bench run v25 reaches messages 56 and 57 with the third Guard
  Tower on tile (95,161) covering 7 gold piles (`msg56.png`,
  `msg57.png`; `status: completed`, 137895 frames, 4901.68s).
  `tools/bench/tutorial-sem1.txt` now clicks exact tolerance-14
  `dotnear` dots for T1 (210,113), T2 (210,297 inside 160..280,220..340)
  and T3 (426,69 inside 400..445,45..100), retried while placement is
  open, because tolerance 40 matched bright green ground and v24 placed
  T2 at tile (132,176), whose footprint does not own (95,161)

- Added persistent launcher settings for window mode (`fullscreen`/
  `windowed`), widescreen stretch scaling, live sound volume and mute
  (`RECOMP_AUDIO_VOLUME` + live `input.txt` `v` command), mouse wheel
  forwarding (`w`), remappable key bindings with a WASD camera preset,
  and optional zero-dependency Windows XInput gamepad support
  (`crates/s3-launcher/src/config.rs`, `gamepad.rs`, `gui.rs`,
  `i18n.rs`, `main.rs`, `crates/s3-runtime/src/audio.rs`, `dsound.rs`,
  `window.rs`, `docs/roadmap.md` entry 100). Defaults preserve the
  original behaviour.

- Implemented stateful DirectInput mouse, keyboard, and joystick
  support (`crates/s3-runtime/src/dinput.rs`, `window.rs`, `bench.rs`,
  `ddraw.rs`, `win32.rs`, `lib.rs`, `docs/roadmap.md` entry 99):
  device classification (`GUID_SysMouse`/`GUID_SysKeyboard`/
  `GUID_Joystick`), `EnumDevices`, `GetDeviceStatus`,
  `GetCapabilities`, `GetProperty`/`SetProperty`, `Acquire`/
  `Unacquire`, `GetDeviceState` (relative mouse deltas + buttons,
  256-byte `DIK_*` keyboard table via `window::vk_to_dik`), buffered
  `GetDeviceData` with monotonic sequence and timestamp,
  `SetEventNotification` event signaling, `GetDeviceInfo`, and
  `RECOMP_TRACE_ONLY=dinput` tracing. Verified with live `fps-probe`
  and `scenario-play` traces plus `save-game`/`load-game` regressions.

- Profiled the 0.1.2 runtime and optimized the confirmed hot paths
  (`crates/s3-launcher/src/setup.rs`, `crates/s3-recomp/src/codegen.rs`,
  `crates/s3-runtime/src/lib.rs`, `win32.rs`, `timers.rs`, `seh.rs`,
  `threads.rs`, `bench.rs`, `docs/roadmap.md` entry 98): `s3-core`
  `opt-level = 3`, hoisted `BLOCKS.get()` with `Vec<u32>` lookup
  (rejected 2x-larger `Vec<Option<fn>>`), `Cpu::drop_stack` eliminating
  `pop_args` heap allocations on `ret imm16`, bounded in-block
  self-loops, inline const-initialized TLS `FastHistory`, single
  unsigned `Memory::check` with slice loads, cached `RECOMP_TRACE`
  lookups, stack argument buffer in `call_import`, and `timers::ring`
  fast path. Interleaved A/B `fps-probe`: `b->d` (240f) median
  `9.720s` -> `7.986s` (`+21.7%` fps) and `a->d` (360f) median
  `17.467s` -> `14.997s` (`+16.5%` fps), with `save-game` and
  `load-game` regressions green.

- Eliminated all 409 untranslated report entries (`not translated: 0`,
  `29,838` candidate starts, `160,763` basic blocks, `11,220,937`
  decoder visits; `docs/roadmap.md` entry 97): implemented `pop [mem]`,
  `shld`, `pushal`/`popal`, `lodsb`/`lodsw`/`lodsd`, `fldpi`, `fyl2x`,
  `f2xm1`, `fscale`, `fnop`, 108-byte `fnsave`/`frstor` with 80-bit
  extended float conversion, `emms`, and MMX `pcmpgtd`, and filtered
  speculative non-code data candidates containing impossible 32-bit
  Win32 user-mode opcodes. Regressions (`fps-probe`, `save-game`,
  `load-game`) all completed cleanly.

- Save and load now work end-to-end inside `{data}/saves` without
  writing to the GOG install folder (`crates/s3-runtime/src/win32.rs`,
  `lib.rs`, `crates/s3-recomp/src/codegen.rs`, `docs/roadmap.md` entry
  96): overlay-aware `CreateFileA` (`dwCreationDisposition`),
  `GetFileAttributesA`, and `FindFirstFileA` with real `FILETIME`
  metadata; `GetFileTime`, `FileTimeToLocalFileTime`, and
  `FileTimeToSystemTime`; and preserving `ECX` on non-`rep` string
  instructions (`string_move_one`/`string_store_one`, `mode == 0` in
  `string_scan`/`string_compare_repeat`), which fixed the save
  checksum writeback. Verified with `tools/bench/save-game.txt` and
  `tools/bench/load-game.txt`.
- DirectDraw API fidelity (`crates/s3-runtime/src/ddraw.rs`,
  `docs/roadmap.md` entry 95): audited menu and tutorial surface traces
  (including `Blt` `DDBLT_ROP` `SRCCOPY` `0x1020200` and `GetBltStatus`)
  and implemented `GetGDISurface`, `GetMonitorFrequency`, `GetScanLine`,
  `GetVerticalBlankStatus`, `WaitForVerticalBlank`,
  `GetAvailableVidMem`, `GetBltStatus`, `GetFlipStatus`, `GetCaps`,
  `GetPixelFormat`, `GetColorKey`/`SetColorKey`, `IsLost`, `Restore`,
  sub-rectangle `Lock`, `DDBLT_ROP` (`SRCCOPY`, `BLACKNESS`,
  `WHITENESS`), `DDBLT_KEYSRC`/`DDBLT_KEYSRCOVERRIDE`,
  `DDBLTFAST_SRCCOLORKEY`, and nearest-neighbor scaled `Blt`.
- DirectSound sound effects now mix in pure Rust and play on Windows via
  `winmm` `waveOut` (`crates/s3-runtime/src/audio.rs`, `dsound.rs`):
  8/16-bit mono/stereo PCM, linear resampling to 44.1 kHz stereo,
  millibel volume and pan, looping/one-shot cursor tracking, circular
  `Lock`/`Unlock` sync, independent `DuplicateSoundBuffer` voices, and
  `RECOMP_TRACE_ONLY=dsound` tracing. Headless bench runs, tests, and
  `RECOMP_NO_AUDIO` stay silent while still advancing playback cursors.
  Verified against live `S3.EXE` calls (`docs/roadmap.md` entry 94).
- Live frame presentation moved off `frame.raw` onto a zero-dependency
  seqlock shared-memory mapping (`RECOMP_FRAME_SHM`,
  `crates/s3-runtime/src/frame_shm.rs`, Win32 `CreateFileMappingW` /
  Unix `mmap`), keeping `frame.raw` only as a standalone fallback.
  `copy_surface` uses a contiguous copy for matching full-width pitches,
  `fill_surface` writes directly without allocating a row buffer, and
  bench capture reuses a raw pixel buffer. Measured with `fps-probe` on
  `target/bench/data-perf`: `5.925s` (`60.76 fps`) -> `5.386s`
  (`66.85 fps`, `+10.0%`), no visual regression (`docs/roadmap.md`
  entry 93).
- Bench `click` and `drag` now interleave frames between mouse moves and
  button events so the game never reads a button with the previous
  cursor position (`crates/s3-runtime/src/bench.rs`, `docs/roadmap.md`
  entry 92).
- Tests: 23 launcher, 22 recompiler, 174 runtime unit and one
  integration (220).

## 0.1.2, 23 December 2026

- Presentation is much faster. The launcher keeps one GPU texture for
  the game picture and updates it in place instead of creating a new
  texture every frame, reads `frame.raw` only when the guest wrote a new
  frame, and asks the window to repaint continuously while the game runs
  (before, the picture advanced only on input events). The guest writes
  the screen as raw RGB565 rows instead of expanding every pixel to
  RGB24; the launcher expands it for the GPU texture. On the guest side,
  DirectDraw blits copy whole rows with slice copies instead of a byte
  loop, and colour fills fill rows in one write. Tests: 18 launcher, 17
  recompiler, 134 runtime unit and one integration (170).
- The tutorial script targets the third Guard Tower green dot at
  `(426,69)` in the grass north of the rocks (new bench `dotnear`
  command, tolerance 14) and repeats the click every 80 s while the
  placement stays open; runs v20, v21 and v23 showed the other dot
  `(452,77)` covers 6 gold piles and leaves the score at 168, and run
  v22 showed tolerance 40 also matches green ground. The bench run
  `tutorial-sem1-v24` verifies the score and messages 56 and 57.

## 0.1.1, 23 December 2026

- The release publishes its checksums and files from `dist/`: the
  AppImage is written there too, so the release now carries the Windows
  zip, the Linux tarball, the Linux AppImage and the checksums.
- The Rust toolchain installed by the launcher is standalone inside the
  data folder: `toolchain/cargo` is `CARGO_HOME` and `toolchain/rustup`
  is `RUSTUP_HOME`, both passed to the official rustup installer and to
  `cargo`. Nothing is written to the user profile or the system, and the
  toolchain is removed with the data folder.
- The translated game is compiled with `opt-level = "z"` for the
  translated blocks and `opt-level = 3` for the runtime crate. The rare
  memory and stack-pointer stops of `s3-runtime` moved into
  `#[cold] #[inline(never)]` helpers (`out_of_range`, `stack_jumped`) so
  LLVM could inline the hot access paths without bloating them. On the
  test machine the active tutorial probe rose from about 12 to about
  40 fps (360 presented frames from 29.5 s to 9.0 s, about 3.3x), while
  the translated crates now compile in 1m49s instead of the 4.5+ minutes
  of LTO/inline builds. The launcher now tells the player during setup
  that the first build compiles the translated game and can take several
  minutes. Tests cover the cold memory and stack stops: 168 tests
  (17 launcher, 17 recompiler, 133 runtime unit and one integration).
  See `docs/roadmap.md` entry 86.
- Linux packages and launcher: the release carries the same Rust launcher
  as a tarball and an AppImage, plus the updated `README.md`, `TODO.md`
  and `CHANGELOG.md`.
- The launcher opens the game in borderless fullscreen when Play is
  pressed (and for `play`), scales the frame to fit the screen while
  preserving the aspect ratio, and returns to the windowed launcher on
  Stop, Back or when the game exits. `F11` toggles fullscreen and
  windowed mode; Stop, Back and Options remain reachable from the
  floating controls in fullscreen. `screen_scale` now defaults to `fit`
  and fullscreen always fits even if `original` was chosen. Tests cover
  fit/aspect in fullscreen and windowed mode, F11, and scaled click
  coordinates (`crates/s3-launcher/src/gui.rs`).
- Text is rendered with the system GDI fonts the game requests on Windows
  (`crates/s3-runtime/src/font_gdi.rs`): `CreateFontIndirectA` and
  `CreateFontA` keep height, weight, italic, charset and face;
  `SelectObject` tracks the font per device context;
  `GetTextMetricsA`, `GetTextExtentPoint32A` and `GetTextExtentExPointA`
  measure the selected font; `TextOutA` and `DrawTextA` draw antialiased
  glyphs into the colour surface or the one-bit tutorial DIB. `DrawTextA`
  now honours `DT_WORDBREAK`, newlines, `DT_SINGLELINE`, horizontal and
  vertical alignment, `DT_CALCRECT`, `DT_NOCLIP`, `DT_NOPREFIX` and
  rectangle clipping, and Windows-1252 accents decode to Unicode.
  `crates/s3-runtime/src/font_bitmap.rs` remains the fallback on builds
  without Windows GDI. Unit tests cover wrapping, alignment, metrics,
  accents and clipping on the surface and the monochrome DIB. No font file
  of the game is used.
- The bench gains the `dot` command: it finds the leftmost small group
  of pixels of a colour inside a rectangle and clicks it, for the green
  and yellow placement dots of the building modes (tested in
  `crates/s3-runtime/src/bench_dots.rs`). `tools/bench/tutorial-sem1.txt`
  uses it for the Barracks, Small Residence and three Guard Towers, and
  selects the army with Shift-clicks on a grid over the town square
  because the town layout varies between runs. Waits after the towers
  are 420/600/800 s so each finished, occupied tower claims its
  territory before the next view. `tools/bench/scenario-play.txt` was
  added to select the HQ, a soldier and order a move in Beginner I (not
  run yet). The last finished run (v10) reached message 57 and runs v16
  to v18 are debugging the battle; victory and the end sequence are
  still to be verified. Tests: 157 (15 launcher, 17 recompiler, 124
  runtime unit and 1 integration).
- The official tutorial script reaches message 57 (run in
  `target/bench/out/tutorial-sem1-v10`, 3893.29 s, 116714 frames, script
  complete): message 48 places a Small Residence on a green dot of the
  east view (`120,100`); message 55 places Guard Towers on the green dots
  of the real tutorial state (T1 `(220,145)` in the town view `102,115`,
  T2 `268,274` in view `88,99`, T3 `444,87` in view `75,99`), scoring 172;
  message 56 appears on screen and its arrow gives message 57: "Are you
  in enemy territory yet? Then get ready for battle! Make sure your
  entire army has arrived (archers move slower) and all soldiers are
  selected. Click the RMB on the enemy guard tower and enjoy the battle."
  The battle at the enemy Guard Tower and the end sequence are still to
  be verified. `README.md` and `.recomp.json` link https://recomp.fyi/;
  `.recomp.json` validates against schema v1.
- Tutorial at message 55 reaches the required score in a diagnostic
  forced-state run: the Guard Tower influence footprint is the rotated
  ellipse stored as the starting territory of T1.MAP (3500 tiles, bounds
  146..216 by 169..239, semi-axes 43.94/25.36 at 45 degrees), stamped at
  building record fields a2,a4. Three towers at tiles (150,192),
  (129,177) and (96,163) give centres (151,192), (130,176) and (97,163);
  the third covers 7 of the 11 gold piles and score rises from 128 to
  172 >= 170 (territory 8628 tiles, minx 62). The T3 dot is at (444,87)
  in camera (2164,1561). tools/bench/tutorial-sem1.txt now carries this
  chain; its full run to message 56 is still to be verified. Added the
  AGENTS.md rule to keep `.recomp.json` current, updated it and validated
  it against schema v1; untracked `.beads/issues.jsonl` (it carried a
  personal email) and extended `.gitignore` with `.worktrees/`, `/Multi/`,
  `GFX/`, `.idea/` and `.vscode/`.
- The single-player scenario starts. `tools/bench/scenario-map.txt`
  clicked (626,566) on the briefing of Beginner I, which lies on the
  Cancel button (the 800x600 dialog has Cancel at about (610,565) and
  OK at about (731,564)), so the game returned to the main menu. The
  corrected script clicks OK at (731,564): `scenario-map` completes in
  95.6 s and loads Beginner I at 640x480 (world-plus-5s is the loading
  screen, world-plus-20s/50s the starting town). The tutorial's
  projection in item 80 of docs/roadmap.md had stale constants; the
  measured one is x=(2X-Y)*8-wx+2376, y=9Y-h(X,Y)-wy+176 (+3 for the
  ghost-dot centre). Added `.recomp.json` fields confirmed from the
  repository and the maintainer; schema v1 validates.

- The tutorial counter of message 55 (world+0x119445c) is the player's
  score from map piles of ware art 10 and 28 kept in the buildings (nodes
  at world+0x123885c, W1[art] lists of the object records at
  world+0xe148c8); T1.MAP has 11 gold piles of amount 8 at (68..76,
  166..176) in neutral land, and claiming those tiles (FUN_0051b5d0 ->
  FUN_004e6150 + FUN_005051b0) gives the human player's score 188, above
  the 0xaa of state 0x23a (7 piles give 172, 6 give 168). A guard tower
  claims influence over 3500 offsets (radius about 33); the tower of the
  26th pass stood inside the existing territory, so the score stayed 128.
  Next pass: a chain of three towers west. The minimap click, camera and
  screen projection formulas were measured with the diagnostic runtime
  (target/bench/diag-data). No runtime or recompiler code changed;
  `cargo test --workspace --offline`: 15 launcher, 17 recompiler, 123
  runtime unit and one integration (156); the secret scan is clean.
- What writes the counter at world+0x119445c (the state 0x23a condition
  of the tutorial). rea/Ghidra 12.1.2 on S3.EXE: search_bytes for the
  displacement 5C 44 19 01 finds ten instructions; none is a store and the
  only writer is FUN_004e7810 (0x4e81a4 LEA EDI,[ESI+0x119445c], then
  `*puVar16 = uVar6 >> 1; puVar16 += 0x52` for twenty slots of stride
  0x148). uVar6 = 0x600/(DAT_007acfa4+4) + (local_a0 + local_50*4)*2 (or
  local_a0*4), clamps at 0x100/0x140/0x180/0x1c0, then halved (or scaled
  by 0x32/100 if the byte at world+0x1195dcc is not 0). local_a0 and
  local_50 are sums of the byte at world+0x123885d over the chains at
  +0x1e and +0x42 of the records at world+0xe148c8 (stride 0x2e0, count
  world+0xe115dc, owner byte +0). FUN_00511c50 compares the field with
  0xE6, 0xC5 and 0xFF and at 0xE5 < field sets DAT_00730f64 = 1 (the
  state 590 flag). The observed 128 = 0x80 = (0x600/(2+4)) >> 1: the base
  term with zero chain sums (DAT_007acfa4 = 2); the 26th pass actions do
  not change it. No new state (message 55 stays), no runtime or
  recompiler change; cargo check --workspace --offline ok; cargo test
  --workspace --offline: 15 launcher, 17 recompiler, 123 runtime unit and
  one integration (156).
- Tutorial at message 55: the Guard Tower finished, the Add Swordsman
  click and the counter 128 (run 32 and diagnostic run 33). Run 32 reaches
  message 55 again (Small Residence fallback (185,215) -> message 49,
  click (210,245) -> message 50, thief, messages 51..55), places the
  Guard Tower on the west ghost (481,236); with 300 s of waits the tower
  stands (msg56b.png AE1900DE85AE, msg56c.png A9856F4A3727). The click on
  the tower (481,236) opens the Guard Tower panel (towerpanel3.png
  B09BC2E229E4, counters sword 8, bow 3, spear 2); the click at (52,382)
  on the Add Swordsman button (swordadd.png B9D7FB01CC7E) moves the
  counters to sword 5, bow 3, spear 2 (msg56d.png 49B55CFB317C, msg56e.png
  8AE8C0686171) but the message stays 55 (state 0x23a) after 80 s more:
  status completed, reason script complete, last_address 0x0062293A,
  36646 frames, 2563.29 s, exit 0. Diagnostic run 33 (target/bench/
  diag-data, script copy target/bench/diag-script.txt, output
  target/bench/out/diag33): the diagnostic runtime logs the read of the
  counter at world+0x119445c (state_addr - 0x2d308 + 0x119445c =
  0x59A535BC): DIAGGOLD value=128 (0x80) eip=0x0051FF71, once, never
  changed; the state log reaches 0x208, 0x212, 0x21c, 0x226, 0x230, 0x23a.
  The counter stays 128, below 0xaa (170): the finished tower and the Add
  Swordsman click did not raise it. tools/bench/tutorial-sem1.txt: waits
  after the placement 120 s / 120 s / 60 s (was 30 s / 90 s / 60 s), the
  tower panel click (481,236), the Add Swordsman click (52,382), 20 s /
  60 s waits, timeout 2700 s -> 3000 s. The history test of
  crates/s3-runtime/src/lib.rs used HISTORY_LEN (now history_len()) and
  stopped the test build; fixed to history_len(). cargo check --workspace
  --offline ok; cargo test --workspace --offline: 15 launcher, 17
  recompiler, 123 runtime unit and one integration (156).
- The trace of the guest can be kept in the bench. The bench removed
  RECOMP_TRACE from the guest to keep its output small; with
  RECOMP_BENCH_TRACE=1 the trace is kept and goes to trace.log in the
  folder of the run. It says what the scenario does with the files: the
  enumeration of the maps, the check of .\S3GOLD1.DAT, the walk of the
  sections of the map (4 bytes at a time) and the read of its data
  (131084 bytes, the count the game asks for), and then the game goes
  back to the main menu without asking for another file. The abort is
  immediate: two seconds after the OK the frame is already the menu, and
  the game never asks to copy the map into the data folder (the runtime
  traces every copy and move: there is none in the whole trace), so it
  decides before the load of the map. The enumeration of the maps is
  right: ten FindFirstFileA and thirty FindNextFileA for the thirty maps
  of Map\SINGLE, and ninety-five files opened for their names and their
  preview. With RECOMP_HISTORY=65536 the history of the blocks shows the
  last ones before the menu: 0x00493FAE, 0x00493FB9, 0x00493FBE,
  0x00493FC3, 0x00493FCF and then the menu at 0x00463100. The value at
  [Ebp+260] is compared with 19, 4 and 5: one of the three goes to
  0x00493FDF and the game goes on, anything else calls 0x0040D0E0 and
  then the menu. The load of the map answered with another code.
- The list of the single-player maps opens and the scenario does not
  start. With the runtime of the launcher of today the bench reaches the
  Game Setup dialog, the list shows Beginner I, II and III, the setup is
  confirmed and the briefing of Beginner I is drawn with the preview of
  the island and the texts of the two opponents. The OK of the briefing
  at (626,566) returns the game to the main menu, and the three frames
  after it are the same image: the map is not loaded. The Cancel of the
  briefing at (514,566) leaves the briefing on screen (2F5EDF2093B0), so
  it is the OK that gives the menu back (95EDE7C7BF4C). The bench of the
  scenario is tools/bench/scenario-map.txt; the guest was rebuilt (3m46s)
  with the runtime of today, so the stop at 0x00419876 of the first
  attempt (the guest of the 20 December) is gone.
- A launcher that changes the runtime reaches the build of the player.
  The setup wrote the runtime of the launcher into the build only when
  the game was translated, so a build that was already there kept the
  runtime of before: the bench of 21 December ran the guest of the 20
  December and stopped at 0x00419876 on the read at 0x00010001, the bug
  that the GetTextExtentExPointA fix of 32a578d removes.
  setup::runtime_is_stale compares the runtime in the build with the one
  the launcher carries, and the bench, the command line and the Play
  button of the window ask for the build again when the two differ.
  tools/bench/scenario-map.txt: the list of the maps, Beginner I, the
  setup, the briefing of the scenario and the OK that starts it.
- The tutorial goes past message 55 (run 30). With the eleven waits of
  the script lengthened from 900 ms to 1600 ms the state machine of the
  tutorial keeps up with the script: status completed, reason script
  complete, last_address 0x0062293A, 42821 frames, 2343.27 s, exit 0.
  The town is drawn with its settlers, its roads and its buildings, and
  the game asks for the next step: "In order to recruit enough soldiers,
  you're going to need a bigger population. Let's build another medium
  residence East of the small residence" (msg55b.png C9DEF5B60C4E,
  msg56a.png FF33C449F696, msg56b.png BACDA630F10D, msg56c.png
  2584896F45CA). The step opens before the clicks on the ghosts of the
  Guard Tower (msg55b at 13:31:03, west55 1B2B4E8779A0 at 13:31:05,
  gtowerdots D843BB947C85, gtowerplaced 6856A8D8EB55, gtowerplaced2
  40070F2137A1), so the ghosts are not the lock. The lock of message 55
  is the per-player counter at world+0x119445c: bb_005137F4 compares it
  with 197 and sets [0x730f64] = 1, the later states compare it with 230
  and with 255, and the game keeps the counter around 0x004E81A4 with
  the precondition [counter-124] == 1. The launcher tested is the binary
  of 19 December, without the Win32 fixes of 32a578d; the tutorial does
  not call them. tools/bench/tutorial-sem1.txt: the eleven waits of
  1600 ms, timeout 2700 s.
- Tutorial at message 55: the Small Residence fallback and the Guard
  Tower on the west ghost (runs 30 and 31). Run 30 (42821 frames in
  2343.27 s, 18.3 fps): the state kept in step up to message 48 (state
  0x1f9) but the Medium Residence slot showed no ghost and no valid dot
  in the residence view (109,118); the candidate clicks placed nothing.
  tools/bench/tutorial-sem1.txt: the wait after the eleven minimap clicks
  raised from 900 ms to 1600 ms. Run 31 (34072 frames in 2361.30 s, 14.4
  fps): after the Medium Residence candidates the script selects the
  Small Residence slot (40,235) and clicks twelve grass points of the
  residence view; the click at (185,215) places a Small Residence ->
  message 49 (smalltry7.png 2CCE53AEDA51), the next click at (210,245) ->
  message 50 (smalltry8.png 307F3E12DEE9); the state 0x1f9 accepts any
  residence (sum 0x1b+0x1a+0x1c > 2). The thief steps work again
  (thief1.png EF9FB0C16295, message 51; messages 52..55). The Guard Tower
  on the west ghost: the click at (481,236) places the tower (ghost gone
  gtowerplaced.png 9078C750CF1D, workers with wood; after 90 s the
  scaffolding msg56b.png 9634501D88E6; at 180 s msg56c.png 7F173CC0C3DA a
  tower nearly finished and many carriers). The message stays 55 (state
  0x23a) after 180 s: [world+0x119445c] below 0xaa. The Guard Tower panel
  (towerpanel2.png) shows the garrison buttons sword 8, bow 3, spear 2
  with the + and - columns. Other screenshots: gtowerdots.png
  240BDA928E5C, msg49try2.png 95FE0188F298, msg50try2.png 284AB5B526A5.
  No runtime or recompiler code changed; cargo check --workspace
  --offline ok; cargo test --workspace --offline: 13 launcher, 17
  recompiler, 123 runtime unit and one integration (154) with the
  uncommitted changes of another session in the tree; on the commit 149.
- Tutorial at message 55 (runs 27, 28 and 29). After message 50 the
  script returns to the east view (minimap 120,100), whose screen is full
  of carriers, then Settlers tab (105,169), Occupations (51,198) and the
  single arrow of the bottom left card (55,406): the thief is created
  (state 0x208 -> 0x212) and the four arrow clicks at (149,462) walk the
  timer states 530, 540, 550, 560 to 0x23a (message 55 "Expand to the
  west and find the gold."). Run 27: status completed, reason script
  complete, last_address 0x700000FA, 20309 frames, 2147.26 s, exit 0;
  carrierview.png AA2DEFCF32FD, thief1.png 60E12C3AEDBD (message 51),
  msg51try.png B4D8404573B2, msg52try.png BACB63749BC8, msg53try.png
  CB24783F862E, msg54try.png B00974B7014C, msg55try.png B95FE6F988DF,
  msg55b.png 22BCF05FF714. Message 55 (state 0x23a) waits for
  [world+0x119445c] >= 0xaa; the translated code compares the same
  per-player field with 197 at 0x005137F4 and sets [0x730f64] = 1 (the
  flag of FUN_00515ad0 at state 590) and with 230 at 0x00512C52. Run 28:
  west view minimap (95,115), Military (82,199), Guard Tower slot
  (40,235); the ghost footprints (diff west55.png/gtowerdots.png) are
  x437..529 y175..300 centre (481,236) and x453..526 y289..374 centre
  (487,325), green dots at (444,225), (452,236), (468,236), (476,241),
  (468,257), (476,264), (484,272), (484,352), (492,361); the clicks at
  (595,244) and (515,302) placed nothing (message stayed 55, 21813
  frames, 2246.82 s). Run 29: 22207 frames in 2337.54 s (9.5 fps): the
  state lagged from message 19 (state 0x78, sum residences >= 1) through
  23 and 24 to message 40 (state 0x163) at the end. tools/bench/
  tutorial-sem1.txt: minimap (120,100) and carrierview after msg50, Guard
  Tower clicks (481,236) and (487,325) after msg55, timeout 2700 s. No
  runtime or recompiler code changed; cargo check --workspace --offline
  ok; cargo test --workspace --offline: 13 launcher, 17 recompiler, 123
  runtime unit and one integration (154) with the uncommitted changes of
  another session in the tree; on the commit 149.
- Tutorial at message 50, the state machine and the thief (runs 24, 25
  and 26). Run 24 (16483 frames in 1607.13 s, 10.25 fps against 12.2 of
  the run of 21:40) showed the tutorial state lagging behind the script
  (msg40check showed message 35, msg44try message 43) so the crush
  clicks fell before state 0x186. The translated FUN_0053fbb0 (part_08
  of the bench build, bb_0053FBB0..bb_005403ED) shows the state machine:
  [world+0x2d308] holds the hi bound of the table row shown; the switch
  compares the state with 1..600 and calls that row's condition; when it
  holds, 0x005403F1 calls FUN_0053f950 which finds the row whose lo is
  the state, writes state = its hi and text = its text, and calls
  FUN_00515af0 which sets [world+0x2d304] = 100000; FUN_00515b00
  decrements the timer every call and returns 1 only at zero, and the
  message box arrow (0x00532FCF) sets [world+0x2d304] = 1 (click zone
  x 136..186, y 270..480). Condition of states 320..600: 320 Grain Farm
  FUN_00515850(0,0x18); 330 Pig Farm (0,0x17); 340 Slaughterhouse
  (0,0x15); 350 Waterworks finished FUN_005158a0(0,0x1e); 355
  FUN_00515830 working area; 360/370/380 timer; 390 FUN_005157b0(4) and
  FUN_005157d0(1) (Crush mode); 400 Grain Mill (0,0x11) and Bakery
  (0,0x14); 500 Barracks (0,0x13); 505 sum residences 0x1b+0x1a+0x1c >
  2; 510 timer; 520 thief FUN_00515a30(0,0x17) != 0; 530..560 timer;
  570 [world+0x119445c] >= 0xaa; 580 timer; 590 FUN_00515ad0(); 600
  timer. tools/bench/tutorial-sem1.txt: waits raised (130->180 s,
  towers 420->580 s, geologists 45/30->60/45 s, smiths 180->250 s and
  150->210 s, Waterworks 420->580 s), wait 3 s before the msg26 arrow,
  two buffer arrow clicks after msg44try, timeout 1800->2700 s, and the
  candidate clicks (160,262), (168,232), (150,245), (176,275), (147,177)
  after the Medium Residence slot. Clean bench run 26 in
  target/bench/data-bunny: status completed, reason script complete,
  last_address 0x0062293A, 21492 frames, 2146.06 s, 3042521 syscalls,
  exit 0; mediumplaced3.png 2DA8F031B365 (third Medium Residence placed
  at (171,245), message 49 appears), medtry5.png 236EC930CB96 (click at
  (176,275) in the arrow zone advances to message 50, state 0x208),
  msg49try2.png F555632AEFD1, msg50try2.png 84D3BAEAB917, occ50.png
  B0A5A16611BF (Settlers tab 105,169; Occupations 51,198), thief1.png
  EC389D6F764D (click at (55,406), the single arrow of the bottom left
  card, tooltip "New Thief", no unit created: no carrier on screen).
  Message 50 waits for FUN_00515a30(0,0x17) != 0; run 26 stops at 0x208:
  the view (109,118) has no carrier on screen. Next: a view with
  carriers, then the arrow click (55,406) and the four timer states
  530..560 with the arrow (149,462) to message 55. No runtime or
  recompiler code changed; cargo check --workspace --offline ok; cargo
  test --workspace --offline: 13 launcher, 17 recompiler, 123 runtime
  unit and one integration (154) with the uncommitted changes of
  another session in the tree; on the commit 149.
- Tutorial at message 50: the Barracks and the third Medium Residence.
  tools/bench/tutorial-sem1.txt places the Barracks (Military list row 4
  left 38,340) on the dot (579,209) of the west view (minimap 95,115,
  barrackdots_w1c.png) and the Medium Residence (Misc. list row 1 right
  100,235) on the dot (171,245) of the residence view (minimap 109,118,
  mediumdots_res4.png). The clean bench of 20 December in
  target/bench/data-bunny: status completed, reason script complete,
  last_address 0x0062293A, 19432 frames, 1591.84 s, 2772184 syscalls,
  exit 0. The state goes 0x1f4 -> 0x1f9 (FUN_00515850(0,0x13) Barracks)
  -> 0x1fe (sum of the residences 0x1b+0x1a+0x1c > 2) -> 0x208 (arrow
  149,462, timer): msg48try.png B6AA02D9E041 (msg48: "In order to
  recruit enough soldiers you're going to need a bigger population. Let's
  build another medium residence East of the small residence."),
  msg49try2.png 6B66DCECC1E9 (msg49: "Wondering what lurks beyond the
  boundary of your territory? A thief is specialized in exploration and
  gathering information behind enemy lines."), msg50try2.png
  9BA5F19E25DE (msg50: "To recruit one, go back to the
  Settlers/Occupations menu and click on the single arrow next to the
  specialist on the bottom left. Make sure you have available carriers
  on your screen, or this procedure will fail."); barrackdots_w1c.png
  CBBC10E10ABF, barrackplaced2.png 8DBE5E49414F, mediumdots_res4.png
  AF4A513EEA5A, mediumplaced3.png D8661D26639E. Message 50 (state 0x208)
  waits for FUN_00515a30(0,0x17) != 0 (a thief); in the Occupations panel
  (Settlers tab 105,169, Occupations 51,198) the bottom left specialist's
  single arrow button spans x 47..63, y 399..414 (centre 55,406). Next:
  0x212..0x230 (msgs 51..54) timer, 0x23a (msg55)
  [world+0x119445c] >= 0xaa, 0x244 (msg56) timer, 0x24e (msg57)
  FUN_00515ad0() (DAT_00730f64 == 1), 0x258 and 0x262 (msgs 58, 59)
  timer. No runtime or recompiler code changed; cargo check --workspace
  --offline ok; cargo test --workspace --offline: 13 launcher, 17
  recompiler, 123 runtime unit and one integration (154) with the
  uncommitted changes of another session in the tree; on the commit 149.
- Tutorial at message 47 (and correction of the twentieth pass): the
  diagnostic copy target/bench/diag-data (a copy of data-bunny, runtime
  logging reads/writes of [world+0x2d308]) shows that in the runs where
  the message box showed message 39 then message 40 the tutorial state
  was still 0x15E (message 39): last DIAGWRITE_STATE value=0x15E at
  0x0053F998 and last state read at 0x0053FBB0 is 0x15E, with no write
  after it; state 0x15E waits for FUN_005158a0(0,0x1e) (Waterworks
  finished) which with a 300 s wait was not finished (it finished about
  20 s later in the run of 18:56). So it was neither the message queue
  (world+0xc66d8, FUN_00540400) nor a load; the twentieth pass was wrong
  to attribute message 46 to that run. The clean bench of 20 December
  with the wait after the Waterworks raised from 300 s to 420 s and the
  timeout from 1600 s to 1800 s reaches message 47: status completed,
  reason script complete, last_address 0x0051F0E0, 19260 frames, 1578.79
  s, 2742216 syscalls, exit 0; msg40check.png 3E2B000A040A, msg41b.png
  AC4E35EF27CE, msg42try.png D9E94CDD5D64, msg44try.png C8C2F458CF14,
  msg46b.png FB966E1AF9C1, afteryes.png B3533F67C99F, millplaced.png
  92CF9800D7CA, bakeryplaced.png BF1B9F594223, msg47try2.png
  F5C39DD08BB7 ("Now you should recruit a few soldiers. To do so build a
  barracks on the western edge of your empire..."). The minimap (85,110)
  (tile 132,200) shows unexplored terrain, forest and water and no valid
  Barracks dot (barrackdots.png 70900C6E0D75): message 47 (state 0x1f4)
  waits for FUN_00515850(0,0x13) Barracks (Military list row 4 left
  38,305) and the next pass must find the west view with its dots. No
  runtime or recompiler code changed (the diagnostic copy stays in
  target/); cargo check --workspace --offline ok; cargo test --workspace
  --offline: 13 launcher, 17 recompiler, 123 runtime unit and one
  integration (154) with the uncommitted changes of another session in
  the tree; on the commit 149.
- Tutorial at message 44: the crush of the eastern guard tower and the
  message box that falls back to message 40. The clean bench of 20
  December (status completed, reason script complete, last_address
  0x0051F0E0, 19458 frames, 1454.10 s, 2706106 syscalls, exit 0) leaves
  the working area mode with a click on the Waterworks tile (379,163)
  (FUN_00524fa0 writes 3 to [world+0x2d298] from the == 2 branch), selects
  the eastern most guard tower at (283,264) (towerpanel2.png "Guard
  Tower") and clicks the top right button (112,225) (0x21 < uVar28,
  uVar25 0x16..0x1d sets [world+0x2d298] = 1): message 46 appears with
  the confirmation dialog "Do you really want to crush..." YES (19,416)
  NO (78,416); YES demolishes the tower (afteryes.png). State 0x190
  (msg46) waits for FUN_00515850(0,0x18), (0,0x11) Grain Mill (Food row 2
  right 100,270) and (0,0x14) Bakery (Food row 3 right 100,305): the
  green dots of milldots.png (e.g. (308,138)) and bakerydots.png
  ((612,256)) place them (millplaced.png, bakeryplaced.png; green pixels
  673 -> 246 and 355 -> 246). After YES the message box shows message 39
  and then message 40 text instead of message 47 (afteryes.png,
  millplaced.png, msg47try2.png): the writes of [world+0x2d308] are only
  0x4FCE0D init, 0x50915D load, 0x50A23E save and 0x53F9A5 FUN_0053f950
  (which advances through the table at 0x72faf0), so either the message
  box shows older queued messages (list at world+0xc66d8, FUN_00540400
  called from FUN_0053f950) or the state was restored by a load path; the
  next pass must read [world+0x2d308] at runtime to tell. State 0x1f4
  (msg47) would wait for FUN_00515850(0,0x13) Barracks (Military
  Buildings 82,199, Military list row 4 left 38,305; dots photographed in
  barrackdots.png). Screenshots of the final run (SHA-256 first 12 hex):
  afterexit.png AA41C981F7BB, towerpanel2.png C87B085567E6, msg46b.png
  A814D7D87F94, afteryes.png AC2745CB1EF6, millplaced.png F0DA823641C1,
  bakeryplaced.png 2C66A9DA0BFB, msg47try2.png 348096A65C26,
  barrackdots.png 0C3FEB63C27C. No runtime or recompiler code changed;
  cargo check --workspace --offline ok; cargo test --workspace --offline:
  13 launcher, 17 recompiler, 123 runtime unit and one integration (154)
  with the uncommitted changes of another session in the tree; on the
  commit 149.
- The tutorial goes from message 39 to message 44: the clean bench of
  20 December waits 300 s for the Waterworks (150 s left it at 63 %
  leveled), sees message 40, selects the waterworks at (379,163) and
  clicks the red-orange-green circles button at (72,225) (state 0x163
  waits for FUN_00515830: [world+0x2d284] == 4 && [world+0x2d298] == 2),
  which gives message 41; the arrow at (149,462) then carries the timer
  states 0x168, 0x172 and 0x17c from message 41 to 42, 43 and 44 (state
  0x186, status completed, reason script complete, last_address
  0x0062293A, 22313 frames, 1432.58 s, 2860302 syscalls, exit 0). State
  0x186 waits for FUN_005157b0(4) && FUN_005157d0(1): [world+0x2d284] ==
  4 && [world+0x2d298] == 1, the eastern most guard tower selected, the
  "Crush Building" button in the top right corner and the "Yes"
  confirmation (message 45, 0x700bc, is not a table row). The click at
  (283,264) on the tower did not select it (towerpanel.png still shows the
  Waterworks panel): the working area mode of message 41 was still
  active and map clicks were setting the working area centre; the towers
  in the east view are the big stone towers at about (215,265) and
  (300,245), and the top right menu button is probably the crossed tools
  at (112,225). The script tools/bench/tutorial-sem1.txt (timeout 1400 s
  -> 1600 s) takes msg40check, waterpanel, msg41try, msg41b, msg42try,
  msg43try, msg44try, towerpanel. Screenshots of the final run (SHA-256
  first 12 hex): msg40check.png 244772EAE2DF, msg41b.png 314A7A8FBE5B,
  msg42try.png 96BC0E3B83CA, msg44try.png 7BC25A7367E3, towerpanel.png
  6DF5358A9C62. No runtime or recompiler code changed; cargo check
  --workspace --offline ok; cargo test --workspace --offline: 13 launcher,
  17 recompiler, 123 runtime unit and one integration (154) with the
  uncommitted changes of another session in the tree; on the commit 149.
- The tutorial goes from message 36 to message 39 and places the
  Waterworks: the clean bench of 20 December ends with message 39 on
  screen while the Waterworks is still a building site at 63 % leveled
  after 150 s (status completed, reason script complete, last_address
  0x700000FA, 19846 frames, 1275.00 s, 2478928 syscalls, exit 0). State
  0x140 (msg36) waits for FUN_00515850(0,0x18) Grain Farm: the camera goes
  east with the minimap (120,100) (tile (192,180) from FUN_0051b560 with
  N = [world+0x2d2d0] = 256) and the Grain Farm takes the dot (444,298)
  of graindots2.png (the second click (428,285) closed the menu; the list
  is reopened with Buildings (26,163), Food Buildings (50,199)). State
  0x14a (msg37) waits for FUN_00515850(0,0x17) Pig Farm: Food list row 2
  left (38,270), dot (531,102) of graindots2.png, placed (pigplaced.png)
  -> msg38. State 0x154 (msg38) waits for FUN_00515850(0,0x15)
  Slaughterhouse: Food list row 3 left (38,305), dot (404,65) of
  graindots2.png, placed (slaughterplaced.png) -> msg39. State 0x15e
  (msg39) waits for FUN_005158a0(0,0x1e) Waterworks finished: Food list
  row 4 left (38,340), dot (379,163) of waterdots3.png (the first try
  (339,79) was a Grain Farm field dot and failed) placed it
  (waterplaced.png), but after 150 s it is "Building Site: Waterworks 63
  % leveled" (waterpanel.png). The menu of the selected Waterworks has
  the red-orange-green circles button (working area, message 40) at
  about (72,225) in the row y ~225, next to the house (21,225), tool
  (47,225) and crossed tools (112,225): with [world+0x2d284] == 4 it
  sets [world+0x2d298] = 2 and FUN_00515830 returns 1. The script
  tools/bench/tutorial-sem1.txt (timeout 1200 s -> 1320 s -> 1400 s)
  takes east2, graindots2, msg37try, pigdots3, pigplaced, msg38try,
  slaughterdots3, slaughterplaced, msg39try, waterdots3, waterplaced,
  msg40check, waterpanel. Screenshots of the final run (SHA-256 first 12
  hex): msg37try.png 18068D65670A, msg38try.png AD933E348CDD, msg39try.png
  9CCE221773EF, waterpanel.png 03625D63E106. No runtime or recompiler code
  changed; cargo check --workspace --offline ok; cargo test --workspace
  --offline: 13 launcher, 17 recompiler, 123 runtime unit and one
  integration (154) with the uncommitted changes of another session in
  the tree; on the commit 149.
- The tutorial goes from message 32 to message 36: the clean bench of
  20 December reaches message 33, 34, 35 and 36 (1095.29 s, 15820 frames,
  2010921 syscalls, last_address 0x700000FA, exit 0). State 0xe1 (msg32)
  waits for FUN_00515850(0,0xb), (0,0xc), (0,0xd): Iron Smelter (Resource
  list row 3 right, 100,305), Tool Smith (Resource list row 5 right,
  100,375) and Weapon Smith (Military list 82,199 row 3 left, 38,305);
  state 0xe6 (msg33) waits for sum FUN_00515850(0,0x1b)+(0,0x1a)+(0,0x1c)
  > 1 (Medium Residence: Misc. list 108,199 row 1 right, 100,235, in the
  residence view reached with the minimap at (109,118)); state 0xf0
  (msg34) waits for FUN_005158a0(0,0xb), (0,0xc), (0,0xd) (the three
  smiths finished, about 330 s after they are placed); state 0xfa (msg35)
  is the arrow timer at (149,462) and state 0x140 (msg36) waits for
  FUN_00515850(0,0x18) (Grain Farm: Food Buildings 50,199 row 1 right,
  100,235). The valid spots change after every building and were read from
  the screenshots of the previous run: the Iron Smelter at (467,464)
  (smelterdots.png), the Weapon Smith at (635,471)
  (weaponsmithdots2.png), the Tool Smith at (531,163) in the residence
  view (mediumdots2.png; in the mountain view no Tool Smith spot is left
  after the Weapon Smith, toolsmithdots3.png), the Medium Residence at
  (444,58) (msg35.png after the 180 s wait: its first clicks (619,222)
  and (564,312) failed because the spot was gone or was sand). The script
  tools/bench/tutorial-sem1.txt (timeout 900 s -> 1200 s) now builds them,
  waits 180 s and 150 s and takes msg33, msg34b, msg35b, msg36b,
  graindots; the Food Buildings (50,199) and Grain Farm slot (100,235)
  are selected in graindots.png but no valid dot is visible in the
  current view (the next pass must move the camera to the flat green land
  in the east). Screenshots of the final run (SHA-256 first 12 hex):
  msg33.png 619CE38526EA, msg34b.png 3DA64C14526B, msg35b.png
  EB6669FC4F72, msg36b.png 38423816E689, graindots.png 683DFC995271 (same
  as stop.png). No runtime or recompiler code changed; cargo check
  --workspace --offline ok; cargo test --workspace --offline: 13 launcher,
  17 recompiler, 123 runtime unit and one integration (154) with the
  uncommitted changes of another session in the tree; on the commit 149.
- The tutorial goes on to message 32: the rest of the state table at
  0x72faf0 (59 rows) and the conditions of FUN_0053fbb0 were read and the
  helpers decompiled. The building type ids are the indices of the
  building name list of GFX/siedler3_08.7c003e01f.dat (Coal Mine 7, Iron
  Ore Mine 9, Iron Smelter 11, Tool Smith 12, Weapon Smith 13, Grain Mill
  17, Barracks 19, Bakery 20, Slaughterhouse 21, Pig Farm 23, Grain Farm
  24, residences 26..28, Waterworks 30); FUN_00515850(owner, type) counts
  buildings in the list at world+0x1499e60 (stride 0x3a, byte 0 owner,
  byte 6 type), FUN_005158a0 the finished ones (byte 0x21 == 0),
  FUN_00515830 tests [world+0x2d284] == 4 && [world+0x2d298] == 2,
  FUN_005157b0/FUN_005157d0 test [0x2d284]/[0x2d298], FUN_00515a30 counts
  the selected units at world+0x12a5ea0. The left panel slots of
  FUN_00524fa0: Buildings tab (26,163), Resource Buildings (22,199), Food
  (around 50,199), Military (82,199), Misc (108,199); Resource list row 3
  left Iron Ore Mine (38,305), row 3 right Iron Smelter (100,305), row 5
  left Coal Mine (38,375), row 5 right Tool Smith (100,375); Military row
  3 left Weapon Smith (38,305). Message 30 (state 0xd2) and message 29
  (state 0xc8) use FUN_00515b00 (the arrow timer); message 31 (state
  0xdc) waits for FUN_00515850(0,7) and (0,9): Coal Mine and Iron Ore
  Mine; message 32 (state 0xe1) waits for FUN_00515850(0,0xb), (0,0xc),
  (0,0xd). tools/bench/tutorial-sem1.txt (timeout 840 s -> 900 s) after
  msg29 clicks the arrow at (149,462) twice, opens Buildings (26,163) and
  Resource Buildings (22,199), clicks Coal Mine (38,375) and the green
  dot (516,333), Iron Ore Mine (38,305) and the green dot (356,396), and
  takes msg30, msg31, coalmine, coalplaced, ironmine, ironplaced, msg32.
  Clean bench of 20 December in target/bench/data-bunny: status completed,
  reason script complete, last_address 0x0062293A, 9523 frames, 741.56 s,
  1156388 syscalls, exit 0; msg32.png 4934154DFE1B shows message 32. No
  runtime or recompiler code changed; cargo check --workspace --offline
  ok; cargo test --workspace --offline: 13 launcher, 17 recompiler, 123
  runtime unit and one integration (154) with the uncommitted changes of
  another session in the tree; on the commit 149.
- The condition that moves the tutorial from message 26 to message 27 is
  the arrow button of the message box. In S3.EXE the condition checker
  FUN_0053fbb0 runs only when the mission number DAT_007dfdb0 is 0x63
  (0x0053E61E, call 0x53fbb0 at 0x0053E629) and reads the tutorial state
  at [world+0x2d308] (world = [controller+0x3a0]); while message 26 is
  displayed the state is 0xaa (table at 0x72faf0: row 25 [0xa0, 0xaa,
  0xfd, 0x700a9], row 26 [0xaa, 0xb4, 0xfd, 0x700aa] message 27, row 27
  [0xb4, 0xbe, 0xfe, 0x700ab] message 28, row 28 [0xbe, 0xc8, 0xfd,
  0x700ac] message 29). The state 0xaa term at 0x0053FF26 calls
  FUN_00515b00, which decrements [world+0x2d304] and returns 1 when it is
  zero; FUN_0053f950 sets it to 100000 at each message (FUN_00515af0
  called at 0x0053F9AF). The only other writer of 0x2d304 is 0x00532FD5
  in FUN_00524fa0 (the left-button handler), which sets it to 1 when
  DAT_007dfdb0 == 0x63, [controller+0x78] == 0, mouse x - 136 < 0x32 and
  480 - mouse y < 0xD2: the message box arrow at the bottom left (zone
  x 136..185, y 271..480 of the 640x480 screen; layout constants at
  0x4C6D70..0x4C6E15). The script tools/bench/tutorial-sem1.txt (timeout
  raised 720 s -> 840 s) now clicks the arrow at (149, 462) after message
  26, selects the geologists at (16, 344), clicks the minimap at
  (105, 84), right clicks the mountain at (480, 240), clicks the arrow at
  (149, 427), waits 45 s, clicks "Find Resources" at (45, 420) and waits
  30 s. Clean bench of 20 December in target/bench/data-bunny: status
  completed, reason script complete, last_address 0x0051F0E0, 9415
  frames, 727.52 s, 1122904 syscalls, exit 0; msg28.png 7FFE8D3D0634 and
  msg29.png 017B73D6C433 show messages 28 and 29 (msg27.png B809240B8732
  message 27). No runtime or recompiler code changed; cargo check
  --workspace --offline ok; cargo test --workspace --offline: 13
  launcher, 17 recompiler, 123 runtime unit and one integration (154) with
  the uncommitted changes of another session in the tree; on the commit
  149.
- No code or script changed; the condition that moves the tutorial from
  message 26 to message 27 was looked for with rea/Ghidra and in the
  tutorial map and it was not found. Map/TUTORIAL/T1.MAP (420572 bytes)
  has version 0x0A at offset 4 and its parts [type 4 LE][length 4 LE]
  start at offset 8, data length = length - 8, data decrypted with the XOR
  stream of key = type & 0xFF; the walk from 8: type 0x0353 len 1944,
  MapInfo 1 len 32, PlayerInfo 2 len 98, TeamInfo 3 len 45, 0x02A6 len
  3073, Preview 4 len 18444, Area 6 len 393228, 0x02CD len 1441, Settlers
  7 len 336, Buildings 8 len 36, Resources 9 len 260, 0x0534 len 1616, EOF
  0 len 8. T1.MAP has no QuestText (11) and no QuestTip (12) part:
  Map/SINGLE/Beginner I.MAP has 0x0a, 0x0b and 0x0c and its part 11
  decrypts to the mission text ("Two of your opponents occupying the
  highlands in the north of the island must be defeated...") and part 12
  to the tip ("Make sure you secure your borders..."). The four other
  types of T1.MAP (0x0353, 0x02A6, 0x02CD, 0x0534) do not decrypt to text
  with any key 0..255 and appear also in S3/MIS_M/E/E2.MAP (E1 and E3
  share 0x0202, 0x020B, 0x0276, 0x024F). GFX/siedler3_07.7c003e01f.dat
  (818006 bytes, magic 0x00041304) holds the tutorial messages as
  consecutive strings: message 1 is index 2096, message n = 2095 + n (25
  = 2120 offset 211663, 26 = 2121 offset 211847, 27 = 2122 offset 212094);
  the binary has no table of these indices (no dwords or words
  0x848..0x84B in sequence, no dword 211663, 211847 or 212094). String
  "Tutorial\t1.map" at 0x69E6E8 has only the xref 0x473F82 in FUN_00473f80
  (it calls FUN_00401a10, a char* string constructor); "siedler3_??." at
  0x7A2DAC is referenced from 0x5F9994 in FUN_005f6fd0 (callers
  FUN_0042e430, FUN_00497ef0); no RTTI class is named for the tutorial
  (CMsgConsole, CCampaignDialog and CBriefingDialog exist). The probes of
  the previous pass excluded the selection with the green dots (w15, w16),
  the RMB order to the mountain and the click on "Find Resources" (w15)
  and the wrap box (w12, w16): message 26 stays. No clean bench was
  needed: code and script are those of commit 432fe4d (same in 7176043),
  whose clean bench in `target/bench/data-bunny` ends `status: completed`,
  `reason: script complete`, `last_address: 0x0062293A`, 8485 frames,
  641.91 s, 1008814 syscalls, exit 0 (`msg26.png` `19E07F0BCEA7`).
  `cargo check --workspace --offline` ok; `cargo test --workspace
  --offline`: 13 launcher, 17 recompiler, 123 runtime unit and one
  integration (154) with the uncommitted changes of another session in the
  tree; on the commit 149.
- No runtime or recompiler code changed; the left-button drag was checked
  and the selection of the message 26 of the tutorial was tried. The
  runtime reports the movements with the left button held:
  `crates/s3-runtime/src/window.rs` `move_mouse` sends WM_MOUSEMOVE 0x0200
  with `wparam = mouse_flags()` (MK_LBUTTON 1 while the button is down) and
  the test `mouse_messages_report_the_buttons_still_held` in
  `crates/s3-runtime/src/bench.rs` checks it (0x0200 wparam 0x15 with left,
  right and shift). In the game (rea/Ghidra) the window procedure at
  0x0045C860 (vtable 0x657238 slot +0x78) sends 0x0200 at 0x0045CAD4 to
  [vtable+0x48] = FUN_0045BE80 (event class 0x16 through FUN_004309C0),
  0x0201 at 0x0045CB44 to [vtable+0x38] = FUN_0045B630 (event class 0x10,
  0x11 for the 0x0203 double click) and 0x0202 at 0x0045CBA5 to
  [vtable+0x3c] = FUN_0045B850 (event class 0x12); DirectInput FUN_0045CE10
  handles dwOfs 0 and 4 only (dwOfs 8 and 0x0c..0x0f return). Probes (not
  committed, in `target/bench/out`): w14 (654.62 s, 8776 frames, exit 0)
  shows the white selection rectangle drawn during a manual left drag
  (413, 194) -> (446, 228), the click at (430, 210) on grass (the geologists
  move), a small box selecting nothing, ALT + click doing nothing and the
  box (270, 230) -> (450, 330) selecting the Small Residence; w15 (695.85 s,
  8521 frames, exit 0) clicks the small button at (16, 344) on the left
  column of the top left specialist group (panel to the 8-icon list with
  "Find Resources"), clicks the minimap at (105, 84), right clicks the
  mountain at (480, 240) and after 45 s five geologists stand on the rocks
  with green square dots in white brackets over their heads (`walk3.png`,
  `findres2.png`); the click at (45, 420) on "Find Resources" does not
  change the message; w16 (651.73 s, 8320 frames, exit 0) shows 3 geologists
  with the green dot marker in the residence view before any click
  (`r0.png`), the click at (16, 344) keeping them, a click on the sand at
  (470, 320) deselecting them and a slow manual wrap (270, 160) ->
  (465, 300) leaving one marker at (274, 218). The tutorial stays at
  message 26 and message 27 is not reached. No clean bench was needed: the
  script and the code are the same as commit 432fe4d, whose clean bench in
  `target/bench/data-bunny` ends `status: completed`, `reason: script
  complete`, `last_address: 0x0062293A`, 8485 frames, 641.91 s, 1008814
  syscalls, exit 0 (`msg26.png` `19E07F0BCEA7`, same as `stop.png`).
  `cargo check --workspace --offline` ok; `cargo test --workspace
  --offline`: 13 launcher, 17 recompiler, 123 runtime unit and one
  integration (154) with the uncommitted changes of another session in the
  tree; on the commit 149.
- The bench script `tools/bench/tutorial-sem1.txt` (timeout 720 s) now goes
  from message 25 to message 26: it clicks the Settlers tab at (105, 169),
  the Occupations button at (51, 198) and the double arrow next to the top
  left specialists at (53, 342). Probe w10 (641.44 s, 7955 frames, exit 0)
  shows the Occupations panel with the rows "20 % Carriers", "25 % Diggers",
  "25 % Builders" (arrow widgets x 15..23, y 240..305) and "Specialists"
  with four groups in a 2x2 grid (a figure and two buttons: the double
  chevron above, the single chevron below; the top left double arrow at
  about (53, 342)); probe w11 (643.60 s, 8529 frames, exit 0) shows message
  26 after those clicks: "Near your residence you'll see a few specialists
  with a backpack. These are your geologists. Please select them now. Hold
  down the left mouse button (LMB) and wrap them. If you see green dots
  over their heads, you've succeeded in selecting them." (no arrow; the
  Occupations panel stays open). Selecting the geologists did not advance
  the tutorial: probe w12 (646.12 s, 8556 frames, exit 0) with the minimap
  click (109, 117) (residence view; geologists with a light backpack around
  (293..313, 237..263), (305..330, 285..315), (247..263, 193..220) and
  (200..213, 170..183)) and the LMB drag (230, 150) -> (440, 340) turns the
  panel into a list of 8 icons (3 + 4 + 1) with the "Find Resources" button
  but leaves the message at 26 with no green dots over the heads (a scan
  for live green pixels finds only trees); probe w13 (647.49 s, 8482
  frames, exit 0) with the larger box (150, 155) -> (460, 345) selects the
  Small Residence (panel "Small Residence"), and a double click at
  (315, 300) on a geologist leaves the panel empty, the message still 26.
  The clean bench `tutorial-sem1` of 19 December in `target/bench/data-bunny`
  (build of commit 2f7af16, `target/bench/data/build` untouched) ends
  `status: completed`, `reason: script complete`, `last_address: 0x0062293A`,
  8485 frames, 641.91 s, 1008814 syscalls, exit 0. Screenshots (hash =
  SHA-256 first 12 hex): `last.png` `20C98A5F32CD` (message 1), `f1.png`
  `5FFA2E1C9904` (message 2), `msg3.png` `241CF6284FAC`, `msg4.png`
  `7CBB1C68EE77`, `msg5.png` `9A093D8C4331`, `msg6.png` `F0B3146AAEC9`,
  `rmb1.png` `96D81B4FB6CB`, `rmb2.png` `A46208711A09` (message 7, arrow
  (149, 445)), `msg8.png` `BE7BCE0E47E2`, `msg9.png` `221451E94BA9`,
  `msg10.png` `336877771C5C`, `msg11.png` `A019B1DBA928`, `woodview.png`
  `56601687E4F5`, `placed.png` `F448E368405D`, `msg12.png` `2B09165AB5EC`,
  `msg13.png` `6BE31524C011` (arrow (149, 427)), `msg14.png` `442910278532`
  (arrow (149, 462)), `msg15.png` `E15101DD3023`, `sawmill.png`
  `557566594606`, `sawplaced.png` `3BD534B0509D`, `msg16.png`
  `583A077A79DA`, `eastview.png` `59612E2A421E`, `stoneplaced.png`
  `329B4F07762C`, `msg17.png` `8157E42B92E1`, `guardtowers.png`
  `437DB524A307`, `msg18.png` `5F7265273F88` (arrow (149, 427)),
  `msg19.png` `687BCE1C8932`, `southview.png` `FC6CECCFB5B5`, `resplaced.png`
  `CAC7EC9941CC`, `msg20.png` `E8B60150F0D3`, `forestview.png`
  `B2AAC1FFE7D6`, `foresterplaced.png` `5CC4C8609458`, `msg21.png`
  `2AF09E7C0D0C`, `msg22.png` `904A647B6DA4`, `wood2dots.png`
  `14090477616C`, `wood2placed.png` `11704511D833`, `msg23.png`
  `35DE06A0F7AC` (arrow (149, 462)), `msg24.png` `E29DFC789655` (arrow
  (149, 427)), `msg25.png` `CD853F2A5082`, `msg25b.png` `70A7EAAEE6A8` and
  `msg26.png` `19E07F0BCEA7` (same as `stop.png`). Message 26 asks to select
  the geologists; the selection is not solved yet, and the run already
  takes 641.91 s (timeout 720 s) with every probe of this part about 645 s.
  No runtime or recompiler code changed; tests: 12 launcher, 17 recompiler
  (16 on the commit), 120 runtime unit and one integration (150 in the
  working tree, 149 on the commit).
- The bench script `tools/bench/tutorial-sem1.txt` (timeout 720 s) now goes
  from message 22 to message 25: it selects the Woodcutter's Hut at
  (38, 234) in the Resource Buildings list and places the second hut on
  the yellow dot at (579, 375) of the forest view (probe w6 shows the 10
  yellow/orange dots only in the bottom right corner x 539..627,
  y 368..384; a click next to the forester's tile did nothing), which
  gives message 23 ("Two woodcutters' huts, a forester's hut, a sawmill
  and a stonecutter's hut make up a fully functional building resource
  center...") with its arrow at (149, 462); the arrow gives message 24
  ("You should be able to see the mountains to the North... Now go back
  South and center the screen over the small residence.") with its arrow
  at (149, 427), and that arrow gives message 25 ("I want you to recruit
  5 geologist to search for minerals. Locate the 'Settlers' menu and
  click on the 'Occupations' button. Click on the double arrow next to
  the top left specialists."), which has no arrow. A click on the minimap
  at (105, 84) shows the northern mountains and (109, 117) centres the
  small residence, but message 24 goes on with its arrow alone. The wait
  after message 21 was raised from 280 s to 420 s: an official run with
  280 s was still at message 21 in `msg22.png` at +280 s (msg23..msg25
  stayed at message 21), while probes w5..w9 had message 22 by then. The
  clean bench `tutorial-sem1` of 19 December in `target/bench/data-bunny`
  (build of commit 5d82642, `target/bench/data/build` untouched) ends
  `status: completed`, `reason: script complete`,
  `last_address: 0x700000FA`, 8376 frames, 637.77 s, 1003879 syscalls,
  exit 0. Screenshots (hash = SHA-256 first 12 hex): `last.png`
  `FFC845FC9FE8` (message 1), `f1.png` `157F2B7E2092` (message 2),
  `msg3.png` `C6D76322879F`, `msg4.png` `9CA79713066B`, `msg5.png`
  `01E5C3C8E86C`, `msg6.png` `30F0EDD97780`, `rmb1.png`
  `A6D1AC3D1E26`, `rmb2.png` `1D71A7848FC4` (message 7, arrow
  (149, 445)), `msg8.png` `9F157DF36BF5`, `msg9.png` `F69B88FD84DD`,
  `msg10.png` `09F072DD7B2F`, `msg11.png` `8A08FE92D301`, `woodview.png`
  `78E99AC81A96`, `placed.png` `E35C3CE8FCBB`, `msg12.png`
  `314341677C3B`, `msg13.png` `B10A0FDE0E7B` (arrow (149, 427)),
  `msg14.png` `7A8A4844CDE4` (arrow (149, 462)), `msg15.png`
  `156A03B72C24`, `sawmill.png` `1F29F49BCC2E`, `sawplaced.png`
  `84177BF9A0E1`, `msg16.png` `766CFCA9B80D`, `eastview.png`
  `6C7A891D8C8A`, `stoneplaced.png` `B872BF0EC762`, `msg17.png`
  `54968E64653D`, `guardtowers.png` `18DB2A17AFAE`, `msg18.png`
  `4C930747D557` (arrow (149, 427)), `msg19.png` `7FE8E747DC9D`,
  `southview.png` `AEE9D2F58B5F`, `resplaced.png` `A8AAD342AABB`,
  `msg20.png` `728458422BA9`, `forestview.png` `BB535604AC71`,
  `foresterplaced.png` `32137283FF61`, `msg21.png` `F28FF57C70E8`,
  `msg22.png` `5554670098A7`, `wood2dots.png` `ACFA641C0157`,
  `wood2placed.png` `B6C7FDD990C0`, `msg23.png` `2834E495BC30` (arrow
  (149, 462)), `msg24.png` `0FAA927A5795` (arrow (149, 427)),
  `msg25.png` `867908889B8F` and `msg25b.png` `F97840A1C5B4` (same as
  `stop.png`). Message 25 asks to recruit 5 geologists through the
  Settlers menu (Occupations button, the double arrow next to the top
  left specialists) and is not scripted: the run already takes 637.77 s
  and every probe of this part 500 s or more. No runtime or recompiler
  code changed; tests: 12 launcher, 16 recompiler, 120 runtime unit and
  one integration (149).
- The bench script `tools/bench/tutorial-sem1.txt` (timeout 580 s) now goes
  from the woodcutter's hut to message 22: it waits 130 s for the hut to be
  built (message 13 appears between 103 s and 120 s after the click),
  clicks the arrows of messages 13, 14 and 18 and selects the buildings the
  tutorial asks for: Sawmill at (100, 235) on the yellow dot (515, 200)
  (message 15), Stonecutter's Hut at (40, 271) on the green dot (258, 412)
  (message 16), three Guard Towers at (227, 224), (283, 264) and (195, 295)
  (message 17), Small Residence at (40, 235) on the green dot (320, 214)
  (message 19) and Forester's Hut at (99, 270) on the green dot (451, 321)
  (message 20); then it waits 280 s for the guard towers to be built and
  garrisoned by the swordsmen and shows message 22. From message 11 on the
  camera is placed with clicks on the minimap: a click at P puts the centre
  of the view rectangle of the minimap (20 x 25 px for the 640x480 screen)
  at P + (2, 6.5) and always on the same place of the map (probes n31 and
  n32: clicks (95, 100), (60, 60) and (95, 100) again give the same view,
  shift (0, 0), correlation 0.975), while the right button drags scroll by
  a distance that changes from run to run (n22/n23 shift (35, 38); n29/n30
  dotted field at y 355..412 and y 239..284; n35 missed the stonecutter
  click). Minimap points used: (100, 100) the woodcutter field, (120, 100)
  the eastern rocks, (109, 118) south of the HQ, (95, 100) the forest.
  Arrow centres: message 13 (149, 427), message 14 (149, 462), message 18
  (149, 427); messages 19 and 22 have no arrow. The clean bench
  `tutorial-sem1` of 19 December in `target/bench/data-bunny` (build of
  commit 5d82642, `target/bench/data/build` untouched) ends `status:
  completed`, `reason: script complete`, `last_address: 0x0051F0E0`, 6516
  frames, 489.82 s, 780439 syscalls, exit 0. Screenshots (hash = SHA-256
  first 12 hex): `last.png` `847381538F13` (message 1), `f1.png`
  `70821F417621` (message 2), `msg3.png` `88E5EFCC6E87`, `msg4.png`
  `306D614F602A`, `msg5.png` `1AEF85829B1A`, `msg6.png` `129A41933B41`,
  `rmb1.png` `DA7001490398`, `rmb2.png` `7FD31413227C` (message 7, arrow
  (149, 445)), `msg8.png` `DC8D99E6BF6D`, `msg9.png` `4104447973C0`,
  `msg10.png` `E399F03EB4AC`, `msg11.png` `CCD1491D201C`, `woodview.png`
  `42209F0A9662`, `placed.png` `D20FDF6B12E2`, `msg12.png` `846722203B27`,
  `msg13.png` `12CA53B2601D` (arrow (149, 427)), `msg14.png`
  `0DC5F831D4B7` (arrow (149, 462)), `msg15.png` `B476EEEE6CF4`,
  `sawmill.png` `880BE9B4B281`, `sawplaced.png` `AE8234B81DC1`, `msg16.png`
  `F6923596EC48`, `eastview.png` `E042F31F3AD3`, `stoneplaced.png`
  `C5209C4D0112`, `msg17.png` `406D001ACF13`, `guardtowers.png`
  `CBCFDEE8780C`, `msg18.png` `198D640D2DAD`, `msg19.png`
  `D758E3A559A2`, `southview.png` `6DB886D2FC3A`, `resplaced.png`
  `E1C17B2AA294`, `msg20.png` `FE5461026497`, `forestview.png`
  `2EF7321AEFFA`, `foresterplaced.png` `0C29E00D0F5A`, `msg21.png`
  `D5265D7316DC` and `msg22.png` `B585C0BD55C6` (same as `stop.png`).
  The probe `tutorial-probe-w5` (449.89 s, 5975 frames, exit 0) shows
  message 21 at `w180` (elapsed about 390 s) and message 22 at `w240`
  (about 450 s): the garrison arrives between 180 s and 240 s after
  message 21, so the script waits 280 s. The tutorial goes on with message
  22 ("Build another woodcutter's hut northwest of the forester's hut..."),
  not scripted yet. No runtime or recompiler code changed; tests: 12
  launcher, 16 recompiler, 120 runtime unit and one integration (149).
- The runtime no longer pays a mutex and a binary search for every block
  of the game. The bench was at about 5 frames per second on one core
  (probe `tutorial-probe-fps`: 34.58 s of CPU in 37.93 s of wall time, 80
  frames in 37.55 s): the generated loop `s3_core::run_from` called
  `s3_runtime::set_eip` (a global `Mutex<Vec<(u32,u32)>>` `HISTORY`
  locked and pushed, plus a global atomic `BLOCKS` fetch) and `block_at`
  (a binary search over 161,046 blocks) for every one of the 182,485,811
  blocks the probe run executed (`tutorial-probe-fps2`, instrumented copy
  only). Microbenchmarks on the host: `set_eip` 63.5 ns per block against
  6.3 ns with a thread-local ring; `block_at` 66..194 ns per lookup
  against 5.2..27 ns with a direct table. `crates/s3-runtime/src/lib.rs`:
  `HISTORY` is a thread-local `RefCell` ring of 32 entries
  (`HISTORY_LEN`), `history()` reads it oldest first; test
  `the_history_keeps_the_last_blocks_in_order`. `bench.rs`: `on_block`
  counts blocks in a thread-local `Cell` and checks the timeout every 1024
  blocks of its thread. `codegen.rs`: the generated core keeps a `Lookup`
  with a table by address (a u32 index+1 for every byte, 2,437,101 places
  about 9.7 MB) and a separate table for the trampolines at
  `HIGH_BASE = 0x70000000`; `block_at` and `is_code` use it; an address
  without a block still goes to `unsupported_at`; test
  `the_core_looks_the_blocks_up_by_address`. The clean bench
  `tutorial-sem1` of 19 December in `target/bench/data-bunny` (rebuilt
  with `-Rebuild`, `target/bench/data/build` untouched) ends `status:
  completed`, `reason: script complete`, `last_address: 0x0062293A`, 510
  frames, 46.26 s, 99590 syscalls, exit 0 (before the fix in the same copy:
  233 frames, 64.20 s, 69223 syscalls). Screenshots (hash = SHA-256 first
  12 hex): `last.png` `1BDED455AAFE` (message 1), `f1.png` `5A5768631659`
  (message 2, arrow (149, 445)), `msg3.png` `9B864997AE40` (arrow
  (149, 409)), `msg4.png` `8F7355F03CB0` (arrow (149, 427)), `msg5.png`
  `D9FFACEDA5E6` (arrow (149, 445)), `msg6.png` `4D6E89EDEC3F`,
  `rmb1.png` `6A76D8AA587A`, `rmb2.png` `6D8614A89096` (message 7, arrow
  (149, 445)), `msg8.png` `FD8E9395F30C`, `msg9.png` `44B3C78E0D9B`,
  `msg10.png` `51458C623E5C`, `msg11.png` `1E30CB69F3BD`, `west.png`
  `392A320B4BB1`, `north.png` `398EB8A8AC0C`, `placed.png` `1EC2A8377796`
  and `msg12.png` `E044C50B0DE1` (same as `stop.png`). The same fps probe
  after the fix (`tutorial-probe-fps3`) gives 412 frames in 33.18 s
  (30.70 s CPU in 33.53 s wall); the probe `tutorial-probe-msg13` (223.75
  s, 2619 frames, exit 0) shows message 12 with the hut under construction
  in `r60` and message 13 in `r120` and `r180` (arrow circle x 137..161,
  y 415..439, centre (149, 427)); before the fix `tutorial-probe-next19`
  was still at message 12 200 s after the click. Tests: 12 launcher, 16
  recompiler, 120 runtime unit and one integration (149).
- The mouse of DirectInput now reports its movements to the game: the
  runtime answers `get_device_data` with the buffered axis events instead
  of 0 events. The Tutorial asked for the RMB navigation (message 6) and
  the view did not move even though the window messages of the right
  button were delivered (`target/bench/out/tutorial-probe-rmb-wndproc/probes.err`:
  `0x0204`, `0x0200` with wparam 2, `0x0205`): the game reads the mouse
  with the buffered data of DirectInput (main loop `FUN_00404889`,
  `FUN_005ba260` peek `GetDeviceData(0x10, NULL, &count=-1, DIGDD_PEEK=1)`,
  `FUN_005ba290` read `GetDeviceData(0x10, buffer, &count=2, 0)`, events
  of 16 bytes to `FUN_0045ce10` on dwOfs 0 = X and 4 = Y ->
  `FUN_0045cea0` dx/dy -> event class 0x17 in `FUN_0045ce90`; data
  format `0x0062EF60`, objects `0x0062EEF0`, DIMOUSESTATE layout).
  `crates/s3-runtime/src/window.rs` now keeps `mouse_events`, filled by
  `move_mouse` with `(0, dx)` and `(4, dy)`; `dinput.rs` returns the
  count for a NULL buffer (all events for count -1) and copies the events
  at stride 16 (`dwOfs`, `dwData`), honouring DIGDD_PEEK. Test
  `the_mouse_of_directinput_reports_its_movements`. The script
  `tools/bench/tutorial-sem1.txt` (timeout 120 s) now navigates with the
  right button (`drag 320 240 450 240 right 8` and back), clicks the
  arrow of message 7 at (149, 445), the Buildings house tab at (26, 163),
  the Resource Buildings category at (22, 199) and the woodcutter's hut at
  (38, 234), drags west and north to the forest (waiting 3 s for the
  camera glide) and clicks the green dot at (456, 260) north of the
  forest. The clean bench `tutorial-sem1` of 19 December in
  `target/bench/data-bunny` (`target/bench/data/build` untouched) ends
  `status: completed`, `reason: script complete`,
  `last_address: 0x0062293A`, 233 frames, 64.20 s, 69223 syscalls, exit
  0. Screenshots (hash = SHA-256 first 12 hex): `last.png`
  `1502C578D154` (message 1), `f1.png` `6060E40F7582` (message 2,
  arrow (149, 445)), `msg3.png` `74A788EB6030` (arrow (149, 409)),
  `msg4.png` `CA65326B1AA8` (arrow (149, 427)), `msg5.png`
  `2CED3B74901E` (arrow (149, 445)), `msg6.png` `4010C7E0F621` (no
  arrow), `rmb1.png` `9875C662D1C8` (view away from the HQ),
  `rmb2.png` `8A2338DE7A98` (back at the HQ, message 7 with arrow at
  (149, 445)), `msg8.png` `A8587F611B36` (message 8), `msg9.png`
  `63AF99198294` (message 9, categories), `msg10.png`
  `205413C89636` (message 10, building list), `msg11.png`
  `12C5A2F72831` (message 11, dots), `west.png` `957F2CCFCF56`
  (forest), `north.png` `26AF3D29BFD0` (green dots north of the
  forest), `placed.png` `A6F8F9CD76BF` (hut placed) and `msg12.png`
  `EF1D8A4DC8E2` (same as `stop.png`: message 12 "Watch how the
  diggers come first..."). Message 13 is not reached: the probe
  `target/bench/out/tutorial-probe-next19` waits up to 200 s after the
  click (261.80 s, 1391 frames, exit 0) and still shows message 12 with
  the hut under construction (`r180`, `r200`). Tests: 12 launcher, 15
  recompiler, 119 runtime unit and one integration (147).
- The bench script `tools/bench/tutorial-sem1.txt` goes through the
  tutorial messages: it sends `key F1` after the second message and
  clicks the arrow to advance through the messages 3 to 6, recalculating the arrow centre
  from each screenshot. The white arrow circle is at x 137..161 and its
  centre moves with the height of the message box: (149, 427) in
  `last.png`, (149, 445) in `f1.png` (message 2), (149, 409) in
  `msg3.png`, (149, 427) in `msg4.png`, (149, 445) in `msg5.png`;
  `msg6.png` has no arrow. The clean bench `tutorial-sem1` of 19
  December in `target/bench/data-bunny` (`target/bench/data/build`
  untouched) ends `status: completed`, `reason: script complete`,
  `last_address: 0x004A8BD0`, 134 frames, 39.85 s, 52747 syscalls,
  exit 0. The screenshots show the messages advancing: `msg3.png`
  ("And please, don't press any buttons until asked.", hash
  `C3C91BB7C487`), `msg4.png` ("Clicking on the computer symbol in
  the bottom left corner allows you to leave or restart the tutorial at
  any time.", `80EC9F58048B`), `msg5.png` ("What you see here is a
  typical startup situation...", `BA774529DBC2`) and `msg6.png`
  ("Now, hold down the right mouse button (RMB)...", `5BF0CAC76741`,
  same as `stop.png`), where the arrow is gone and the tutorial asks
  for the RMB navigation. `f1.png` (hash `8D9B0C518307`) is still
  message 2 at 640x480: F1 is delivered (RECOMP_TRACE:
  `wndproc 0x0100 hwnd 0x00010000 wparam 0x00000070 lparam 0x00000001 t1`
  and the same on 0x00010001), the window procedure routes it through
  the switch entry for 0x0100 at 0x0045C894 to `[vtable+0x2C] =
  0x0045B370`, which queues event class 1 with key code 0x70 through
  `0x004309C0`; the dispatcher `0x004158D0` sends class 0x01 to
  widget slot +0x44 = `0x0049A430` -> `0x00494210`, which only acts on
  key code 0x12 or view state 10 and otherwise calls `0x00415C80`
  (returns 0); no GetAsyncKeyState/GetKeyState/GetKeyboardState/
  MapVirtualKey/SendInput import is called, and the DirectInput device
  has the mouse data format at `0x0062EF60` (data size 16, 7 objects).
  The requested resolution is already 640x480 and the tutorial advances
  on the arrow click, not on F1; no runtime code changed. Tests: 12
  launcher, 15 recompiler, 118 runtime unit and one integration (146).
- The official bench script `tools/bench/tutorial-sem1.txt` now waits
  60 s and clicks the arrow of the first tutorial message. The clean
  bench `tutorial-sem1` of 19 December in `target/bench/data-bunny`
  (`target/bench/data/build` untouched) ends `status: completed`,
  `reason: script complete`, `last_address: 0x0062293A`, 71 frames,
  34.69 s, 44419 syscalls, exit 0. `last.png` is the 640x480 Tutorial
  map with the first message ("Greetings chosen! Welcome to The Settlers
  III boot camp. Please click on the arrow button to continue.", hash
  `A31735494774`); the arrow button is the white circle at x 137..161,
  y 415..439, centre (149, 427). After the click `next.png` (100 ms) is
  still the first message, `next2.png` (600 ms) and `next3.png`
  (2.6 s) are the next message ("To help you on your mission, follow the
  upcoming instructions carefully. Please press F1 to switch the screen
  resolution to 640x480 for greater detail.", hashes
  `0052E1A2FAED` and `B9DDF4515B4C`), so the arrow click advances the
  Tutorial. The timeout was raised from 22 s to 60 s (the script takes
  34.69 s; the 22 s timeout cut during the map load, item 53); no
  runtime code changed. Tests: 12 launcher, 15 recompiler, 118 runtime
  unit and one integration (146).
- After the Tutorial click the game loads and shows the Tutorial map;
  the 22 s timeout of the bench cuts while the map is still being built,
  not on a runtime block. The clean bench `tutorial-sem1` of 19 December
  ends `status: completed`, `reason: timeout after 22s`,
  `last_address: 0x005192CD`, 7 frames, 22.02 s, exit 0, and its last
  frame is the 640x480 loading screen (hash `59D296C56014`). The loading
  screen phases come from `0x0042CB60` (`PostMessageA(hwnd 0x00010000,
  0x802, wparam, 0)` at `0x0042CD4E`) and `0x0042E430` (`0x803` at
  `0x0042EF51`), and the loader threads keep running: the file helpers
  `0x00619610` (`CreateFileA`), `0x0061A080` (`GetFileSize`) and
  `0x0061A520` (`CreateFileMappingA`) open the files (142
  `CreateFileA`, 142 `GetFileSize`, 141 `CreateFileMappingA` in the
  run), the event helpers `0x0042CF80` (`SetEvent` at `0x0042CFAD`)
  and `0x0060C060` (`WaitForSingleObject` at `0x0060C090`) cycle
  the events `0x910A`..`0x9112`, and t1 waits in `GetMessageA`
  (`0x0060D77B`, `0x0060D740`). The last address of the 22 s runs
  falls in map work: `0x005192CD` in `0x00519270` (updates a byte in
  the tile table, callers `0x005166D0`, `0x00519440`, `0x00519540`),
  `0x005165E8` in `0x00516530` (fills the 0xD05-entry table at
  `[this+0x110A59C]`, caller `0x004FC990`) and `0x0054C969` in
  `0x0054C940` (looks up a colour in the 256-entry table, caller
  `0x0054BEC0`); no import is missing and nothing waits for a runtime
  answer. A probe copy of the script with only `timeout 60s`
  (`target/bench/tutorial-sem1-60s.txt`, not committed) runs
  `status: completed`, `reason: script complete`, 48 frames, 31.71 s,
  exit 0, and `last.png`/`stop.png` are the 640x480 Tutorial map (hash
  `5466DABF03D8`); a probe with screenshots every 2 s after the loading
  screen (`target/bench/tutorial-sem1-maptime.txt`) shows the loading
  screen in `e1` (`59D296C56014`) and the map in `e2`
  (`9266F61AC3F9`). The script needs about 32 s to complete (screenshots
  take about 1.5 s each), so a timeout of at least about 35 s is needed
  (60 s proven); `tools/bench/tutorial-sem1.txt` is left at 22 s and no
  runtime code changed. Tests: 12 launcher, 15 recompiler, 118 runtime
  unit and one integration (146).
- The view leaves state 10 on `MM_MCINOTIFY` (`0x03B9`) from the
  `play ... notify` command of `_inmm.dll!mciSendStringA`, and the
  runtime now sends it. The game calls
  `mciSendStringA("play test window notify", ..., hwnd 0x00010000)` at
  `0x00498C74`; the window procedure of `0x00010000` is `0x00610040`
  (registered at `0x0060FF44`, window created at `0x0060FF8A`), which
  calls `[vtable+0xC] = 0x0045C820` then `[vtable+0x78] = 0x0045C860`;
  the message switch matches `0x03B9` through `0x0045CC06`
  (`sub edx,0x205`), `0x0045CC0E` (`dec edx`) and `0x0045CC11`
  (`sub edx,0x1B3`) and at `0x0045CC1D` calls
  `[vtable+0x6C] = 0x0045C350`. That builds a 5-dword event whose first
  byte is `0x20` and whose byte 2 is the low byte of wParam, and queues
  it with `0x004309C0` (`[this+0xC]`, event, 5, `[this+0x25]`).
  Event class `0x20` goes through the table at `0x00415A54` to index 8
  (`0x004159FF`), calls widget slot `+0x50` of vtable `0x006583D8`
  (`0x0049A440` -> `0x004941C0`), which checks the state at
  `[eax-0x4C] == 0x0A` and calls `0x00497C40`; `0x00497C40` calls
  `0x00494550([view+0x108] = 0)`, whose case 0 creates the main menu
  (`0x00474010`, state 0). The return code of `mciSendStringA` is not
  the awaited signal: `0x00493E6E` (`test bx,bx; je`) takes the error
  path `0x00493E79 call 0x00497C40` and builds the message
  `%s (Error code %i)` (`0x0069F674`, resource `0x900DA`,
  `0x00496D50`) when the play call fails; 0 keeps the view waiting in
  state 10. `crates/s3-runtime/src/win32.rs` handles
  `_inmm.dll!mciSendStringA` now (it is no longer in `ANSWERS`): for a
  `play` command with `notify` and a callback window it queues
  `MM_MCINOTIFY` (`0x03B9`) with wParam `MCI_NOTIFY_SUCCESSFUL` (1)
  and lParam 0 to that window, and returns 0; the AVI is not played, the
  notification is sent at once (the original plays
  `S3\ADD\001\01_00_00.dat` through AVIVideo). New test
  `mci_play_notify_tells_the_window_that_the_movie_is_over`. The clean
  bench `tutorial-sem1` of 19 December in `target/bench/data-bunny`
  (rebuilt from scratch, shared `target/bench/data/build` untouched)
  now reaches the menu and the Tutorial: `status: completed`,
  `reason: timeout after 22s`, `last_address: 0x005192CD`, 7 frames,
  22.02 s, 31400 syscalls, exit 0; `a.png` 800x600 is the menu (hash
  `95EDE7C7BF4C`), `c.png`, `d.png` and `stop.png` are the 640x480
  loading screen (hash `59D296C56014`) after the Tutorial click;
  `menu.png` (taken before the menu frame) and `b.png` are black. A
  trace run in `target/bench/out/tutorial-sem1-mci-trace` shows
  `wndproc 0x03B9 hwnd 0x00010000 wparam 0x00000001 lparam 0x00000000 t1`
  after the four `wsprintfA` and the four `mciSendStringA` calls, then
  `wndproc 0x0804` and the menu screenshots; its last address is
  `0x005165E8`, the loading-screen wait. Tests: 12 launcher, 15
  recompiler, 118 runtime unit and one integration (146).
- The 0x1F that stopped the MCI player is the capacity field of the
  `std::string` of the alias `"test"`, read in place of the text
  pointer because the runtime popped the arguments of `wsprintfA`. The
  MCI player `0x004988D0` builds the alias string from `0x0069F820`
  (`0x0049890C`..`0x00498945`): the watch on `0x3F4F2578` shows the
  last write `0x1F` at `0x00401E9D` in `0x00401D60`, copying the
  source object `0x3F4F2598` `{+4=0x3FE1D601 = "test", +8=4,
  +0xC=0x1F}` to the destination `0x3F4F256C` (probe `PROBE 4989E1
  sp=3F4F254C s2c=0000001F s28=00000004 s24=3FE1D601`). After the
  first `wsprintfA` (`call edi` at `0x004989DF`) the code reads the
  text pointer with `8B 44 24 2C` at `0x004989E1` and cleans the five
  arguments with `add esp,0x14` at `0x004989E5`; `wsprintfA` is
  `cdecl`, so the caller cleans: the same follows at `0x00498A09`
  (`add esp,0x10`), `0x00498A29` and `0x00498A45` (`add esp,0xC`),
  and the error report cleans its four `wsprintfA` arguments pushed at
  `0x0061BB73`..`0x0061BB80` with `add esp,0x1C` at `0x0061BB99`.
  The runtime popped two arguments as it does for the other imports,
  leaving ESP eight bytes high: `[esp+0x2C]` read `0x1F` (the field
  at `0x3F4F2578`) instead of `0x3FE1D601` (the field at `0x3F4F2570`,
  what the same load reads with the right stack at `0x3F4F2544`).
  `crates/s3-runtime/src/win32.rs` now leaves the arguments of the
  `cdecl` imports (`user32.dll` `wsprintfA` and `wvsprintfA`) to the
  caller; the new test `wsprintf_leaves_its_arguments_to_the_caller`
  checks it. This corrects the convention stated in item 9 of the
  roadmap.
- The volume check and the MCI branch of the view state 13 are the
  original game's behaviour without a CD drive: the GOG executable has
  `cmp eax,5` followed by `0F 85 00 00 00 00` at `0x00413843`, a jump
  to the next instruction, so `GetDriveTypeA` does not decide; the game
  folder of the GOG install has `S3CD1.DAT` (1 byte), `S3CD2.DAT`
  (1), `S3GOLD1.DAT`, `S3GOLD2.DAT`, `S3MCD1.DAT` and `S3QOTA1.DAT`,
  so the scan `0x004137E0` of `0x004131D0` finds `.\S3CD1.DAT` with
  `GetFileAttributesA` (`0x0061F874`, in the trace) and the check
  `0x00497020(0)` called at `0x00493C51` returns 1 (probe `PROBE
  493C56 t3 eax=00000001`; the previous pass said the check failed). The
  tick goes to `0x00493C90`, calls `0x00497040` (trace:
  `.\S3GOLD1.DAT`), compares the answer with the global string at
  `0x007A7868` through `0x0040A140`, gets a different answer
  (`setne bl`, probe `PROBE 493D3B ebx=1`) and falls to `0x00493D46`:
  `[view+0x104]=10`, `[view+0x108]=0` and the MCI player `0x004988D0`
  on `01_00_00.dat` (`0x0069F688`). The player now sends all four
  `wsprintfA` texts and the four `_inmm.dll!mciSendStringA` commands
  (trace: `open AVIVideo!%s alias %s`, `status %s window handle`,
  `window %s handle %u`, `play %s window notify` with the window
  handle `0x00010000`). The clean bench `tutorial-sem1` of 19 December
  in `target/bench/data-bunny` (rebuilt from scratch, shared
  `target/bench/data/build` untouched) no longer stops at 0x1F:
  `status: completed`, `reason: timeout after 22s`, `last_address:
  0x004631C9`, 1 frame, 22.03 s, 28013 syscalls, exit 0, `stop.png`
  800x600 black. The view stays in state 10: the runtime's
  `mciSendStringA` answers 0 without playing the movie or sending
  `MM_MCINOTIFY`, and state 10 skips `0x00497E50` at `0x00494177` (no
  new frame is presented) so the script's `wait 2f` never sends the
  click. State 10 is left when the MCI call fails (`test bx,bx; je` at
  `0x00493E6E` -> `call 0x00497C40` at `0x00493E79`) or through the
  view's event method `0x004941C0` (`cmp [eax-0x4C],0xA` -> `lea
  ecx,[eax-0x150]; call 0x00497C40`); `0x00497C40` calls
  `0x00494550([view+0x108]=0)`, whose case 0 creates the main menu
  (`0x00474010`, state 0). That is the path to the Tutorial without CD:
  the marker files satisfy the volume check, the intro movie finishes or
  is skipped, the main menu is built and the Tutorial command 0x17
  reaches `0x00494990`. That MCI stub is the next block. Tests: 12
  launcher, 15 recompiler, 117 runtime unit and one integration (145).
- The 0 return after a successful DirectPlay Receive is isolated: in
  `0x005BD490` the COM Receive (`0x005C1380`, slot 25) succeeds (HRESULT 0 at
  `0x005C13AD`) and writes the sender id 0 (`DPID_SYSMSG`) into the reused
  argument slot, so the test at `0x005BD4CD` (`8B 44 24 2C` `test eax, eax`)
  sends the message down the system branch `0x005BD4D5` ->
  `0x005BCDC0(H, data, size)` (H = `[CDirectPlay+4]`), which handles the
  DPSYS_CREATEPLAYERORGROUP type 3 that the runtime's CreatePlayer posted:
  the player `{1, 0}` is already in the `H+0x10` list (count 1, lookup
  `[vt+0xc] = 0x005BDD60` returns 1), so `OnPlayerCreated` (`[vt+0x0c]`) is
  skipped, and `0x005BD4E1` (`32 C0` = `xor al, al`) returns 0. Probes:
  `PROBE 5BD4C2 al=01 from_slot=00000000`, `PROBE 5BD4D5`, `PROBE 5BCEDA`,
  `PROBE 5BCF02 count24=00000001`, `PROBE 5BCF2D eax=00000001`,
  `PROBE 5BD03D`, `PROBE 5BD4E1`, `PROBE 470E59 al=00`, `PROBE 471479 ret=0`.
  The original with DirectPlay present but standalone never needs that path:
  `0x005C0AA8` calls the lobby GetConnectionSettings; a real DirectPlay
  answers DPERR_NOTLOBBIED (`0x8877042E`) there, the runtime's `0x005BB890`
  throws (`__CxxThrowException`, exception `0xE06D7363` raised at
  `0x0061F05B`), the handler `0x006464C0` of the `FUN_005BB630` frame takes
  it, and the game compares the HRESULT at `0x005BB730` (`cmp eax,
  0x8877042E`) and clears `[netObj+0x4d]` at `0x005BB746` (`C6 40 4D 00`).
  The local runtime answered S_OK and fabricated the session, keeping
  `[netObj+0x4d] = 1`; it now returns DPERR_NOTLOBBIED
  (`crates/s3-runtime/src/dplay.rs`) with the regression test updated, so the
  view is built with byte argument 0 (`FUN_00492F50`: state 13 instead of 3)
  and the state init `0x004932E0` maps 13 to 0 (`0x00493579`) when
  `[app+0x60] & 1 == 0`, the state whose handler `0x00494990` accepts the
  tutorial command `0x17`. The clean bench `tutorial-sem1` of 19 December
  (`target/bench/data-bunny`, rebuilt from scratch, shared
  `target/bench/data/build` untouched) no longer starts in state 3; it stops
  at the next block: `status: stopped-by-runtime`, `reason: guest access out
  of range at 0x0000001F`, `last_address: 0x70000093` (the wsprintfA
  trampoline), 1 frame, 0.50 s, exit 2. With RECOMP_TRACE the path is the
  view tick `0x00493880` state 13 branch: the volume check `0x00497020`
  (`0x004131D0`) calls `GetDriveTypeA` (`0x00413840`) and `GetFileAttributesA`
  of `.\S3CD1.DAT` and `.\S3GOLD1.DAT`, fails, `0x00493D46` sets state 10
  and calls the MCI player `0x004988D0`, which builds
  `open AVIVideo!%s alias %s` (`0x004989C5`, format `0x0069F804`) and then
  `window %s handle %u` (`0x004989F1`, format `0x0069F7F0`) with the `%s`
  argument 0x1F; the wsprintfA stub reads 0x1F as a string pointer and the
  runtime stops. That volume check and MCI path are the next blocker.
  Tests: 12 launcher, 15 recompiler, 116 runtime unit and one integration
  (144).
- The condition that skips `0x00494990` with view state 3 is isolated (the
  claim that state 3 was legitimate is corrected by the newest entry):
  `0x00494260` switches on the state at `[view+0x104]` through the table at
  `0x004944F4`; entry 3 calls
  `0x00494394` -> view vtable `+0x54 = 0x004955B0`, which accepts only the
  command values 1, 10 and 13 and returns 0 for `0x17` (`xor al, al` at
  `0x004955EC`); entry 0 calls `0x004942D6` -> vtable `+0x38 = 0x00494990`
  (case `0x17`). State 3 is set in `FUN_00492F50` when its byte argument is
  not zero; that byte is `FUN_005BB800` = `[netObj+0x4d]` = 1, written by
  `FUN_005BB630` at `0x005BB720`; the net object exists only when
  `app+0xb2 = FUN_004120E0()` = `([0x7A7AF0+0x34] != 0) = 4`, which
  `FUN_00411540` stores from `0x00601270` after `0x005C07F0` called
  `CoCreateInstance` on CLSID DirectPlay and IID DirectPlay4A with HRESULT 0.
  The runtime answers DirectPlay with its own object by design; the newest
  entry shows that the lobby answer, not the presence of DirectPlay, is what
  kept `[netObj+0x4d]` at 1 and the view in state 3. The clean bench
  `tutorial-sem1` of
  19 December (`target/bench/data-bunny`, rebuilt from scratch, shared
  `target/bench/data/build` untouched) ends `status: completed`,
  `last_address 0x004631C9`, 4 frames, 17.18 s, 28456 syscalls, exit 0; all
  screenshots 800x600 with the menu hash `95EDE7C7BF4C`. Probes in the copy
  (not committed) show the net loop `0x0045F4C0` runs 63 times and
  `0x00470E10` once: it calls `0x005BD490` -> `0x005C1380` (COM Receive slot
  25) with size `0x400`, gets HRESULT 0, yet `0x005BD490` returns 0 and
  `0x00470E10` returns 0; DirectPlay Send (`0x005C13F0`) is never called and
  the state object at `[ebp+0xF0]+8` never becomes 6. No runtime or
  recompiler change was made. Tests: 12 launcher, 15 recompiler, 116 runtime
  unit and one integration (144).
- The tutorial click still returns to the menu; the clean bench `tutorial-sem1`
  of 19 December (`target/bench/data-bunny`, rebuilt from scratch) ends
  `status: completed`, `last_address 0x004631C9`, 4 frames, 17.20 s, exit 0,
  all screenshots 800x600 with the menu hash `95EDE7C7BF4C`. Temporary probes
  in the generated copy (not committed) show the handler `0x004753C0` runs
  and posts event `0x17` (`0x00416140` -> `0x00417FA0`), the pump and
  dispatcher run (`0x00417E70`, `0x00415850`, `0x00417F60`, `0x00417130`),
  but `0x00494990` — the view method whose case `0x17` does the data volume
  check and moves the view state to 4 — is never called; the view state
  `[ebp+0x104]` stays 3 (set in `0x00492F50`). With that state temporarily
  set to 0, `0x00494990` runs with `0x17`, the volume check runs once without
  looping (`GetDriveTypeA` at `0x00413840`, `GetFileAttributesA` of
  `S3GOLD1.DAT`), the view state becomes 4, `PostThreadMessageA(1, 2049, 1, 0)`
  is posted, `PostMessageA(0x803)` follows and the 640x480 loading screen
  appears (6 frames, timeout 22 s). The gate `0x004940CE` stays at state 4 in
  both runs (36 hits clean, 23 hits probe, never 6), so it is not the
  tutorial-start blocker; the net loop `0x0045F4C0` calls `0x00470E10` once.
  No runtime or recompiler change was committed. Tests: 12 launcher, 15
  recompiler, 116 runtime unit and one integration (144).
- `CoInitializeEx` is now a name the translated game gives to
  `GetProcAddress`. `crates/s3-recomp/src/codegen.rs` makes a trampoline
  (`dyn_co_initialize_ex`) that calls
  `s3_runtime::win32::call_import(cpu, "ole32.dll", "CoInitializeEx")` and
  registers the symbol; the new test
  `co_initialize_ex_has_a_trampoline_and_a_symbol_of_its_own` checks the
  trampoline and that the address differs from `DirectInputCreateA`. In
  the bench `tutorial-sem1` of 18 December (`tools/bench/tutorial-sem1.txt`,
  fresh data folder `target/bench/data-bunny`) the game asks for the name
  at `0x005B8F72` and `0x005B639E` and calls the answer with `(0, 0)`:
  `ole32.dll!CoInitializeEx [0, 0]` at `0x005B8F7A` (t1) and at
  `0x005B63A8` (t2, t3), in place of the `CoInitialize` fallback of the
  earlier trace. The same build translates the `jcxz` at `0x005C3E27` and
  `0x005C3E2F` as branches and the translated block `bb_005C3E1C` has no
  call to `s3_runtime::unsupported`: the run no longer stops with
  `unsupported instruction at 0x005C3E27` and reaches `status: completed`,
  `last_address 0x004631C9`, 4 frames, 17.77 s, exit 0. The screenshots
  show the menu again after the click (`b.png` to `stop.png` have the menu
  hash), so the tutorial terrain is still not drawn. Tests: 12 launcher,
  15 recompiler, 116 runtime unit and one integration (144).
- The native Windows tutorial now presents the map and its units. InterlockedExchange
  pops two arguments, not three; a regression test checks that the saved caller word
  remains on the stack. The original stop at 0x00000001 no longer occurs.
- The system subset of FormatMessageA supplies the ANSI message buffer for the
  observed message IDs 0 and 2, and returns errors for unsupported requests.
  This gets past the null message read at 0x006136A3; the tutorial still stops
  later in C++ exception handling at 0x00623C68.
- DirectDraw BltFast now places each tile at its destination coordinates and
  bounds the copy to both surfaces. A Windows bench replay showed eight frames:
  the map replaced the stale intro artwork on the right, but the terrain still
  had scanline artifacts. The tutorial is not yet playable. Runtime and
  recompiler suites: 119 tests passed.

- `CoInitializeEx` is in the tables of `crates/s3-runtime/src/win32.rs`:
  the call takes two arguments and answers 0 (`S_OK`), the way
  `CoInitialize` does with one. The game asks for it at run time and
  not with the import table: `0x005B6392` and `0x005B8F66` call
  `GetProcAddress(ole32, "CoInitializeEx")`, call the address with
  `(0, 0)` when it is there and `ole32!CoInitialize(0)` when it is
  not (`FUN_005b6160` and `FUN_005b8d40`); the answer is not looked
  at, and the game only counts the call at `+0x40` of its object
  (`iCoInitOpen`). In the trace of `tutorial-sem1` the runtime answers
  zero at lines 22424, 22645 and 23075, and the game takes
  `CoInitialize` at 22425, 22646 and 23076. The name is not given to
  `GetProcAddress` yet: the trampoline of a name asked at run time is
  made by the translator, as it was for `DirectSoundCreate`. The
  runtime has 99 unit tests and one integration test; the new one is
  `co_initialize_ex_takes_two_arguments_and_answers_ok`.
- The mutex and the semaphore of the game have their own handles and
  their own rules. The shim of `crates/s3-runtime/src/win32.rs` gave one
  number (`0x9000`) to both `CreateMutexA` and `CreateSemaphoreA` and
  `WaitForSingleObject` did not know it: the wait answered `0x102` (the
  timeout) and `0x0060C060` took the timeout as an error
  (`0x00610BA0(0x6E)`), so the game threw and called `ExitProcess`.
  In `crates/s3-runtime/src/threads.rs` a wait now takes what it waits
  for: an event loses its signal, a semaphore loses one place of its
  count, a mutex passes to the thread that waits (recursively, with a
  depth). `CreateSemaphoreA` keeps `lInitialCount` and
  `lMaximumCount`; `ReleaseSemaphore` puts the places back, writes the
  count it had in `lpPreviousCount` and wakes the thread that waits;
  `CreateMutexA` makes the caller the owner when `bInitialOwner` is
  set, and `ReleaseMutex` frees the mutex only for that owner. A wait
  that finds nothing to take gives its turn and answers `0x102` when
  the time is over. Both calls are in the tables of the imports. The
  runtime has 98 unit tests and one integration test; the new ones are
  `a_mutex_and_a_semaphore_have_a_handle_each`,
  `a_wait_on_a_mutex_answers_at_once`,
  `a_semaphore_with_no_place_makes_the_wait_stop`,
  `a_release_gives_the_place_of_the_semaphore_and_wakes` and
  `the_game_can_release_its_mutex`.
  In the bench (`tutorial-sem1`) the click on Tutorial no longer ends
  with `ExitProcess`: the game creates the semaphore with count zero
  (`CreateSemaphoreA [0, 0, 1, 0]` at line 27905), `t6` asks for it
  with `WaitForSingleObject(0x910F, 300000)` at line 28323 and stays
  waiting until the end of the run, and no `ReleaseSemaphore` is called
  in the whole trace. The thread of the picture (`t5`) goes on: the
  game makes a new primary surface of 640x480 at line 28408 and
  `c.png` is 640x480 and black (first 12 hex digits of the sha256
  `26E09E018F28`), while `menu.png`, `b.png` and `stop.png` are
  still the menu (`95EDE7C7BF4C`) and `a.png` is `70414675C4BF`. The
  run stops after 5.58 s on a new block: `unsupported instruction at
  0x005C3E27`, last address `0x005C3E1C`, `t5`. The bytes there are
  `67 E3 02` and Capstone reads them as `jcxz 0x005C3E2C` (and
  `67 E3 22` as `jcxz` at `0x005C3E54`); in that run
  `crates/s3-recomp/src/codegen.rs` had the arm for `jecxz` only, so
  the translated block `bb_005C3E1C` called
  `s3_runtime::unsupported` (`part_11/src/lib.rs:68902` in the build
  of the bench). The function is the copy of the game `0x005C3D60`,
  called for the new surface. At 10:35 the recompiler of the working
  tree learned `jcxz` next to `jecxz` (`crates/s3-recomp/src/codegen.rs`,
  `crates/s3-recomp/src/analyze.rs`) and at 10:36 `part_11` was made
  again without that call; no run after this change was made here, so
  the bench above holds for what it showed.
  The older block `0x005FAAB5` (the table of the texts
  `[0x007A8010]` zero) is no longer reached.
  The recompiler learned `loop` the same way: `crates/s3-recomp/src/analyze.rs`
  lists `loop`, `loope` and `loopne` with the jumps, so the target of a
  `loop` is a block of its own (the test
  `the_loop_goes_back_to_a_block_of_its_own`; 14 tests in `s3-recomp`).
  At `0x005C3E52` a `loop` goes back to `0x005C3E40` (`fild qword [esi]`),
  and the block `bb_005C3E40` did not exist (`unsupported instruction at
  0x005C3E40` in the run `tutorial-watch18`).
  The heap of the guest has a larger cap and the guest more memory: in
  `crates/s3-runtime/src/lib.rs` the cap of the heap is `0x4000_0000`, and
  `crates/s3-launcher/src/setup.rs` (`MAIN_SRC`) gives the processor a
  memory up to `0x7F80_0000`, below the sentinels the runtime keeps at
  `0x7FFF_xxxx` (`YIELD` `0x7FFF_FF01`, `THREAD_BACK` `0x7FFF_FE00`, `BACK`
  `0x7FFF_FF00`, the symbols of the surfaces at `0x7FFF_0010`). The old top
  left the heap 258 MB and the game ran out of it while it mapped the 92
  files of `GFX` (233 MB): `MapViewOfFile asks 11927271 bytes, room left
  6547352` in `tutorial-watch19`.
  In the bench `tutorial-watch20` the click on Tutorial goes on, with a
  change in the working build only (`bb_004930EE` in
  `part_04/src/lib.rs` stores 0 instead of 3 at `[esi+260]`, the state of
  the view; the translation does not have it): `t5` maps the files of
  `GFX`, makes the surface of 640x480, draws and presents the picture of
  loading (640x480, the helmets; sha256 starting with `59D296C56014`), and
  is found in `0x0054C940` at the end of the 22 s. `0x0054C940` is the
  linear search of the palette of the software renderer
  (`bb_0054C2xx` in `part_08`); the last blocks are `bb_0054C969` and
  `bb_0054C970`.
  In `tutorial-watch21` (without trace, 11.13 s) and `tutorial-watch22`
  (trace, 13.15 s) the run ends earlier and in another way: `t5` raises
  the C++ exception `0xE06D7363` at `0x0061F05B` and the runtime walks
  the chain of the handlers of the main thread `t1` (`frame 0x3FDF5CCC`,
  on the stack of `t1`), not the one of `t5`, because `seh.rs` read the
  head of the chain from `cpu.mem.tib()` (the block of the thread given by
  `Memory::new`) and not from `cpu.tib`, the block of the thread that
  runs, where the game writes `fs:[0]`. The handlers `0x00652637`,
  `0x0062F2D0` and `0x006527AA` do not take it as theirs, and the game
  calls `MessageBoxA(0, 0x3FE1FBD1, 0x7A43DC, 0x1010)` at `0x0060F26C`
  and `ExitProcess(0xFFFFFFFF)` at `0x0061F14C`. `seh::raise` and
  `seh::unwind` now read and write the chain in `cpu.tib()`; the runtime
  has 100 tests and the new one is
  `the_chain_of_the_handlers_is_the_one_of_the_thread_that_raises`.
  In the bench `tutorial-watch23`, with that fix, the exception of `t5`
  finds its own chain (`frame 0x3F2F1EB4` handler `0x00652CAA`, `frame
  0x3F2F1F08` handler `0x00652397`, `frame 0x3F2F1F34` handler
  `0x00633060`, which calls `RtlUnwind` and answers 0): the game goes on,
  `t5` waits for the event `0x910E`, `t6` reads the file 48 and allocates,
  and the run stops at 22.30 s with `unsupported instruction at
  0x00000001` (the same stop at 26.77 s without trace in
  `tutorial-watch24`, same stack and same history). The history ends with
  `0x0061E75B`, the end of the CRT lock `0x0061E6E3` after
  `EnterCriticalSection(0x007E9328)`: the block enters with `esp`
  `0x3F1F0448`, pops `edi`, `esi` and `ebx`, and the `ret` yields the
  value `1` (then `esp` is `0x3F1F0458`). The words at `0x3F1F0458` are
  `0x3FE20E30, 0x0, 0x3F1F0C18, 0x00643F98, 0xFFFFFFFF, 0x00555295`, not
  a chain of returns. The cause is not known yet.
- The threads of the game take their turn like the threads of Windows.
  A thread that keeps calling the system and never waits gives the
  processor to the others after `SLICE` (256) calls
  (`crates/s3-runtime/src/win32.rs`); a thread that holds a critical
  section, or one the runtime called a procedure of the game for, keeps
  its turn (`Cpu::held`, `Cpu::slice`), and so does a thread whose
  handler has just taken an exception: the dispatcher has already sent
  it where the context says (`cpu.redirect`). The runtime has 93 tests;
  the new ones are
  `a_message_to_a_thread_carries_the_message_and_its_details`,
  `a_thread_that_never_waits_gives_its_turn_after_a_slice` and
  `a_thread_sent_elsewhere_does_not_give_its_turn`. Without the rule the
  thread of the view (`t3`) kept the processor in the loop of
  `0x004940CE` until the end of the run and the thread of the messages
  (`t1`) and the one of the network (`t2`) never ran again after the
  click.
  In the bench the click on Tutorial now goes on: the message `0x801`
  that the wrapper `0x0060F480` posts to the thread 1 wakes `t1`, the
  two threads of the menu end (`t2` with `CoUninitialize`, `t3`
  after `PostMessageA(0x00010000, 0x803, 0, 0)`) and the main thread
  opens the window `0x00010000` and makes three threads more (`t4`,
  `t5`, `t6`). There the run stops on the handle of a semaphore:
  `CreateMutexA` (`0x0060CA6C`) and `CreateSemaphoreA`
  (`0x0060C7E1`) both answer the same number `0x9000`, the runtime
  does not know it and `WaitForSingleObject(0x9000, 300000)` answers
  `0x102`; `0x0060C060` with its second argument set takes the
  timeout as an error and throws (`0x00610BA0`, code `0x6E`), no
  handler takes the exception and the C library shows `MessageBoxA`
  and calls `ExitProcess(0xFFFFFFFF)`. The state stays 4, the game
  sends no message (`Send` is never called) and the screen is still the
  menu.
- The loop of the network of the game hears its player. The shim of
  DirectPlay keeps the messages of a session with one player
  (`crates/s3-runtime/src/dplay.rs`): `CreatePlayer` (slot 6) writes the
  number 1 and puts in the queue the system message
  `DPSYS_CREATEPLAYERORGROUP` (32 bytes, `dwPlayerType` 1, `dpId` 1, the
  name `Player`), `Send` (slot 26) copies the message the game sends at
  the end of the queue, `GetMessageCount` (slot 17) writes the length of
  the queue and `Receive` (slot 25) takes the first message: it writes
  its bytes and its size where the wrapper `0x005C1380` passes them
  (`args[4]` and `args[5]`), the one who sent it (`args[1]`, zero for
  the messages that DirectPlay makes) and the player it goes to
  (`args[2]`). There is nobody else in the session, so the messages the
  game sends come back to it. The runtime has 90 tests; the three new
  ones are `the_player_the_game_creates_comes_back_in_a_system_message`,
  `a_message_the_game_sends_waits_in_the_order_it_was_sent` and
  `a_message_bigger_than_the_place_of_the_game_waits`.
  In the bench the loop of the network of the game (`0x0045F4C0`) takes
  the system message of the player once, at the start and before any
  click: `GetMessageCount` (slot 17), then `Receive` (slot 25) at line
  22802 of the trace of `tutorial-slice1`, then the wrapper `0x005BD490`
  takes the road of the system messages (the slot of the sender is
  zero) and hands the message to the dispatcher `0x005BCDC0`. The
  handler of Tutorial (`0x004753C0`) enters later, at line 25703, and
  no other `Receive` follows: after the click the net loop keeps
  asking `GetMessageCount` with the session off. The game still does not
  send its Slotinfos: `0x00470E10` returns 0 and the tick of the game
  view (`0x004940CE`) stays at the state 4. The picture of the bench is still the menu: in
  the run `tutorial-mark12` of 17 December the first 12 hex digits of
  the sha256 of `menu.png`, `b.png`, `c.png`, `d.png`, `last.png` and
  `stop.png` are `95EDE7C7BF4C`, and `a.png`, 100ms after the click,
  is `70414675C4BF` and shows the same menu.
- The check of the data volume (`0x004131D0`, `0x004137E0`) does not
  depend on the type of the drive: at `0x00413840` the game compares
  the answer of `GetDriveTypeA` with 5 and the jump is `jne +0`, a jump
  to the next instruction, so the 3 of the shim is never compared. The
  loop of `0x004137E0` walks the letters from `.` to `Z`, builds a path
  and asks for its attributes with `GetFileAttributesA`; the files are
  in the folder of the game (`S3CD1.DAT` 1 byte, `S3GOLD1.DAT` 0 bytes).
  In the bench the check is not reached, because the state of the game
  view stays at 4.
- A click on the menu of the game no longer stops the run. Every entry
  of the menu is a rectangle that the game tests with `PtInRect`
  (`0x00415800`) when the mouse comes; the shim read the two words of
  the point as a pointer and declared two arguments where the game
  pushes three, so the first click read the memory at `0x000000A0` —
  the x of the click, 160 — and the run ended with `guest access out of
  range at 0x000000A0` (`crates/s3-runtime/src/win32.rs`, the `PtInRect`
  shim and its count). The point comes by value now and the call takes
  its three words off the stack; the test is
  `the_point_of_p_in_rect_comes_by_value` and the runtime has 83 tests.
  With the same click (160, 556) the run ends `status: completed`,
  `frames: 3`, 11.06s where it stopped at 8.05s; the trace shows
  `wndproc 0x0201` with lParam `0x022C00A0` and 22 calls of `PtInRect`
  with (160, 556), and the picture is still the menu. Why the entry
  does nothing (clicked, or held for 500ms) is not proven and nothing
  was changed for it.
- The menu of the game shows its text. The device context of a surface
  (`GetDC`, the handle `0x00010001`) belonged to no surface and
  `TextOutA` and `DrawTextA` answered without writing a pixel;
  `BltFast`, the seventh method of the surface, answered that it worked
  and copied nothing, so the picture of the offscreen surface never
  reached the screen. The device context is now the surface that asked
  for it, the two calls of the text write the letters of a table of
  eight pixels (`crates/s3-runtime/src/font.rs`, Arial at nine pixels)
  in the colour of `SetTextColor`, and `BltFast` copies the part of
  the source that its rectangle names (`crates/s3-runtime/src/ddraw.rs`).
  With that the menu of the game appears: the script of eight seconds
  ends with `status: completed`, `frames: 2`, `last_address:
  0x004631C9` and 26042 calls of the system, and `pngstat` on the
  picture counts 480000 pixels, 479871 not black (99.97%) and 5837
  colours. The runtime has 82 tests; the two new ones are
  `the_text_of_the_game_becomes_pixels_on_the_surface_of_its_device`
  and `the_game_presents_its_picture_with_the_fast_copy`. (Commit
  `959e634`.)
- The loop of the network of the menu. `0x0045F4C0` calls
  `0x00470E10` only while `0x005C1440` answers yes, and the answer is
  the count of messages that `IDirectPlay4::GetMessageCount` wrote in
  the place the game gives it: the runtime writes zero there
  (`crates/s3-runtime/src/dplay.rs`), so the loop is skipped. The
  branch at `0x0045F5AF` that puts the state to 6 is reached only when
  `0x00470E10` returns 1, a code that comes from a message of the
  network. No cause is proven yet for the state that stays at 3 and
  nothing is changed. The host of s4-native, a recompilation of the
  fourth game (MIT licence, read and not run), answers the same count
  with the length of the queues of its session: no session, no queue,
  zero.
- Two labels of the menu showed only the letters that fell outside their
  box: the routine `0x0041B980` centres the text with the height that
  `GetTextMetricsA` gives (`((bottom - top) - tmHeight) / 2 + top`)
  and the runtime answered `tmHeight = 88`, so every label stood 28
  pixels above its box, out of the clip region that the runtime ignores,
  and the box drawn later covered it. `GetTextMetricsA` answers 16 now,
  the height that `GetTextExtentPoint32A` gives, and the labels are
  centred in their boxes (`crates/s3-runtime/src/win32.rs`, one test).
- The window tells the application that it is active, and the text of the
  game reads its own arguments. `ShowWindow` sent `WM_SHOWWINDOW`,
  `WM_NCACTIVATE`, `WM_ACTIVATE` and `WM_SETFOCUS` and never
  `WM_ACTIVATEAPP` (`0x001C`), so `CApplication::SetActiveAll`
  (`0x005B5620`) was never called and the state of the drawing thread
  stayed at 3 without calling its present. The message is sent now with
  the wParam 1 right after `WM_SHOWWINDOW`. With it the thread of the
  surfaces draws the text of the screen: thirteen calls of
  `GetTextExtentPoint32A` and of `GetTextMetricsA`, thirteen of
  `TextOutA` and one of `DrawTextA` on the offscreen surface
  `0x10613C40`. Three of those calls read their arguments in the wrong
  way: `GetTextExtentPoint32A` read its text from the device
  (`0x00010001`) and wrote the size on the third argument, the length of
  the text, and the run stopped at `0x0041BC48` with `guest access out
  of range at 0x00010001`; `GetTextMetricsA` wrote the metrics on the
  device and the run stopped at `0x0041BD62` with the same address;
  `DrawTextA` was declared with six arguments instead of the five of
  `wingdi.h`, so the stack of the game went off by four bytes and the
  call at `0x0041D772` stopped at `0x00416080` with `guest access out
  of range at 0x0000030C`. The metrics are written on the second
  argument, the extent reads the text from the second argument and writes
  the size on the fourth, and `DrawTextA` takes five arguments
  (`crates/s3-runtime/src/win32.rs`, four tests). The `first-frame` and
  `boot` scripts end with `status: completed`, `frames: 1`,
  `last_address: 0x004631C9`, and the picture is still black: the state
  of the drawing thread stays at 3.
- The mouse at the window: moving the mouse sends `WM_MOUSEMOVE` to
  the windows of the game, and a click no longer stops the run.
  `ClientToScreen` read its first argument, the handle of the window
  (`0x00010000`), as the point to put the mouse into and wrote there:
  the bench stopped with `guest access out of range at 0x00010000` at
  `0x0045B672`, inside `0x0045B630`, the procedure of
  `WM_LBUTTONDOWN`. The point is the second argument and the window
  sits at the corner of the screen, so the call answers 1 and moves
  nothing. With that, the messages `0x0200`, `0x0201` and `0x0202`
  reach the procedure and the game answers them with `SetEvent` on
  `0x9101` from `0x00430B64`; the screen is still black.
- DirectPlay and its lobby: the runtime answers `CoCreateInstance` with
  the objects of the classes of DirectPlay and of the lobby, in the
  memory of the guest, with the tables of DirectPlay 4 and of the lobby
  2. No address to play at is given and no other player is found. The
  lobby gives the game the settings of a connection of DirectX 3, a
  session of 68 bytes and the name of a player; the game changes them
  and asks for them back. The game goes past `CDirectPlay::DPConnect`,
  `DPLConnect`, `DPLGetConnectionSettings` and
  `DPLSetConnectionSettings`.
- DirectInput: the runtime answers `LoadLibraryA` with `dinput.dll` and
  `GetProcAddress` with `DirectInputCreateA`, and it builds the object
  of DirectInput and the devices in the memory of the guest, with the
  tables of their methods. The mouse and the keyboard are always there
  and nothing is ever pressed. The game goes past
  `CDirectInputDevice::Create`.
- The sounds: the runtime answers DirectSound. The game asks for it at
  run time, with `LoadLibraryA` and `GetProcAddress`, and it talks to the
  object with the tables of COM. The runtime builds the object of
  DirectSound and the ones of the buffers of sound in the memory of the
  guest, gives the game the place to write its samples and answers that
  a sound is finished as soon as it starts. No sound is heard. The game
  goes past `CDirectSound::Connect`.
- The message loop: the runtime keeps the data of a window
  (`GetWindowLongA` and `SetWindowLongA`), finds the procedure of a
  window by the name of its class (`RegisterClassA` and
  `RegisterClassExA` follow the pointer of the name) and sends
  `WM_NCCREATE` and `WM_CREATE` to that procedure when
  `CreateWindowExA` makes the window, with the description of the
  window the game reads. The game keeps its object with its window and
  `ShowWindow` gets the handle `0x00010000`; the callback window of
  `CDAUDIO` reads its object from `lpCreateParams`. The game starts
  two threads and waits in `GetMessageA` (`0x0060D775`).
- The threads of the game: `CreateThread` gives every thread a stack
  and a block of its own (TIB) and starts it with its argument, and the
  runtime runs them one at a time (`crates/s3-runtime/src/threads.rs`).
  The calls that wait let the next thread go on (`GetMessageA`,
  `Sleep`, `WaitForSingleObject`, `WaitForMultipleObjects`,
  `MsgWaitForMultipleObjects`, `ExitThread`) and the events of the
  game wake the threads that wait for them. `PostMessageA` at
  `0x004985BA` posts the message `2051` to the window of the game; the
  thread that waits in `GetMessageA` wakes up with it, calls
  `TranslateMessage` (`0x0060D983`) and `DispatchMessageA`
  (`0x0060D9AA`), and the procedure of the window runs.
- The blocks of the game end at every call, direct, indirect or through
  the table of the imports, and the game goes on at the address after
  the call in the block of that address. A thread can wake up inside a
  call and `run_from` goes on with the address the function comes back
  to when it is code of the game. Before this the thread stopped at
  `0x0060D77B` after the wait, and then the return of the function it
  was in ended the thread at `0x00404AE7`.
- The surface of DirectDraw has the 36 methods of the v1 interface of
  `ddraw.h` with the number of arguments each of them takes, and
  `DDSURFACEDESC` is the description of 108 bytes: the format of the
  pixels at +72 and the caps at +104. `QueryInterface` writes the
  object where the game asks for it: the game was reading the value
  that was left in the slot, the object of `CDirectDraw` at
  `0x10613F50`, and called the address `0x00664628`. The primary
  surface the game asks with `DDSCAPS_PRIMARYSURFACE` has the mode of
  800x600 the game asked for, and the screenshots come from it.
  `DirectDrawEnumerateA` calls the game back with the four arguments
  of Windows.
- The arguments of the calls of GDI are the ones of `wingdi.h`:
  `CreatePen` took four arguments instead of three and the stack of
  the game went off by four bytes, so the `ret 8` at `0x0041674F`
  took the pointer of the heap `0x10613C40` for the address to come
  back to. `CreatePen`, `LineTo`, `MoveToEx`, `GetTextMetricsA`,
  `GetTextExtentExPointA`, `TextOutA` and `CreateDIBSection` now have
  the numbers of the header.
- The messages of the network: `IDirectPlay4::Receive` answers
  `DPERR_NOMESSAGES` (`0x887700BE`) and `GetMessageCount` writes 0
  where the game reads it. Before this every answer was a message of
  an unknown player and the game spun on the lock of its thread: 10000
  `EnterCriticalSection` in a second and 3.46 million calls of the
  system in 30 seconds.
- The timers of the multimedia library run their procedures:
  `timeSetEvent` calls the procedure of `0x0060D640` after its
  milliseconds, and again when it is periodic; `timeKillEvent` stops a
  timer.
- `ShowWindow` tells the procedure of the window that the window is on
  the screen: `WM_SHOWWINDOW`, `WM_NCACTIVATE`, `WM_ACTIVATE` and
  `WM_SETFOCUS`.
- The first frame: `Blt` with `DDBLT_COLORFILL` fills the surface with
  the colour at +80 of the `DDBLTFX` the game passes, and the bench
  presents the picture when the surface is the primary. Before this the
  call had no source and the runtime did nothing. The `first-frame`
  script ends with `status: completed`, `reason: script complete`,
  `frames: 1`; the picture is black.
- The state of the boot: the game opens its window, runs its threads and
  its message loop, and the bench ends with `status: completed`,
  `reason: script complete`, `frames: 1`, 24404 calls of the system in
  1.03s and `last_address: 0x004631C9`. The picture of the primary
  surface of 800x600 is black: the colour the game fills it with.
- The whole game is translated: 30036 functions, 160994 basic blocks and
  11433945 instructions. The tables of the jumps and the addresses of the
  methods that the game pushes as numbers are followed too, so nothing
  of the game is left out.
- The runtime answers the calls of Windows as Windows does: the locale
  writes the code page in the buffer of the game, the types of the
  characters go in the table of the game, the name of the program ends
  with a zero and the environment comes in wide letters when it is asked
  in wide letters.
- The locale of the runtime is the whole one of Windows: the names of the
  days and of the months, the separators of the numbers, the money and
  the formats of the dates, with the values of en-US. The C library of
  the game was stopping on the ones that were missing.
- The registry of the game is in the runtime: the key of Blue Byte
  with the settings the game reads and the ones it writes. The game was
  stopping at the start-up, because it did not find its settings and
  threw a C++ exception.
- The sizes of the registry are read and written where Windows writes
  them: `lpcbData` and `lpcchName` point to the size of the buffer, and
  the runtime was reading the size of the size. The game was reading
  the settings at the address 0.
- The exceptions of C++: the runtime walks the chain of the handlers
  of the thread, builds the record of the exception and the context of
  the thread and gives them to the handler of the translated C
  library, the way Windows does. The game goes on where the handler
  says.
- The handlers of the exceptions are found by the translator: the game
  pushes them right before it sets the chain of the thread, and they
  were left out when they did not start on a word. The functions that
  set the chain are only reached by the exceptions themselves, so the
  translator looks for them by their shape.
- The game finds its data: it asks where its program is, and the
  runtime answers with the whole path. The attributes of the files
  and the listing of the folders are the ones of the machine, and the
  long path of Windows is understood.
- The stack of the guest is watched: when it leaves the place where it
  belongs, the game stops there and says how it got there.
- The licence of the project is GPL-2.0-or-later, so the code of the
  other recompilers under GPL-2 can be used.
- The launcher says where the game program is built, so it can be
  started by hand too.
- The code of the game is built as many crates: sixteen crates of
  blocks, the core that runs them and the runtime, so the compiler
  works on all of them at the same time. The build of the translated
  game takes about three minutes.
- The calls of Windows take their arguments off the stack, the way the
  game expects: `wsprintfA` and `wvsprintfA` were left to the
  caller, and the stack of the game went off by twelve bytes at every
  call. The game was crashing while it wrote the report of its errors.
- The maps of the multiplayer are found with the name of the mission:
  the game asks for `448-2-Island 3.map` and the copy of the game has
  `448-2-island_3.map`. The runtime looks for the file that answers
  to the name of the mission.
- The registry of the game has the three values that it asks for and
  that were not there: `InPatch` of the key of the patches,
  `SystemBackBuffer` of the general settings and `Seed` of the class
  of DirectDraw. The query that failed left the error of a file that is
  not there, and the game threw an exception at the start-up.
- The handle of a key that the game creates comes back in the eighth
  argument, where Windows puts it. The runtime wrote it in the seventh,
  the place of the security attributes: the game read zero as the handle
  of the key of the patches, asked the registry with it, and the C library
  of the game threw a C++ exception at the start-up. The game goes on
  now: it reads its settings, opens the key of the patches and looks for
  the files of the patch.
- `RtlUnwind` takes the frame where the unwinding stops, the address the
  game comes back to, the record of the exception and the context of the
  dispatcher. The runtime was taking the address the game comes back to
  as the record of the exception, and the flag of the unwinding was
  written four bytes after it, in the code of the C library of the game.
  The game stops at 0x00623DEE all the same: the record of the exception
  was not the reason the `catch` was not taken.
- The chain of the handlers of the thread is left as it is when the
  exception is given to them: Windows asks every handler of the chain,
  one after the other, and the frames are all there when the stack is
  unwound. The runtime was taking the frames out of the chain as it
  asked them, so the unwinding of the stack found no frame at all and
  the clean up of the frames between the exception and the `catch` never
  ran.
- The unwinding of the stack takes the frames out of the chain before it
  asks their handlers, and it asks them with the context of the thread
  and with the dispatcher of the system, the way Windows does.
- The size of a block of the heap is the size that was asked for, and a
  block that grows keeps the content it had: the game asks the size of
  the blocks thousands of times while it arranges the heap of its
  library.
- The memory that `VirtualAlloc` gives starts on a page, as Windows
  does: the game counts the pages of its own pool with that alignment.
- A fault of the guest says what the memory around the registers held,
  so the reason of the fault can be read from the log of the run. The
  descriptor of the pool of the game and the table of its pages are
  written down in full, with the pages that it committed.
- The pool of the memory of the game was read with the decompiler of
  Ghidra: the manager of the pool is the function at `0x00628866`, it
  takes the size of a block and gives the address of a page of one of
  the pieces of the arena. The instruction that faults, `0x00628B23`,
  is `mov [ecx+edx-4], ecx`: the pool writes at the end of the page
  what is left of it, and what it has in hand is the address of a
  block, because the list of the blocks of the piece was built in the
  wrong place: the translator multiplied the number of an `imul` with
  three operands by itself, and the list was built in the middle of the
  arena of the pool, where the game had its own data.
- The multiply of the processor with a number is translated the way the
  processor reads it: `imul` with three operands multiplies the source
  by the number. The game went past the pool of its own library, that
  was stopping it at `0x00628B21`, and it stops now at `0x0061BB51`,
  where the C library of the game looks at the record of an exception
  that is not there.
- The size of a region of the memory is a whole number of pages, as
  Windows gives it: the runtime was saying that a region was 32 bytes
  long, a size that Windows never gives.

- The record of the exception and the context of the thread have the
  layout of Windows: the address of the exception is at the twelfth
  byte of the record, the number of the parameters at the sixteenth and
  the parameters from the twentieth, and the context is the whole one,
  with the registers where Windows puts them. The runtime was writing
  everything four bytes further and the context was too small, so the
  C library of the game did not recognize the exception of C++ and let
  it go on to the next handler.
- The pointers that the C library of the game checks before it copies
  the object of the exception are answered: `IsBadReadPtr`,
  `IsBadWritePtr` and `IsBadCodePtr`. The game recognizes now the
  exception of C++ (`0xE06D7363`, three parameters, the magic
  `0x19930520`), gives it to the four handlers of the chain of the
  thread, and the fourth one finds its `catch`.
- The number of the arguments of `IsBadReadPtr` and `IsBadWritePtr` is
  the one of Windows, that is two: the third value that the C library
  pushes under them is the register that it saves, not an argument. The
  runtime took three arguments, the stack of the game went off by four
  bytes at every call of the C library, and the `catch` read the size
  of the copy of the object of the exception from a leftover of the
  stack. The game goes on now: it finds the `catch`, copies the object
  of the exception with its copy constructor and goes on.
- The game does not stop at `0x0060F010` any more. The block of the
  handler of the exceptions of the game was missing: the walk of the
  translator stopped at the first byte it could not read, and the table
  of jumps that comes after the function of the handler is data, not
  code. The whole function was lost with it, and the game stopped on
  its address. The walk of the translator ends the block where the code
  ends now: the handler is translated, and the game goes on to the
  message box of the error it did not handle and to the exit of the C
  library.
- The cases of a switch are found even when the table of the jumps does
  not begin at the address the jump names: the compiler of the C library
  puts the table next to it, and the jump reads it with an index that
  starts before it. The table was given up at the first word that was
  not code, and the cases of six switches of the `memmove` and of the
  `memcpy` were never visited.
- The address of a function that the game pushes is followed even when it
  does not start on a word: the handler of the exit of the C library is a
  single `ret` at `0x0061E6E2`, and the translator was leaving it out.
  The report of the translation does not change: the instructions that
  are not translated are still 416, and none of them is on the path
  that the game runs, they are the data of the program that the walk of
  the translator reads as code.
- The game does not stop on a missing block any more: it goes on to the
  end of the path of the error it did not handle and calls
  `ExitProcess(-1)`, where the runtime stops it. The exception of C++
  is still not taken by any handler of the chain of the thread: the four
  handlers answer that they do not take it, the game shows the message
  box of the error and goes out.
- The game can run the game: the lock that holds the dispatcher of
  the translated program is let go before the game runs, and a handler
  of an exception can run while another one is running. The runtime
  was keeping the lock for the whole run of the game, and the
  unwinding of the stack stopped there, without a word: the game did
  not come back from the handler of `0x00652D3A` and the run hung.
- The unwinding of the stack asks the handlers of the frames that are
  left with the frame they belong to, the way Windows does: the C
  library of the game reads the level of the frame from it, and it was
  reading the level of the frame where the unwinding stops. The clean
  up of the frames between the exception and the `catch` runs now: the
  game leaves its sections and closes the keys of the registry.

- The caller watches the function it calls: a function of the game can
  go on by itself, the way the catch of an exception does, and the frame
  of the caller is then gone with it. The translator called the catch
  landing pad like any other function, and the caller went on with the
  epilogue that is dead in the original program, where the registers are
  lost: the search of the catch ended at 0x00623DEE. The calls ask now
  the runtime if the game is where the call comes back to: the caller
  goes on with its own code when it is, and the game goes on where the
  function it called went when it is not. The game goes past
  0x00623DEE.
- The handle of a library that the game imports is never zero: Windows
  has loaded the libraries of the program, and the game asks for them by
  name. The runtime answered zero to every library but the program
  itself, and the game went into the branch of the error
  (`hKernel != NULL`) and threw a C++ exception that no handler of the
  chain of the thread took: it ended with `ExitProcess(-1)`. The
  runtime answers now with the handle of every library the game imports,
  and with zero for the ones it does not.
- The translator follows the addresses that the game keeps in a
  register, and not only the ones it pushes and calls: a function of
  the game keeps the address of the code that follows and gives it
  back, and the game calls it. The block was not translated and the
  game stopped on the address `0x00411642`. The functions go from
  29890 to 30042 and the blocks from 106835 to 107856; the
  instructions that are not translated are still 416.
- The bench builds the launcher every time: the launcher carries the
  runtime inside it, so a change of the runtime that is not built into
  it would be measured with the runtime of before.

- The game can be read with a decompiler: Ghidra with the server of
  `rea`, which writes the pseudocode of the functions of the game in
  the data folder.

## First milestone, before 0.1.0

- The whole code of the game is translated: 22751 functions, 82980 basic
  blocks, 1682681 instructions. The functions the game calls without a
  name (the tables of the objects and the callbacks) are found by
  reading the pointers of the data of the program.
- The maths of the processor: the coprocessor of the numbers, with its
  stack of eight numbers, the multiplications with the two halves, the
  turns, and the flags that go in and out of the byte of the flags.
- DirectDraw is in the runtime: the tables of the methods of the
  version 1.0, the surfaces, the blit and the flip. The picture the game
  draws is written in the data folder.
- The window of the launcher shows the game: the picture it draws, and
  the mouse and the keys of the player go to the game.
- Every call of Windows the game imports has an answer: the number of
  the arguments comes from a table, and the calls that do not matter
  answer with a fixed value.
- The runtime is a crate of its own: a change in it does not make the
  whole translated game be built again.
- The translation of the whole game takes about forty seconds and the
  build about ten minutes: the code of the game is five megabytes of
  Rust.

- The translated game compiles again: the generated code is split in
  files, so the compiler works on them in parallel, and the whole build
  takes about twelve seconds instead of a minute.
- The import table of the game is repaired: every function of the
  system has an address, so the game can call it through a pointer.
- The call of the system leaves the address of the return where it
  belongs, so the stack of the guest is right again and the arguments
  of the calls arrive where they should.
- The runtime answers more of the calls of Windows: the heap, the
  memory of the program, the locale, the environment, the threads.
- With `RECOMP_TRACE=1` the guest says every call of the system it
  makes, with its arguments.
- The folder of the release: the launcher, the file of RecompLauncher,
  the readme and the licences, the same on every system.
- The file `.recomp.json` and the entry of Lutris: the project is found
  by the other lists of recomps too.
- The document of the compatibility: what every launcher ecosystem
  needs from us.
- The document of the improvements: what a 2026 version can be, for the
  picture, the sound, the speed and the texts.

- The launcher has a window: the player chooses the folder of the game,
  checks the copy, translates it, builds it and starts it, without the
  command line. The window speaks English and Italian.
- The setup step runs with no window for RecompLauncher: it prints the
  lines of its progress, keeps what it built, and builds again without the
  copy of the player.
- Everything the launcher writes is in one folder, the one RecompLauncher
  gives the game.
- The window and the setup step install the Rust toolchain when the
  machine has none, with rustup. Nothing is bundled with the launcher and
  no right is asked: Rust is MIT or Apache-2.0.
- The repository is scanned with betterleaks and gitleaks, in the build
  and before every commit.

- The launcher finds the player's copy of *The Settlers 3 - Ultimate
  Collection*, checks it and reads the languages it carries.
- The recompiler reads the game's PE file, walks its code from the entry
  point and writes Rust: one function per basic block.
- The runtime carries the guest state and answers the Win32 calls the game
  makes.
- The setup step translates the copy, builds the result on the player's
  machine and writes a translation report.
- The launcher speaks English and Italian.
- The RecompLauncher file lets the launcher set up and start the game.
- The runtime answers 43 of the Win32 calls the game makes; the others stop
  the game with the name of the call that is missing.
- The repository is scanned with gitleaks, in the build and before every
  commit.
- The open work is tracked with beads, the export is in
  `.beads/issues.jsonl`.
