# Languages and display settings

Open **Settings** in the launcher or **Options** at the top right of the
game screen. The panel intercepts its own inputs and has a separate Audio
section; audio playback is not implemented yet. Preferences are
saved in the local `settings.toml`. The launcher has a language of its own and
the game follows it unless the player gives the game another one.

| Setting | Options | When it applies |
| --- | --- | --- |
| `ui_language` | `en`, `it` | Launcher and its in-game toolbar |
| `game_language` | `auto` (default), `English`, `German`, `French`, `Italian`, `Spanish`, `Polish` (or `en`, `de`, `fr`, `it`, `es`, `pl`) | At the next launch; the menu, the briefings and the tutorial speak it |
| `game_language_follows` | `true` (default), `false` | When `true` the game follows the launcher language unless an explicit non-English game language is set |
| `game_resolution` | `auto` (default), `640x480`, `800x600`, `1024x768`, `16:9` | At the next launch; `16:9` uses the widest mode (1024x768) and the launcher stretches the picture to fill the screen |
| `screen_scale` | `original`, `fit`, `stretch` (default `stretch`) | Live; `original` and `fit` preserve the aspect ratio, `stretch` fills the whole screen |
| `screen_filter` | `sharp`, `smooth` | Live; sharp keeps pixel edges, smooth blends them |
| `bigger_pictures` | off (default), on | Live; upscales and sharpens the picture on the graphics card with FSR 1 (EASU + RCAS) when the window is larger than the game picture |
| `widescreen` | off (default), on | Live; forces the stretched fill of the picture |

In the game view, **Play** opens the game in borderless fullscreen.
**F11** toggles fullscreen and windowed mode. **Stop the game**, **Back to
the launcher**, **Options** and **Guide** stay reachable from the floating
controls in fullscreen; Options and Guide also open from the toolbar of
the window. The Guide (**F12**) lists the window keys, the game controls
with the current bindings, the options, the save, backup, log and settings
paths, the LAN multiplayer steps and troubleshooting; **Esc**, a click
outside or the X closes it. The menu
of the game has its own button of the options: the launcher finds the free
place between the buttons of the column of the menu and draws there a
button of the game, with the word of the language the game speaks. The
click on it opens the panel and never reaches the game. A click outside
the panel closes it and reaches the game, so clicking Campaign opens
the campaign without closing the panel first.

## Text and fonts

On Windows the runtime renders text with the host GDI using the font the
game requested through `CreateFontIndirectA`/`CreateFontA` (height,
weight, italic, underline, strike-out, character set and face), rather
than a fixed eight-pixel table. `GetTextMetricsA`, `GetTextExtentPoint32A`,
`GetTextExtentExPointA`, `TextOutA` and `DrawTextA` all use the selected
font. `DrawTextA` respects its rectangle, word wrapping, alignment,
`DT_CALCRECT`, clipping and the monochrome DIB path, decoding game text
from Windows-1252 so accents are drawn correctly. Builds without Windows
GDI keep the built-in bitmap face as fallback. No font file from the game
is used.

## Game language scope

The game keeps the texts of every language in the same files of the
pictures: `GFX\Siedler3_09.dat` for the menu and `GFX\Siedler3_07.dat`
for the texts of the tutorial and of the missions. The copy of GOG
carries them all: German, French, English, Italian, Spanish and Polish.
The runtime writes the number of the language in the value `Language` of
the registry of the game: seven is German, nine is English, ten is
Spanish, twelve is French, sixteen is Italian and thirty-one is Polish.
The setting takes the name of the language (`English`, `German`, `French`,
`Italian`, `Spanish`, `Polish`) or its two letters.

What the setting changes today is the **menu**, the **briefings of the
missions** and the **texts of the tutorial**: with Italian the game answers
in Italian, and the same holds for the other five languages. The runtime
points the rows of every block to the texts of the language the player
chose (`crates/s3-runtime/src/gfx_text.rs`), so the game takes the block of
that language and not the English one. The file has the table of the offsets
of every language (the English one at `0x6a8`, the Italian one at `0x9d8`).

The game follows the language of the launcher by default
(`game_language_follows`); the options turn that flag off when the player
gives the game a language of its own. An explicit game language written
by another launcher (such as the RecompLauncher manifest) or by an old
settings file is respected even when the flag is still on.

The captions the runtime translates (the table in
`crates/s3-runtime/src/font.rs`) stay as a fallback for a copy whose
text file has no Italian: they only match the English captions, so
with the Italian of the game they change nothing.

The audio of the dialogues is the one of the copy: it does not change
with the setting. The texts that live inside the maps, the names of the
missions and the descriptions of the buildings, stay as they are in the
copy.

It does not patch the original executable or redistribute the game's
resources. An older translated build needs to be rebuilt to pick up the
runtime changes.

## Adding a language

- **Launcher:** add a locale to the selector and a translation for each
  string key in `crates/s3-launcher/src/i18n.rs`. Keep the English fallback
  and check both the launcher and its toolbar.
- **Game:** add captions to the runtime translation table in
  `crates/s3-runtime/src/font.rs`. Keep unrecognized text unchanged, use
  the same translation for measurement and drawing, and test that the
  longest strings fit the 172-pixel buttons. Add the glyphs required by
  the locale before using characters the current font cannot draw.
- Build from a locally owned copy, then capture the menu in each
  language. Verify button hit targets and tutorial text separately.
  Only claim support for the screens and assets actually localized.
