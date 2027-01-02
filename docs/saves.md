# Saves and backups

Every profile (a game, or a mod on a game) has its own saves. BloogBase
shows them with what each one says about itself, and keeps backups so a
save the game overwrote can come back. The code is in `src-tauri/src/saves.rs`,
`overlay_view.rs`, `backups.rs` and the `keen-saves` crate.

## Where saves live

DOSBox mounts drive C in two layers ([dosbox.md](dosbox.md)): the game (or
the mod over it) below, read only, and the profile's `state/` folder above.
Whatever the game writes lands in `state/`. Imported games bring the saves
found next to them there; mods may ship saves of their own, which stay in
the mod's files below until the game overwrites them.

The save list shows when each save was made from the file's modification
time, so copies keep it: files from a ZIP or folder (`Source::copy_to`)
get the entry's time, and the composed folder keeps its inputs' times
(Windows does that when copying anyway, Linux doesn't). From a ZIP, the
extended timestamp is used when the archive has one (UTC); otherwise the
DOS time every entry has, which is local time of an unknown zone and is
read as UTC, so it can be a few hours off.

### What DOS sees

`overlay_view.rs` merges the two layers as DOSBox Staging does, and every
feature that looks at a profile's files goes through it, so saves, backups
and covers agree with what DOS sees:

- Names compare case-insensitively, as in DOS. An upper file hides any
  lower file of that name; a lower file can't show through an upper folder
  of the same name.
- `DBOVERLAY_DEL_<NAME>` in an upper folder hides the lower file `<NAME>`,
  `DBOVERLAY_RMD_<NAME>` the lower folder and everything in it. Markers are
  never listed themselves.
- For a mod, the mod's own files stand in for the lower layer: the composed
  folder may not exist yet, and the base game's files never hold saves.

When BloogBase itself writes into `state/` (restoring a save), it first
removes a deletion marker that would keep hiding the file. Deleting a save
that came with the mod writes such a marker, as DOSBox would.

## Reading a save

Save files are found by the game's patterns in the catalog (`SAVED?.CK1`,
`SAVEGAM?.CK4`, `SAVEGM?.KDR`, …), in the drive root only. The `?` digit is the slot: Keen
1–3 show it as it is, the others number slots from 1 for file 0. Where two
saves share a slot (a mod saving under two names), the list shows their file
names too: "Slot 1 (SAVEGAM0.CKS)".

An index mod whose launcher starts each part inside a folder (Revival of
Bliss) lists those folders in its entry's `saveDirs`. Saves and state files
then count in them too, with their folder (`KEEN/SAVEGAM0.CK4`), and each
folder numbers its own slots (`Game::save_dirs`, set by
`saves::profile_game`). Backups keep the folder. A mod whose entry came to
name its root played from one folder before (`oldRoot`): its state moved
there, and saves and settings without a folder in its older backups go
there when restored.

A mod may give these files other names. Its patch writes them over the
ones in the executable, as it does for its data files
([covers.md](covers.md)): Keen Q saves as `SAVED1.CKQ`, Norp the Yorp 2 as
`NSAVE1.NY2` with its settings in `SETTINGS.NY2`, Another Helping of
Veggies keeps them in `CONFIG.KD2`. So for a mod profile the patterns
follow (`saves::profile_game`): a whole name written where the catalog's
starts, else the stem before the `?` and the extension each on their own.
Where a launcher names several patch files, a whole name with another
extension in any of them counts besides the game's: in The Prisoner's
Dilemma, Keen saves as `SAVEGAMx.CK6` and Rick as `SAVEGAMx.RU6`.
Only text that can be a DOS name counts. Everything that looks at saves or
state files (save list, backups, restores, the launcher clean-up) uses
these. The answer is kept while the files stay the same, also over
restarts in `cache/save-names.json` (by the fingerprint of the mod's files;
the library's profile list drops mods whose files changed or went away, and
`NAMES_VERSION` drops it all when the search changes). Unpacked executables
are kept by file, as many profiles share one.

A source mod's own executables may open them under another extension:
Foray in the Forest's `FITF-X.EXE` saves as `SAVEGAMx.CKS` and keeps its
settings in `CONFIG.CKS`, its `FITF-C.EXE` saves as `.CKC`. Where a program
in the mod's root names a pattern's stem, the `?` character(s) and a dot
with another extension than the game's, that pattern is added
(`saves::other_extensions`). These saves carry the extension as signature
and a layout of their own (see below).

