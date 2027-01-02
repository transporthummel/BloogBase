# What's inside?

The "What's inside?" page of a game or mod shows its levels, enemies, items,
graphics and sounds, and what a mod changes against its game. The code is in
`src-tauri/src/insight/` and `src/inside/`; the decoders are in the
`keen-graphics` crate.

Everything is read from the installed files when the page opens, so it is
always what is played now: the variant played and the current world. Nothing
is kept but the WAV files of sounds listened to, in `cache/sounds/`, which go
at the next start. A mod is compared with the layers below it, its game copy
and the mod it's played over. What kinds of files it changes is found once
and stored, as it also tells level packs ([level-packs.md](level-packs.md)).

Revival of Bliss's menu starts whole games in folders of their own (the index
entry's `saveDirs`). Each is a part with a tab of its own
(`insight/parts.rs`); one that has no program yet, as the epilogue until it's
unlocked, is left out.

## Levels

`insight/report.rs` lists the maps with their names, size and whether they
are new, changed or unchanged. Names come from the patch file, the program or
the maps; Keen 1-3 have none. Left out are empty maps and, in a mod, those
left over of the original game. A level no world map leads to is marked, where
that can be told (not in Keen Dreams).

A level's picture is drawn from its tiles (`insight/pictures.rs`), with the
items always in it. Keen, enemies and platforms can be added, in Keen 4-6 as
they are on Easy, Normal or Hard (`insight/sprites.rs`).

Most levels can be started on their own; which ones and how is in
[level-packs.md](level-packs.md#any-level-from-whats-inside).

## Enemies and items

`insight/things.rs` counts them in the levels' info plane and tiles, in Keen
4-6 per difficulty, with pictures from the mod's own graphics. The names are
the original game's, which the page says for a mod. Items that give the same
but look different are listed one by one (`insight/looks.rs`).

What the values stand for, where the sprites go and what the sounds are for
is in `insight/tables/`, one file per game and per source mod that has things
of its own. Another source mod is a file there, a line in `ALL`
(`insight/tables.rs`) and its `things` in `new_levels/source_mods.rs`. Without
one, the page shows no enemies or items.

## Graphics

Folded away on the page: the tiles the levels are built from, and the
characters, items and pictures, of a mod only those it has of its own. Where
they are in the files is found as for the covers ([covers.md](covers.md)).

## Sounds and music

`insight/sounds.rs` lists them and says which are the mod's own. Keen 1-3
have sounds for the PC speaker only, and no music; a mod's music is what its
`songlist.lst` names. Keen 4-6 have music, and like Keen Dreams sounds for
AdLib and PC speaker.

To play one, `keen-graphics` computes it (`synth.rs`, with the `oplon` crate
as the AdLib card's chip, [dependencies.md](dependencies.md#rust)) and writes
a WAV file. Bump `SYNTH_VERSION` when the same data sounds different.

## Changes to the program

The patch file says how many places a mod changes and which texts it writes.
`src-tauri/catalog/known-patches.json` lists common patches with their name in
English and German, their KeenWiki page and the bytes before (`was`) and after
(`now`, `..` for a byte mods choose). One counts only where the program had
the bytes in `was`, so it is found only in the release it's made for
(`insight/patches.rs`).

## Exports

The Export menu writes level pictures in original size (PNG), pictures of the
characters and items (PNG), or sounds and music (WAV), each time into a new
folder. File names are English in every language. An export that fails leaves
nothing behind.

## Checks

[testing.md](testing.md#whats-inside-the-installed-games-and-mods) has the
ones over all installed games and mods.
