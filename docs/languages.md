# Languages

## The launcher

The launcher's own words are in English and Italian. The language is a
setting:

```
ui_language = "it"
```

It can also be given on the command line:

```
s3-launcher detect "C:\\GOG Galaxy\\Games\\Settlers 3 Ultimate" it
```

In the window of the launcher the language is chosen with the box at the
top right, and it is remembered.

The Italian text is not a translation of the whole program yet: only the
words the launcher prints are there.

## The game

The game speaks the language of the copy. GOG sells *The Settlers 3 -
Ultimate Collection* in English, German and Polish, each installer with
its own texts. A copy therefore carries one language, and the launcher
reads which one from the GOG information file of the copy.

The setting `game_language` says which language the player wants:

```
game_language = "auto"
```

With `auto` the language of the copy is used. The other values are
`English`, `German` and `Polish`.

**There is no Italian text of the game.** Blue Byte never made one for
*The Settlers III*, and GOG does not sell one. Italian is the language of
the launcher and of this documentation.