`keen-saves` reads what a save says about itself. Saves come from any game
version or mod, so every read is bounds-checked; an unexpected file is an
error, never a panic, and the save is listed without details.

- **Keen 1–3:** a fixed 92-byte record. Lives, ammo (raygun shots) and score
  at fixed offsets. Levels done are counted as non-zero bytes over 32 bytes:
  that works both for the original 16 words and for the 32 levels of the
  level patch, since a finished level is stored as 1. Keen 1 also counts its
  four ship parts (battery, vacuum, joystick, whiskey; the pogo stick isn't
  one). These games only save on the world map.
- **Keen 4–6:** id's `SaveGame` header (the signature `CK4\0` to `CK6\0`, a
  pointer, a flag, the 33-byte name the player typed), then the episode's
  `gametype` struct, word-aligned. Levels done (25 words), score, ammo
  (neural stunner shots), whether it was saved on the world map, lives and
  difficulty. The offsets past the ammo differ by the episode's own items:
  two words in Keen 4, three in Keen 5, four in Keen 6.
- **Source mods:** the same header, mostly with a signature of their own,
  and a `gametype` from their source. Each is one `Layout` in
  `keen_saves::SOURCE_MODS`, read by one reader: whether the game state is
  word-aligned after the name, where the levels sit and how wide they are,
  the highest flag a level can have, maps that don't count, where score,
  ammo, map, lives and difficulty are, how many maps there are, and
  difficulties beyond Easy to Hard. A new source mod is a new entry plus a
  real save in the fixtures. Their saves have no version of their own, so
  values the game can't have written (an unknown difficulty or map, lives
  over 99, level flags too high) make the save show without details rather
  than wrong ones. On a profile of the episode, the first layout of the
  signature whose checks pass reads it. Under the episode's own signature
  (`CK4\0`) the episode's layout comes first where its levels read as 0 or
  1, and is taken last where no source mod's checks pass.
  - **Foray in the Forest 2.0** (Keen 4): `CKS\0` or `CKC\0` (its classic
    build). 27 level words (the world map and the opening rocket, which the
    game marks done before the first level, don't count; perfect is flag
    2), then score, two more longs, ammo, drops, three words of its own,
    map, lives and difficulty, with a fourth level, Expert. Checked against
    a real v2.0a save.
  - **Atroxian Realm 1.4** (on the Keen Dreams source, played as Keen 4):
    `CKD\0`, its file extension. Its game state is Keen 5's (`KD_DEF.H`): a
    level word for each of its 26 maps, score, `nextKeenAt`, ammo, six item
    words, map, lives and difficulty. A new game starts on map 25, the crash
    site, which is marked done after it, so it isn't counted. Earlier
    versions saved in another layout. Checked against real v1.4 saves.
  - **Return to the Shadowlands 1.8** (Keen 4): `CK4\0`, like Keen 4, but
    the game state follows the name without the padding byte, and has ten
    words between `nextKeenAt` and the map where Keen 4 has eight (ammo,
    drops, two items, four keys); the ammo is the third of the ten. Read in
    Keen 4's layout its level words come out as 0x0100 and the like, which
    tells the two apart. Map 20, the rocket the game starts on, is marked
    done from the start and map 19 holds the high scores; only maps 0-18
    count. Checked against real v1.8 saves.
  - **Keen Dreams Gold Edition** (on the Keen Dreams source, played as
    Keen 4): `KDG\0`, saved as `KDGOLD0.SAV` and on. Its game state
    (`KDG_DEF.H`) is packed in bytes: score before the levels, a done byte
    for each of 47 maps (21 and 22, where a new game starts, don't count),
    then items, map, lives and difficulty, with Keen and Grand (played as
    Mortimer) beyond Hard. The ammo is the flower powers, except on maps
    23-46, where the score box shows the gun's. It doesn't say whether it
    was saved on the world map. Checked against real saves of the
    2026-05-31 release; that of 2027-01-02 keeps the same layout in its source.
- **Keen Dreams:** the same idea with `KDR\0`, 17 level slots (slot 0 is the
  world map, which the game marks as done on entering a level, so it isn't
  counted) and flower power seeds as ammo. Normal difficulty is stored as 0.

The offsets were checked against real saves of Keen 4 v1.4, Keen 5, Keen 6
v1.0 and Keen Dreams 1.13. Names are shown as ASCII,
other bytes as replacement characters.

### The level

Saves of Keen 4-6, Keen Dreams and the source mods hold the number of the
map they were made on (`SaveInfo::level`). It's left out where it can't be
right: from map 100 on, or with an unknown difficulty after it. The app
shows "World map", the level's name, or "Level 3" where there's no name.

Map 0 is the world map, except in mods for Keen 4-6 that have none: their
levels follow each other (Skater Squirrel), or there is only one. Level 0
counts as a level if the mod's maps hold it and none has an entrance to a
level. A source mod's own program may mark entrances otherwise, so there it
stays the world map (`has_world_map` in `insight/maps.rs`, which "What's inside?" uses
too). `cargo test --lib insight::report::tests::installed_without --
--ignored --nocapture` lists those in the development data.

The names are read apart from the saves (`insight::level_names`), so the
list doesn't wait for them: as "What's inside?" does, from the patch file,
the program or the maps, for the mod as it is played now. An older backup
may have been made when a level had another name. Two cases differ from
"What's inside?":

- Where a launcher names several patch files (The Prisoner's Dilemma), only
  names they all agree on count; the other levels show their number.
  A patch file it adds to each (`patch3.ck6`) counts as part of them
  (`patchfile::patch_text`).
- In a mod with `saveDirs`, each folder has names of its own, from its one
  `.PAT` file.

`cargo test --lib insight::report::tests::installed_saves -- --ignored
--nocapture` prints the level of every save in the development data.

## Global settings

The settings page can set sound, music, the sound device, the score box and
keys for all games (`game_settings`). Each stays with the game until set.

Before a session, the set values go into the settings file as DOS sees it,
as a file in `state/`; with `saveDirs`, also into each folder's file that
exists (a folder gets none before the game wrote one). The keys shown are
those of the `oldRoot` folder's file, else the first folder's.
`generated/settings-session.json` records each changed file and field's
original and written value first. After the session each field still
as written gets its original back. Anything else stays: high scores, and what
the player changed in the game. A copy of a mod's file that ends up equal to
it goes away again. A session that never ended (a crash, or BloogBase quit
with the game running) is merged at the profile's next start, so backups made
before a launch hold the player's values.

Only files of a known size and signature are changed (`game_settings::format`),
others stay as they are. So do the games' diagonal keys, Quiet AdLib and
two-button firing. A setting overwrites an in-game change at the next start;
it comes back into effect when the setting goes back to unset.

## Worlds

Mods that generate their levels at every start (an index entry's `worlds`,
`index/README.md`) keep each set as a world (`worlds.rs`): the files the
generator wrote and the saves made while playing it. A save only fits its
own world. The world played has its files and saves in `state/`, like any
profile; the others wait in `worlds/<id>/` next to it. Settings, high scores
and the rest of `state/` stay with the profile.

Switching moves the world played into its folder and the chosen one into
`state/`, file by file. `worlds/swap.json` notes the switch first, so one cut
short (a crash) is finished at the next switch, launch or list. Starting a
new world sets the one played aside; after the session, the files the
generator wrote become a new world if they're all there, labelled with the
seed the generator noted (or the one passed). A new world asked for with
the seed and options of one already kept continues that one instead, as the
generator would only make it again. Continuing a world whose files are
missing fails instead of generating anew. The Worlds tab can also make a
world current without starting it, so the Saves tab shows its saves.

Saves from before a mod had worlds belong to none: the first new world takes
them out of `state/` into an automatic backup ("from before worlds"). A
world deleted is backed up first.

## Variants

A mod with variants (an index entry's `variants`, `index/README.md`) keeps
saves per variant the way a mod with worlds keeps them per world
(`variants.rs`, both built on `slots.rs`). The variant played has its saves
in `state/`, the others' wait in
`variants/<id>/` next to it, and a switch moves them file by file with the
journal `variants/swap.json`. Settings, high scores and the DOSBox settings
stay with the mod. Saves a variant comes with count as its own until the
player deletes them. Each variant may name its saves its own way (Rescue of
the Last's `.ROL` and `.RES`), so its saves are counted, in the Variants tab
and in its backups, by the names it uses.

Backups record the variant they were made of (manifest `variant`).
Restoring one of another variant plays that variant again first. When a mod
gains variants, the backups made before get the variant it played so far. A
mod's removal backup keeps the saves of the variants not played under
`bloogbase-variants/<id>/` and the variant played in the manifest
(`variants`), so restoring it brings them back.

## Backups

A backup is a ZIP in `backups/<profile>/` with a manifest
(`bloogbase-backup.json`: game, version, profile, label, time, files), so it
can be exported and imported elsewhere. The database also records each
file's SHA-256 per backup, which is how earlier versions of a save are found
without opening archives.

### What's in one

- **Everything in `state/`**, deletion markers included, so a restore puts
  back exactly what DOS saw. That's what manual backups and the automatic
  ones hold.
- **Single files as DOS sees them**, which may come from the mod below: the
  backup before deleting a save.

An automatic backup whose content (paths and data, hashed together) equals
the profile's newest backup isn't made again.

### When they're made

| When                                            | Kept                                                    |
| ----------------------------------------------- | ------------------------------------------------------- |
| By hand, with an optional label                 | Until the player deletes it                             |
| Before each launch (can be turned off)          | Only if the session overwrote or lost a save; see below |
| Before a restore                                | As an automatic backup                                  |
| Before deleting a save                          | As an automatic backup, offered to undo the deletion    |
| When a game or mod is removed with "keep saves" | Offered when it's added again                           |
| Before a launcher's copies are cleared          | As an automatic backup                                  |
| Before a world's first start, of older saves    | Like a manual one: never pruned                         |
| Before a world is deleted                       | As an automatic backup                                  |

Automatic backups are named by their reason, manual ones by the player's
label. Of the automatic ones, the newest 10 per profile are kept (1 to 100,
on the settings page); older ones are removed. Manual backups are never
pruned. A backup that fails before a launch is logged and never keeps
anyone from playing.

An automatic backup is skipped when the profile's newest backup holds the
same files. A backup before a launch counts for that only against another
one of its kind, since it goes again after a session that lost no save.

### Before and after a session

Most sessions change nothing worth keeping, so the backup before a launch
is temporary. After the session, the save files DOS sees now are hashed and
compared with the saves in that backup. If any save that existed before is
gone or has other content, the session overwrote it: the backup is kept and
named for that ("before overwriting"). Otherwise it's deleted. New saves
alone don't keep it, as nothing was lost.

QuickSave (F6, [patching.md](patching.md)) writes an ordinary slot, the
last one, named QUICK. A session that overwrites a QUICK save from before
keeps it in that backup; QuickSaves within one session keep no
intermediate ones.

### Quicksaves with a wrong header

BloogBase 1.7.0 wrote the QuickSaves of Return to the Shadowlands with a
header a byte too long, taken from five bytes behind slot 6's. Only its own
F9 could load them: the game's menu showed the slot as empty, and F9 would
have read a save made in the menu shifted by a byte. The game state after
the header is whole, so `keen_saves::mended_shadowlands` can tell such a file
and put it right. The save list reads it that way at once, and
`session::mend_saves` rewrites it before the next start, after a backup
("before overwriting"). One restored from an old backup is put right the
same way.

### Incomplete saves

When writing fails, as on a full disk, Keen 1-3 and QuickSave leave the part
written before and say nothing; in Keen 4-6, loading it ends the running
game. `save_guard.rs` takes care of such files:

- **Before the start,** before the automatic backup: the game may have gone
  on after BloogBase was closed. The last complete version comes from the
  backups of the same world and variant.
- **While the game runs,** every 250 ms. A save counts as finished once it
  stayed the same for a second, as the game may pause between two parts. Then
  a complete one is kept in memory and an incomplete one repaired, on Windows
  only if DOSBox no longer has it open.
- **After the end,** before the saves are compared with the backup.

The last complete version is written back in place, as a full disk may have
no room for a second file. Without one, the file moves away. Either way, what
the game wrote goes to `profiles/<id>/incomplete/`, over an older one of its
name, should the verdict be wrong (after writing back only if there's room).
If a repair fails, the next look tries again. Where notices are on, the
game's window says so (Windows), and a dialog after the game lists the files
on every system, also those that couldn't be repaired, and leads to the
profile's saves.

`keen_saves::is_complete` judges a save: Keen 1-3's has 92 bytes; the others
have three level planes after the game state, each with its length, then
objects of 76 bytes up to one without a next. Bytes after that are fine, as
the games don't shorten a file they write over. Where the planes start comes
from the executable (`quicksave::save_layout`), not from the signature:
Operation Station Infiltration signs like Keen 5 but saves more. Source mods
and versions without QuickSave have no known layout, so their saves are never
touched.

Not noticed: a save that can't be opened at all, and one whose new data
stands before old data of the same file (some of these pass the check). A
full disk shouldn't leave such a mixture, as writing over a file needs no
new space (`save_guard::tests::a_full_disk`).

### Earlier versions of a save

Every save in the save list says how many other versions of it the backups
hold: distinct contents of a file of that name, other than the current one,
newest first. Any of them can be put back, also into another slot.

### Restoring

A restore first backs up the current `state/` if it holds files of the kind
restored (saves, or settings and high scores): saves restored where there are
only settings, or the other way round, replace nothing worth a backup. The
message after it says whether the old state was backed up. It then writes
the chosen files over it: by default only the saves, optionally also settings, high scores
and deletion markers, or a single save under another slot's name. If the
game wrote the file in other case, that file is replaced. Files not in the
backup stay as they are.

Backups of a mod with worlds record the world they were made of (manifest
`world`). Restoring one of another world plays that world again first; if
it was deleted, its saves are restored into the world played, but never its
generated files.

### Export and import

Exporting copies the backup's ZIP. Importing a ZIP adds it as a new backup
of a profile, to restore from there:

- A BloogBase export keeps everything, if its manifest names the same game.
- Any other archive contributes the files that look like this game's saves,
  config or high scores, wherever they are inside, one per name. Its file
  name becomes the label. In a folder named like one of a mod's `saveDirs`,
  a file keeps that folder; the others restore like an older backup's.

### Import from a folder

The saves tab also imports from a folder, such as an old copy of the game or
a mod: the files lying directly in it that look like this game's saves,
config or high scores. A mod with `saveDirs` takes them from those folders
of a whole copy (the copy's root, where the game doesn't look, is left
out); a folder named like one of them is that part; for any other folder
the dialog asks which part its files go into, and nothing is restored
before. They are restored straight from the folder in the
same dialog as a backup, never kept as a backup of their own: the backups
list shows only what the player backed up. As with every restore, what the
profile had before is backed up first, if it is of the kind restored. For a mod with
variants or worlds, the saves go into the variant or world played, which
the dialog says, as they only fit their own.

### Removed

When a game or mod is removed, so are its profile's automatic backups. With
"keep saves", the player's own backups stay, and so do the backups made for
this and earlier removals (one that was declined when the profile came back
has nothing newer). This removal's backup is made even when the newest one
holds the same files. Without "keep saves", all of the profile's backups go. The remove dialog shows the
"keep saves" checkbox when the profile has saves, or backups it decides
about (the player's own and removal backups), and names what it keeps.
Automatic backups of profiles removed before this rule existed are removed
on start. A mod's removal backup also holds its worlds: the files of those
not played under `bloogbase-worlds/<id>/`, and the list of worlds in the
manifest (`worlds`), so restoring it when the mod comes back brings them all
back.

### Added again

When a game or mod is removed with "keep saves", the backup made then is
offered when it comes back: for a profile never played, the newest such
backup made before it was added. A mod must be the same mod (same id), a
game the same game in any version. Restoring moves the backup, and the
other backups of the removed profile, to the new one. Either answer is
remembered for that profile; a profile added again later is asked again.

## Notes

The Notes tab keeps one text per game, shared by all its versions, and one
per mod, shared by its variants and worlds (`notes.rs`, table `notes`). It
saves as the player types. Notes stay when the game or mod is removed and are
there again when it's added again; they are in no backup or export.

## Exporting a game or mod

"Export…" in a game's or mod's Options (`src-tauri/src/export.rs`) writes a
folder named after it into the folder the player picks (a game's with its
version in brackets when the library has more than one copy of it), "Name
(2)" when taken, first as `Name.part`, renamed when complete. Asked to, it writes the
same layout into one ZIP file instead, `Name.zip` ("Name (2).zip"), first as
`Name.zip.part`; each entry keeps its file's time as Info-ZIP's extended
timestamp (and as DOS time in UTC), files already packed (ZIP, PNG, AVI, …)
are stored:

- The main folder is what DOS sees as C: (as above): the mod's files (of the
  variant played) or the game's, with `state/` over them and its deletion
  markers applied, without BloogBase's own additions (CKPatch, CWSDPMI,
  unpacked executables), so the files keep their fingerprints. Optionally the
  game's files and those of the mod it's played over go underneath, as
  `compose` lays them, the base mod without its saves.
- `Variants/<name>/` holds each other variant's saves, and all its files
  where they differ from those of the variant played (by fingerprint, else
  by its root's files without saves and settings). `Worlds/<name>/` holds
  each other world's generated files and saves, named after the world, its
  seed or number. Settings stay in the main folder, as in the profile.
- Optionally `Screenshots/`, `Videos/`, and `Backups/` (in the main folder or
  in that of the variant or world a backup was made of), the automatic ones
  apart.
- Optionally (on by default) `Original download/`: what the mod keeps in
  `mods/<id>/source/`, its download and the further archives of its
  variants, "Original download (2)" where the mod has a folder of that name.
- `bloogbase-export.json` lists every file with its origin (game, base mod,
  mod, state, world, screenshot, video, backup), size and SHA-256, the mod
  as installed (index entry, source, recipe), the variant and world played,
  every world's seed and options, every backup's date, reason, variant and
  world, and the DOSBox override and custom patches. The player's
  notes stay out: they are personal.
- `BLOOGBASE.txt` (`export/info.rs`), always in English, tells a person
  what it is (name, game, authors, version, web link), how to start it in
  DOSBox (the recipe as a command line, the episode's program for a game),
  what has to come in first (the game's or base mod's files left out, the
  patcher BloogBase brings itself), the DOSBox override and what the
  folders hold, and ends with a footer naming BloogBase, its author and its
  website. It isn't in the manifest's files, so it never counts as a
  file of the game or mod; a mod with a file of that name keeps its own.
- Optionally (on by default) `dosbox.conf` (`dosconf::export_conf`), which
  DOSBox Staging and the original DOSBox 0.74-3 read by themselves when
  started in the folder: the defaults, the settings page's options and the
  player's own DOSBox settings merged, without what belongs to BloogBase's
  launch (mapper file, capture folder, window title), `joysticktype` (hidden
  only suits BloogBase's controller) and `language` (0.74 takes it for a
  file). What both read alike comes first, with `cycles = fixed N` beside
  `cpu_cycles` (0.74 has only `cycles`; Staging still takes it and then
  ignores `cpu_cycles`); Staging's own settings follow in a block 0.74 skips,
  with `autoexec_section = overwrite`. Its `[autoexec]` mounts `.` as C:,
  mutes OPL music where BloogBase does and runs the start command (the lines
  of a batch file DOS can't start for a space in its name), then `exit`.
  Beside a mod's own `dosbox.conf` it is `dosbox-bloogbase.conf`. The
  manifest names it (`dosboxConf`); like the note it isn't in its files.

A ZIP added (`export::unpack`) counts as an export when its manifest is at
its top or in its one folder there, as Explorer zips a folder; it is
unpacked into `cache/import/zip-<key>` once, used for the summary and the
import, and removed after the import (or when another ZIP is unpacked).

Adding the folder again (`inspect_dropped` finds the manifest first,
`import_export`) brings the game when the library has no copy (for a game's
export, of its version) and the export's files still make that game (a
mod's export lacks the game's files the mod replaced: then the mod waits
for a copy as when installing; a game's export that no longer makes its
game isn't imported), the mod (as
its index entry's download where the files fit, which then gets its other
variants as any install from the player's files does; else with the recipe
it was played with) on the copy of its game it fits (the summary's
`copies`, its version's first, then by `fit_rank`; the dialog's "Play with"
picks another, `ImportOptions.installId`), and into its profile the saves
of each variant (while
it's played) and world (each a new one, the one played made current),
settings, captures and backups with their dates, variants and (renumbered)
worlds. Files the game writes that the player saved in the folder after the
export count too. Before the import, the dialog brings what installing the
mod would (`useBeforeInstall`, shared with the add dialog): a free version
of the game it waits for, and the mod it's played over from the index
(`missingBaseMod.indexId`); one not in the index has to be added first. A
game or mod already in the library keeps its profile and its copy;
what it had is backed up before (`before-restore`). Where the export holds
the original download unchanged and it is the index entry's newest, the mod
installs from it as from the index, with every variant, the further
archives from the export too (`import_from_archive`), so nothing is
downloaded. Any other mod gets the download back into `source/` where it
keeps none, and its `archive_sha256` where it had none.
