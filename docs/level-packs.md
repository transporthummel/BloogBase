# Level packs

A level pack is a mod that brings new levels and little else. BloogBase
labels them on their library card and page, groups them under "Level packs"
when the library is grouped by type, and for Keen 1-6 can start only their
new levels ("New levels").

## Telling a level pack

After a mod is installed or updated, BloogBase compares its files with
the layers below it: the game copy and, for a mod played over another
(`extends`), that mod (`insight/files.rs`). Each changed file and each patch
line counts in one of five kinds:

- **levels:** Keen 1-3's `LEVELnn.CKx`, Keen 4-6's `GAMEMAPS` and
  `MAPHEAD`, Keen Dreams' map file;
- **graphics:** `EGAHEAD`, `EGALATCH`, `EGASPRIT`, `FINALE`, the `PREVIEW`
  screens, Keen 4-6's `EGAGRAPH` and friends;
- **sound:** `SOUNDS`, `AUDIO` files;
- **texts:** `STORYTXT`, `HELPTEXT`, `ENDTEXT`, and patch lines that only
  change texts;
- **program:** an executable of its own, and `%patch` lines that change
  code.

A file a patch loads counts as what it's loaded as (`%gamemaps
custmaps.ck4` is levels). Files identical to the game's own data files
count as nothing, as do readme viewers, editors and other files no game
reads.

A mod is a level pack when it changes levels and nothing but texts
besides. Two exceptions:

- Patches that only change the rules, such as items and ammo taken away
  after each level, lives kept, or cheats off, are listed in
  `RULE_PATCHES` and count as nothing (the Keen 1 and Keen 2 Level
  Competitions, Lego Levels).
- A few packs bring the mod they're played with instead of going over it,
  so their files count as a mod's. They're known by their KeenWiki page
  (`DECLARED_LEVEL_PACKS` in `insight/stored.rs`).

What a mod changes is kept with it in the database (`contents_json`). It is
found again when the mod moves to another copy of its game, for the mods
played over one that changed, and for every mod once `insight::files::VERSION`
goes up. Installed mods without it are classified in the background after
the app starts. `docs/testing.md` has the checks over all installed mods
and over the index.

## New levels

A level pack for Keen 1-6 that passes the checks below gets Play as a split
button, on its page and its library card. Play's main half, "New
levels", starts only the new levels; the arrow offers "All levels" (the
usual start) and the mod's other variants. A line under the play row says
what it does. When the start can't be planned any more (the pack or the
copy below it changed), the start fails with a message to play all levels
instead.

The run is written into the launch's composed folder
([patching.md](patching.md)), after the custom patches; its fingerprint goes
into the folder's hash, so switching between new and all levels rebuilds it.
Saves stay the profile's: a save from such a run, loaded in a usual one,
shows the skipped levels open.

### Keen 1-3: the world map with the others done

The game keeps no "done" on the world map: each time it reads the map, it
erases the level number of every done level's entrance and puts the "done"
tile there. BloogBase writes the same into the topmost world map
(`LEVEL80.CKx`, the pack's own or the game's) for every level the pack
doesn't change. The player picks "New Game" and finds only the new levels
open. There's no save to load.

- **The run's levels** are the entrances on the world map that Keen
  reaches from the start, found as the game moves him (`new_levels/reach.rs`):
  over the tiles' walls, with done levels opening the way, through Keen 1's
  teleporters and secret exit and Keen 3's teleporters and Messie. Some
  packs redrew only the map's tiles and left the original's level numbers
  in it; those levels aren't reached and don't count.
- **What stays open:** the pack's levels, and in Keen 1 a level whose
  secret exit leads to one of the pack's when none of the pack's own levels
  leads there. An old level Keen reaches only through the pack's own secret exit
  isn't one to skip.
- **The pogo:** Keen 1 starts with it when a level written done holds it
  and no open one does, unless level 1 is the only open level. That's a
  patch of the new game's start value, from a table per release
  (`new_levels/release.rs`); Keen 2 and 3 start with the pogo anyway.
- **Where Keen starts:** by the nearest of the pack's levels, if he still
  reaches every open level from there; else where the map starts him.
- **No ending given:** the run ends only where its open levels give the
  ending themselves (Keen 1: all four parts; Keen 2: as many cities as the
  program asks; Keen 3: level 16). Otherwise the map ends up all done.
  The high score is entered on "Quit to Title" anyway.

The first start shows a dialog: that it takes "New Game" in the game, how many
levels are new, that the others are done, whether some stay open for a secret
exit, where Keen starts, and whether he has the pogo. "Details" on the page
opens it again, with the levels' numbers. A "Don't show this again" box, ticked by default, is kept per
pack on this device (`bloogbase.newLevelsShown`) once the game starts.

It's offered when:

1. the mod is a level pack, and over another mod, that mod's levels are
   the old ones;
2. one program runs and its executable is a release in
   `new_levels/release.rs` (by the SHA-256 of its load image, so an
   unpacked copy is known too; not Keen 1's November beta);
3. the world map reads (a size a few bytes short is filled with 0);
4. the pack changes some, but not all, of the reached levels;
5. the pogo patch, where it's needed, can be applied: through a patch file
   it goes in as one-button firing does ([patching.md](patching.md), "Applying
   it"); an episode executable run directly
   must be LZEXE-packed, as for custom patches;
6. no patch of the mod or the mod below writes to the pogo's start value
   or changes how done levels are marked.

The "done" tiles and the tile info that tells items and secret exits are
read from the program as the run patches it, since some mods change them.

### Keen 4-6: one level on its own

Keen 4-6 keep done levels and items outside the world map, so a map
written like Keen 1-3's wouldn't do. Instead one new level starts on its
own: the game's `/TEDLEVEL n` and a difficulty (`easy`, `normal`, `hard`)
follow the command. Every start opens a dialog to pick the level, by number
and the name the game shows, and the difficulty, with the pack's last
choice picked (at first its first level and Normal; kept on this device,
`bloogbase.lastLevels`). Levels without an entrance on the world map are
marked so. Enter starts the level picked. To go on with a save, the dialog points to
"All levels".

`/TEDLEVEL` was made for TED5, the level editor: after the level the game
runs `TED5.EXE` and hangs. The run patches the game:

- where the release has them as built, the level ends like a game, with
  the high scores, and the game goes on to its title loop
  (`galaxy::Ending`);
- else, and on Quit from the menu, the game exits to DOS right after
  `ShutdownId()` (`mov ax,4C00h; int 21h`).

Some mods take out the call that shows the text screen at the start, which is
also what reads `/TEDLEVEL`. For those the level's number is written into the
program too, where the title loop looks for it
(`galaxy::without_argument`).

The exits come from a table per release (`galaxy::RELEASES`), found by the
SHA-256 of the unpacked load image (`REWORDED` lists programs that differ
from a release only in texts or in the tables of what is where in the data
files); through a patch file they go in
as one-button firing does.

Offered are the levels the pack changes (from `MAPHEAD` and `GAMEMAPS`, per
map, against the layers below), but not:

- the world map, the high score level (Keen 4: 19, Keen 5: 15, Keen 6: 18,
  or where a mod's patch moves it, `galaxy::high_scores`) or maps past the
  game's 25 levels;
- a level the program has no name and entry text for (the game would
  crash: Keen 4 and 6 from 19 on, Keen 5 from 16 on);
- a copy of a level of the game or of another of the pack's (an author's
  backup, an original level under a new number);
- a level off the world map named like a new level on it (an author's
  draft).

The pack must leave at least one level on the world map unchanged, or have
a level the map doesn't lead to. The arguments reach the game from the
patcher or the episode itself, or through a batch file that runs one of
them: in the launch's copy, `%1 %2 %3` go after the patch file or episode
on those lines, before any `-nowait`, at which the game stops looking for
`/TEDLEVEL` (`galaxy::batch_with_args`). A menu program can't pass them on,
so a mod started by one gets no "New levels".

#### Any level, from "What's inside?"

"What's inside?" starts the levels of every Keen 4-6 game and mod the same
way, not only a level pack's new ones: a Play button beside each level in the
list opens a dialog with the difficulty (Normal at first); the one below its
map starts it on the difficulty shown there, and asks only where several
characters can play it or the map shows none. `new_levels::any_level` says which: every level
that the program has a name and entry text for, whether changed or not. Level
0 is one in mods without a world map (docs/saves.md); a world map isn't
offered, as the run would end on going into its first level. Nor is a level
without a Keen, an author's unfinished one, where the game shows a black screen
and hangs: none of the info plane's values puts him there (1 and 2, 3 as on the
world map, in Keen 4 also 42, swimming) or leads to code of the mod's own,
which may (Buried in Oblivion's level 18; `Spawns::may_be_keen`). The
high score level is one too, if its map has a Keen. Keen 4 has no texts for
it, nor do Keen 5 and 6 where a mod moves it past their last level (null
pointers, which a patch can't fill in, as DOS sets the segments), so for that
start alone the three places that read them take those of the last level with
some, rewritten with Keen 6's (`galaxy::scores_texts`); where a mod changes
one of them, the level isn't offered. The program must pass the same checks as above (a known
release, the exit's spot left alone, no menu program, an executable run
directly not packed with PKLITE), and mods that generate their levels are
left out. Starting a level pack's new level takes this way too, so the
composed folder is the same for both. A game alone gets a composed folder
for such a start; the next usual one runs from its own files again, or
rebuilds the folder.

Keen 1-3 have it too, by a way of their own (`new_levels/vorticons.rs`): their
releases can't start in a level, so the launch's copy gets a patch of 32
bytes. A new game is set up as ever, but the title is skipped, and the world
map, shown for a moment with the "Keens left" window, goes into the level.
A level lost starts again until no Keens are left; a level done, "Quit to
Title" and the last Keen lost lead to the high scores and then to DOS,
in Keen 2 after the Earth's end where the game shows it, in Keen 3's level 16
after the ending. The level's number is written into the program, so each
level is a composed folder of its own. In Keen 1 so is the pogo, which the
dialog asks for (ticked at first) in place of the difficulty; Keen 2 and 3
have nothing to ask and start at once.

The code goes where such a run never gets: the title's loop and the wait
with the window open. One-button firing and QuickSave use neither
(`beside_quicksave_and_firing`), and `DemoLoop`'s call of `WorldMap` stays,
since QuickLoad knows it by its address. It takes the releases QuickSave
does, v1.31, v1.32 and Keen 1 v1.34, which have the same code at other
addresses (Keen 1 v1.32's text at the start, which waits for a key, is
skipped; those packed with PKLITE are written unpacked), one program (through
a launcher as well), a mod that leaves those places alone (it may take out
the wait or change the sound of going in). The game keeps only levels 1 to 16
as done, mods with the common patch for 32 levels, which keeps "done" in a
byte per level instead of two, 1 to 32; a higher number would be written into
Keen's lives and what comes after them. Nothing in such a run needs it, so a
level above that isn't written down as done. Where a mod writes it down in
some other way, only levels 1 to 16 start (`Release::last_kept`).

Some source mods, programs of their own, have it too
(`new_levels/source_mods.rs`). Each version needs addresses of its own, so
their older ones start no levels:

- **Atroxian Realm v1.4** still takes `/TEDLEVEL n`, but goes on to the world
  map after the level. In the launch's copy its game loop leads to the high
  scores and back to DOS instead, after a level done, "Exit to Krisle" and
  "Game Over!". Level 15 ends with Atroxus' talk and doesn't go on to
  level 17. It reads no difficulty from the command, so that is written into
  the program. Levels 1 to 25; the maps after them are leftovers.
- **Return to the Shadowlands v1.8** has Keen 4's code, so it takes the same
  arguments and the same writes as Keen 4, at its own addresses. Levels 1 to
  20, 19 being the high scores.
- **Keen Dreams Gold Edition of 2026-05-31** reads no level from its command.
  Level and difficulty are written into its title loop, much as in Keen
  Dreams, and the two waits for a key at the start are skipped. A level
  done, and "Exit to the Land of Tuberia" after a lost one, lead to the high
  scores and then to DOS. The end of a game also turns the night mode off,
  which the settings keep; such a run leaves it alone. Levels 1 to 46, from
  23 on those of the night mode; its difficulties "Keen" and "Grand" aren't
  offered.
- **Foray in the Forest v2.0 and v2.0a** has `/TEDLEVEL` only in its
  developers' builds. The launch goes past its menu to the program last picked
  there (`LAUNCHER.CFG` in `state/`), Xky's Keen without a choice, with
  `NOWAIT`, which skips the waits for a key. Level and difficulty are written
  into its title loop. A level done, "Exit to World Map" and "Game Over!" lead
  to the high scores and then to DOS, without the offer to continue. The
  Temple of Doom and the Pink Cave's secret don't go on to the next level; the
  Magic Forest does go on to the Pink Cave, its second half. Levels 1 to 26,
  21 being the high scores. Its maps from 33 on are the same levels for Easy
  and Hard: the game takes them by itself, so they have no start of their own.
  "Expert" isn't offered. The very first start of the mod shows its news page
  before the level.
- **DarkAle's New Keen 5 Levelpack v1.1** has Keen 5 v1.4's code, so it takes
  the same arguments and the same writes as Keen 5, at its own addresses.
  Levels 1 to 15, 15 being the high scores.
- **Operation Station Infiltration v1.4** still takes `/TEDLEVEL n`, but goes
  on to the world map after the level and reads no difficulty, so that is
  written into the program. A level done, also one with a fuse, leads to the
  high scores and then to DOS; so does "Exit to Omegamatrix" after a lost one,
  by way of "Game Over", which, as in the mod, enters no score. The addresses
  come from the symbols in `OSI.EXE`, as its source is Omnispeak's. Levels 1
  to 19, 19 being the high scores; 15, Keen 5's, is a level here. v1.0 runs
  Omnispeak and starts none.

The Prisoner's Dilemma v1.1 and v1.0 run Keen 6 v1.4 from a menu that asks who
plays, Keen or Rick, and puts the patch file together from `patch1.ck6` or
`patch2.ck6` and `patch3.ck6`. The launch goes past it
(`new_levels/characters.rs`): it puts them together the same way, as
`ONELEVEL.CK6`, with what Keen 6 needs for a level, and runs the patcher with
`/TEDLEVEL n`. The dialog asks for the character too. Levels 1 to 18, 18 being
the high scores; 9, 14 and 15 only as Rick and 8, 11 and 13 only as Keen, as
they are made for one of them: Rick starts five tiles higher, so in Rick's
levels Keen would start in the ground.

Keen Dreams v1.13 and v1.93 have it like Keen 1-3 (`new_levels/dreams.rs`),
as v1.0 ignores `/TEDLEVEL` and 1.13 starts through a menu that doesn't pass
arguments on. The dialog asks for the difficulty. The code goes into the
title's loop, around the segment words DOS relocates there, and leaves
QuickSave alone (`beside_quicksave`). The text screen no longer waits for a
key, as in Keen 4-6. KDREAMS.EXE runs itself, not START.EXE, whose check in
`main` is patched out. A level done leads to the high scores and then to DOS;
so does "Exit to Tuberia" after a lost one, by way of "Game Over". v1.13 ends
with LOADSCN.EXE's farewell, where it's there
([patching.md](patching.md#keen-dreams-without-loadscnexe)). A mod may
change the title and a new game's start values, but not those ends: The Grand
Intelligence Gold, which has no world map, and Keen Meets the Meats do.
