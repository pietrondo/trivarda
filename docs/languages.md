# Languages and display settings

Open **Settings** in the launcher or **Options** at the top right of the
game screen. The panel intercepts its own inputs and has a separate Audio
section; audio playback is not implemented yet. Preferences are
saved in the local `settings.toml`. The two language choices are independent.

| Setting | Options | When it applies |
| --- | --- | --- |
| `ui_language` | `en`, `it` | Launcher and its in-game toolbar |
| `game_language` | `en`, `it` | At the next launch; see the scope below |
| `screen_scale` | `original`, `fit` | Live; both preserve the aspect ratio |
| `screen_filter` | `sharp`, `smooth` | Live; sharp keeps pixel edges, smooth blends them |

## Game language scope

English leaves the installed game text unchanged, so use an English
copy for a fully English game. Italian translates the known main-menu
captions of the English copy. Tutorial instructions, mission text,
dialogues and audio still use the installed language. It does not patch
the original executable or redistribute the game's resources. An older
translated build needs to be rebuilt to pick up the runtime translations.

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
