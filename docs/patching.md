# Composing and patching

Before a mod starts, BloogBase builds the folder DOSBox mounts as drive C
below the profile's saves: the game, the mod below if any, and the mod's
files on top, plus whatever the start needs. The original files are never
changed; everything here happens in a disposable copy. The code is in
`src-tauri/src/compose.rs`, `ckpatch.rs`, `firing.rs`, `quicksave.rs`,
`custom_patches.rs`, `farewell.rs`, `patchfile.rs` and the `lzexe` module of `keen-graphics`.

## The composed folder

A profile gets one when it plays a mod, for Keen 1–3 when one-button
firing is on, for a game QuickSave fits, and for Keen 1, whose graphics are
unpacked in it. It lives
in `cache/composed/<profile>/`.

1. **Layers.** The install's game files, then the files of the mod it's
   played over (`extends`), then the mod's own (of a mod with variants,
   the variant played's folder), all with their folders.
   Names compare case-insensitively, as in DOS, so a mod's `level01.ck1`
   replaces the game's `LEVEL01.CK1`.
2. **Left out.** Archives inside a mod (`.zip`, `.rar`, `.7z`: extras,
   sources) are never needed by the game. The saves of the mod below are
   left out too: they're for the levels this mod replaces.
3. **Up to date?** A hash of every input's path, size, modification time
   and source, the recipe, whether firing is on, QuickSave, the custom patches, a run
   of only a level pack's new levels or a single one ([level-packs.md](level-packs.md)),
   and a version string (`composed v9`) is stored with the profile. Files are never changed in
   place, so that identifies them without reading them. If the hash matches
   and the folder exists, it's used as it is.
4. **Building.** The files are copied into a temporary folder, the steps
   below run there, and it then replaces the old folder. The new hash is
   stored.

The saves stay in the profile's `state/` folder above, mounted as an overlay
([dosbox.md](dosbox.md)), so rebuilding never touches them.

### Files a launcher left in `state/`

Some mods start through a launcher of their own that renames files on
every run: Keen Q's `KEENQ.COM` swaps `GEEL.PAT` and `GEEL3.PAT`, and
`LEVEL80.CKQ` and `LEVELX.CKQ`, and renames `KEEN2.EXE` and the patcher
while it runs. DOS writes each rename into `state/` like anything else, so
after the first run the profile holds copies, and deletion markers for the
old names, that hide the composed folder from then on. A mod update or
one-button firing would never reach the game.

So when the composed folder changes (its hash differs from the stored one,
or none is stored: a new profile, maybe with an earlier backup restored
into it, or one where a restore put back more than saves, which clears the
stored hash), `launcher_copies.rs` clears what the launcher left, for profiles whose
recipe runs a program: the files in the root of `state/` that the program
names as a whole file name, the deletion markers for those names, and the
`.OLZ` copy UNLZEXE keeps of an executable it names. Saves and the game's
other state files always stay, under any extension (Keen Q's
`CTLPANEL.CKQ` matches `CTLPANEL.CK2`). The launcher then starts as after a
fresh install. All of `state/` is backed up first ("Before refreshing the
mod's files", [saves.md](saves.md)).

What goes is decided by where a file comes from, never by its content: a
setting the player reset to the mod's default is byte for byte the mod's
file too. A launcher whose names can't be read (packed or computed) keeps
its copies, which is the old behaviour, not a loss.

Bump the version string when a change to these steps should rebuild every
composed folder.

## Keen 1's graphics unpacked

Every Keen 1 release keeps `EGALATCH` and `EGASPRIT` LZW-compressed and
unpacks them at each start ("Decompressing graphics, this may take some
time..."), which takes about four seconds at the 4000 cycles Keen 1–3 run
with. Keen 2 and 3 keep theirs uncompressed, and Keen 1's executable reads
them that way too when `EGAHEAD`'s flags say so: every release from the
November beta to 1.34 shows the same picture.

So where the flags in `EGAHEAD` (at byte 46, or 52 in the 64-byte header
of 1.32 and later) say compressed, both files are written to the composed
folder unpacked and the flags cleared (`vorticons::unpack` in
`keen-graphics`). That covers a level pack played over the game's own
graphics and a mod that ships them compressed. The names are the ones the
game opens, after what the patch file writes over them (as for covers,
[covers.md](covers.md)). Files that don't unpack to the size they claim stay
as they are, for the game to deal with. Unpacking is part of the hash.

## Unpacking for old patchers

Most Keen executables are packed with LZEXE 0.91. CKPatch before 0.9 only
patches unpacked ones and stops with "Did you remember to UNLZEXE the
executable?"; mods using it often left that step to the player. If the
recipe runs such a patcher (directly or from its batch file, recognized by
that message in the patcher), the episode's executables are written
unpacked, as UNLZEXE does.

The unpacker (`keen-graphics/src/lzexe.rs`) decodes the LZEXE 0.91 bit
stream into the load image and rebuilds the executable with a fresh header
and its relocation table, so DOS runs it like the original. The same module
gives the load image alone, which covers and the firing check read; PKLITE
1.x (Keen 4's special demo, Keen Dreams 1.0) is unpacked for reading only.

## A patcher for mods without one

Many mods ship only a patch file and expect the player to have CKPatch. A
mod with a patch file for its game (by `%ext`) and no patcher of its own,
renamed ones included, gets BloogBase's: CKPatch 0.10 for Keen 1–6,
KDRPATCH from the unofficial CKPatch 0.11.3 for Keen Dreams, unmodified
(`src-tauri/assets/ckpatch/`, `assets/kdrpatch/`). MultiMania's KDrPatch
0.9.0, bundled before, stopped at 12 of the 14 Keen Dreams patch files in
the mod corpus (`W` and `RW` values, `%tileinfo`); 0.11.3 reads them all.
Recipe detection already counts it ([recipes.md](recipes.md)).

### Adapting older patch files

CKPatch 0.10 reads some patch files differently from the versions they were
made for. Up to 0.9, a plain `%patch` value over `$FF` wrote just its low
byte; 0.10 stops with "Invalid numeric format" unless the value says `W` or
`L` (Robot Rebellion has `%patch $81D6 $1000`). So when the bundled patcher
is used, its patch files are rewritten: such values become their low byte,
as the older versions wrote them. The Rapid Pack's file, made for 0.5.1,
has two more things 0.10 stops at: quoted strings that go on over a line
(the line break becomes `\n`, the byte 0.5.1 wrote for it) and a second
`%ext` (left out). Other lines with quoted text, comments and everything
outside `%patch` stay as they are, and files are handled byte for byte,
since comments may be in any code page.

## A DPMI host

Programs built with DJGPP (recognized by `go32stub` in their first 2 KB) need
a DPMI host, which DOSBox doesn't have; Simulator Keen's level generator
stops with "no DPMI - Get csdpmi*b.zip" without one. If such a program is
in the root and no `CWSDPMI.EXE` is there, CWSDPMI r7 is added, unmodified
(`src-tauri/assets/cwsdpmi/`).

## Keen Dreams without LOADSCN.EXE

Keen Dreams v1.13 quits by running LOADSCN.EXE, which shows a farewell screen
from LAST.SHL. Mods that bring all their files but not that one (Commander
Keen Xmas 2010, Keen Dreams Plus, Keen Dreams Modette) would end with
"Couldn't find executable LOADSCN.EXE". Where it's missing, `farewell.rs`
turns the two jumps in `Quit` that lead there (`$39C3`, `$39C8`) to the
`exit(1)` before it, for every start of the profile. Not in other releases,
nor where a mod changes the place itself.

## One-button firing

Keen 1–3 shoot with Ctrl and Alt pressed together, which many keyboards
and players find awkward. With one-button firing on (settings page), Space
shoots and Enter opens the status window instead. The patch is KeenWiki's
"One button firing in Vorticons" for version 1.31. Keen 1 v1.32 and v1.34 and
Keen 2 and 3 v1.32 have the same code at other addresses, and the same patch.

### The patch

Per episode it changes three kinds of places in the load image:

- the two checks for the status window's key: Space becomes Enter,
- the six places where Keen checks both fire buttons before shooting: the
  two compares and the jump between them become a single compare of the
  Space key's state (and no-ops),
- one jump past such a check, which becomes no-ops.

Each place is stored as the bytes the release ships and the bytes the patch
writes (`firing.rs`, `EPISODES`).

### Only where it fits

Many mods already patch the controls this way, or change them otherwise.
So the patch is applied only where the code is still exactly as the episode
shipped it. To know that, BloogBase reads the executable as DOS would run
it:

1. **What runs.** From the recipe: the patch file of a patch recipe; the
   patch files a launcher program names (Keen Q's `KEENQ.COM` swaps them
   around, so each one counts), also in a packed program and under any name
   if they start with `%ext` (The Prisoner's Dilemma's `DILEMMA.EXE` puts
   its patch file together from `patch1.ck6` or `patch2.ck6`, which get the
   patch, and `patch3.ck6`, which doesn't and isn't checked). In a
   QuickBASIC program, code may follow a name without a gap (Keen -6's
   `KEEN-6.EXE`), so the length before the text says where it ends. Else
   the episode executable or patch files a batch file runs, or the
   executable itself. Names are found as DOS would, by their 8.3 alias too.
2. **What it changes.** For a patch file, the episode's load image is
   taken and the patch file's `%patch` and `%patchfile` writes are applied
   to it, as the patcher would for version 1.31 (sections for other
   `%version`s are skipped). `%patchfile` may take only a part of its file,
   `<offset> <file> [seek [length]]`, as in Shadow Jack.
3. **Judging.** If every place has the patched bytes, the game fires with
   Space already. If every place has the shipped bytes, the patch fits.
   Anything else means another version or a different change, and nothing
   is patched.

With several targets, one that doesn't fit stops the patch for all.

### Applying it

- **Patch files** get the patch's `%patch` lines added before their `%end`,
  in a `%version 1.31` section if they would come after one for a single
  version. The patcher then writes them with the mod's own changes.
  Five of the 32 different patchers installed mods ship (CK1PATCH of 9608
  bytes, CK2PATCH and CK3PATCH of 9021, KDRPATCH of 9657 and 17648) write
  nothing after a `%version` line but `%version all`, as of 2026-12-24.
- **An executable run directly** is written unpacked with the places
  patched. Only so for the later releases: CKPatch doesn't know them, so mods
  with a patch file need version 1.31.

With the setting on, the profile page says when the patch doesn't fit: a
mod that changes the controls differently, or a copy of another version. A game or mod that fires with Space already says so either way. The setting applies from the next start,
as it's part of the composed folder's hash.

## QuickSave and QuickLoad

F6 saves the running game in the last slot, named QUICK, and F9 loads it
again, with no menu and no questions (`quicksave.rs`, its
tables in `quicksave/patches.rs`, their assembly sources in
[`scripts/quicksave`](../scripts/quicksave/README.md)), the keys Commander
Genius uses (Omnispeak's F5 is Keen 1-3's save menu). The keys call the
game's own save and load code, so the result is an ordinary save: the save
list, its details and the backup before overwriting work as for any other.
DOSBox Staging has no save states, so this is the way there.

- **Keen 1-3 v1.31:** only on the world map, as the games' own menus. F6
  writes `SAVED9.CK1` (`.CK2`, `.CK3`); in a level it shows the game's
  "ONLY on the World Map" message. F9 loads it and starts the world map
  again, as after loading from the main menu. One patch source for the
  three; in Keen 3 the compiler made the function key check a table
  search, so the patch hooks in after it. The code sits in `InputInt`,
  which the games never call. The unused `SaveScreenshot` would be the
  obvious place, but 17 patch files of the mods we know write their own
  code there, and none touch `InputInt`.
- **Keen 1 v1.32 and v1.34, Keen 2 and 3 v1.32** (the Gravis and PSA
  releases, built with Borland C++ 2.0): as v1.31, at their addresses. In
  Keen 2 and 3 the compiler made the function key check a table search with
  the key in a local variable, so the patch hooks in after it and reads the
  key from there. CKPatch doesn't know these versions, so only an
  executable run directly gets the patch. The PSA releases are packed with
  PKLITE 1.05; `keen_graphics::pklite::unpack_exe` writes them unpacked
  with their relocations; load image and relocations match what `PKLITE -x`
  writes. Only the header differs: `PKLITE -x` also restores the linker's
  stamp after the header fields, so its relocation table starts later.
- **Keen 4-6 v1.4 EGA** (also Keen 4's FormGen release, whose code is the
  same): anywhere in the game. F6 writes slot 6, `SAVEGAM5.CK4` (`.CK5`,
  `.CK6`), which the game's own load menu lists as QUICK; F9 loads it at
  once. F6 no longer opens the control panel (F2-F5 and F7 still do), and
  F9 is no longer the boss key. The three share the engine code, so one
  patch source serves them at each episode's addresses. The code
  sits in `US_CenterSaveWindow` and `IN_ClearButtonLatch`, but in
  `VW_DrawSprite` instead of the place a mod has code of its own in: the
  first in Keen 4 (Episode 58 - The Ruin of Roib), the second in Keen 6
  (Commander Keen 14: Secret of the Sorcerer).
- **Keen 4-6 v1.4 CGA** (also Keen 4's FormGen release, whose code is the
  same) **and Keen 6 v1.5 CGA**: as the EGA versions, at their own
  addresses; the sources rebuild byte for byte, v1.4 with Borland C++ 3.0
  and v1.5 with 3.1. Patch files call the versions `cga-1.4` and `cga-1.5`, as
  those of the Composite CGA Editions do, which get the patch through their
  CKPatch 0.11.2. The bundled 0.10 doesn't know the CGA executables.
- **Keen 4 and 5 v1.4 GT** (the GT Interactive release): as v1.4. Built
  with Borland C++ 3.1 and its library, so the code and the C library's
  file functions sit elsewhere; the functions are the same. CKPatch doesn't
  know these versions, so only an executable run directly gets the patch.
- **Keen 6 v1.5 EGA** and its copy-protection-free build: the same, also
  built with Borland C++ 3.1; its `CheckKeys` has no stack frame, so the
  hook sits 3 bytes earlier. The build without copy protection differs only
  in the skipped check and a line of text, so one patch fits both.
- **Keen Dreams v1.93** (also the id Anthology release, whose executable is
  the same) **and v1.13** (the shareware release): anywhere in the game, as
  in Keen 4. F6 writes slot 7, `SAVEGM6.KDR`; F9 loads it without the
  "PAUSED" window the control panel's load leaves; F6 no longer opens the
  panel (F1-F5 and F7 still do). One patch source for
  both, at each version's addresses. KDRPATCH doesn't know v1.93, so only
  an executable run directly gets the patch there; v1.13's patch files get
  it when their patcher takes `RW` values (below), as the bundled one does.
- **Skater Squirrel's Cherry Cake Caper**: Keen 4 v1.4's, with a table of
  its own, as its patch file leaves only Esc in the key check and moves the
  panel's call. After every load from the panel the mod runs a routine
  against loading over and over, which may reset score and lives; F9 runs it
  too. Where the mod blocks the panel, F6 and F9 do nothing either.
- **Save the Quillsheep**: Keen 4 v1.4's code, with a table of its own for
  the hook. Its patch file overwrites the F1 check with NOPs, up to the F2
  compare after it, so F1 opens the panel; a jump keeps that.
- **The Grand Intelligence Gold**: v1.13's, but its patch file turns the
  F1-F7 test off, so that only Esc opens the panel. A table of its own puts
  the code in place of the Esc compare alone, and those keys stay off.
- **Return to the Shadowlands v1.8 and Atroxian Realm v1.4**, source mods
  (their own executables): as Keen 4 v1.4. Their published sources rebuild
  byte for byte with Borland C++ 3.1, which gives the addresses. Half of the
  code sits in `VW_DrawSprite`, as neither has `IN_LatchButtons`. The saves
  are written by the mods' own routines, Atroxian Realm's checkpoints
  included. Every version of a source mod needs its own addresses, so their
  other versions count as `ownExe`. Return to the Shadowlands doesn't align
  its structs, so its save header has 41 bytes instead of 42 and slot 6
  starts five bytes earlier; the test `source_mods` compares both with what
  the executables of source mods work out themselves. BloogBase 1.7.0 took
  it for 42 ([saves.md](saves.md#quicksaves-with-a-wrong-header)).
- **Keen Dreams Gold Edition of 2026-05-31 and 2027-01-02**, a source mod
  too: the same code at each one's own addresses, its source rebuilt with Borland C++ 3.0. F6
  writes slot 6, `KDGOLD5.SAV`. Only Esc opens its control panel, so the
  hook is just that compare. F9 was its boss key (a fake DOS prompt), which
  the patch switches off. Its other versions count as `ownExe`.
- **Operation Station Infiltration v1.4**: as Keen 5 v1.4, in its
  `OSI.EXE`. The source it comes with is Omnispeak's, which the other
  programs in its archive are built from; the addresses come from the Turbo
  Debugger information `OSI.EXE` still has. Its save header must hold Keen
  5's `PrintX` address (`9B9Fh`), not its own. v1.0 only has the Omnispeak
  build for DOS and counts as `ownExe`.
- **DarkAle's New Keen 5 Levelpack v1.1**: as Keen 5 v1.4, in its
  `RCK5.EXE`, which is built from the reconstructed sources. Its addresses
  come from its Turbo Debugger information too.
- **Revival of Bliss** starts whole games in folders of their own from its
  menu, `KEEN/` and `CRAIG/`, each Keen 4 v1.4 EGA with a patch file. The
  recipe (`play.bat`) doesn't tell what runs, so for a mod with `saveDirs`
  the batch files in those folders do (`quicksave::parts`), and each gets
  the patch; one that can't take it stops it for all. The epilogue isn't
  patched: the menu writes its files into `FUTURE/` during the session, once
  the password is entered. F6 and F9 do there what they do in the mod, and
  no notice says so.
- **Foray in the Forest v2.0 and v2.0a**: the mod has QuickSave (F5) and
  QuickLoad (F9) of its own, for the slot last used and with its own rules:
  saving in a level costs a life, except on Easy, and isn't possible on
  Expert. So the patch only makes F6 do the same as its QuickSave key, in
  both game programs its menu `FITF.EXE` starts (`quicksave::runs`). A
  player who puts QuickLoad on F6 in the mod's menu gets that instead. The
  status is `modsOwn` then, and F9 without a QUICK save shows no notice, as
  the mod loads the slot used last or opens its own menu.

On Windows, "Game saved" shows for 3 seconds over DOSBox's picture
whenever the game writes a save, by QuickSave or from its own menu,
and for 7 seconds "Saving failed" when it's incomplete ([saves.md](saves.md#incomplete-saves);
`notice.rs`), as DOSBox Staging draws nothing it's told to. The app
looks at the profile's saves in `state/` four times a second, in the
root and the mod's save folders, under the names the profile's game
uses (`saves::profile_game`). The notice is a window of its own
(`notice.html`, `src/notice.ts`): see-through, laid over DOSBox's
picture area, never focused and click-through, so the game keeps every
key. It sits in the corner of the 4:3 picture, off the black bars of
fullscreen, slides in from the right and lifts as it fades out. F9 with
no QUICK save says "No quicksave available" there, as the patch then
does nothing, also where the game couldn't load anyway, such as its
menus: the app looks at the key every 25 ms while a window of DOSBox
has the keyboard (`GetAsyncKeyState`). DOSBox presses a controller's F6
and F9 inside the game only, so the app reads View, LB and RB itself
(`pad_buttons.rs`): Xbox controllers through XInput, PlayStation ones
through Raw Input, both also in the background. In Keen 4-6 and Keen
Dreams, where View+LB held types letters, only a press under 400 ms
counts, so naming the first save doesn't bring the notice up. The same
window says "Screenshot saved" for a new PNG in the capture folder
([captures.md](captures.md)), "Video recording started" for
a new AVI there and "Video saved" once DOSBox has filled in its header,
which holds zeros while it records (a new file because the picture's size
changed doesn't count), and, for 7 seconds, that a
controller connected after the start needs the game started again
([controller.md](controller.md)), which `watch_for_late_controller`
sends it over a channel. The window has no capability, so its page can't
call the app. The settings page can turn all notices off
(`games.notices`, on by default; offered on Windows only), from the next
start of a game: then there's no window and nothing is watched.

Where the patch can't go in, F6 and F9 (and View+RB and View+LB) say
"Quicksave isn't available in this mod" (or "in this version") there
instead, and the profile page says why (`profile_quicksave`,
`QuickSaveNote`). `quicksave::status` tells the reasons apart:

- **`otherVersion`:** the game's executable is a release, but one there's
  no patch for (`original-images.json`).
- **`ownExe`:** the executable run is no release, or one changed where the
  patch goes: a mod's own engine, a changed executable or a starter.
- **`modPatches`:** the executable below the mod's patch file fits a patch,
  but the patch file writes where it would go.
- **`oldPatcher`:** the patch needs `RW` values the mod's patcher can't
  take, and the bundled one isn't known to stand in for it (below).
- **`unknown`:** what the recipe runs can't be told, such as a batch file
  that starts neither the game nor a patcher.

The page judges the profile's files as they are; the notice judges what
was composed for the start, so it also sees a player's custom patches in
the way.

The code was written against the reconstructed sources of the games
(`TLINK /m` gives the addresses) and lives in functions the version never
calls; a jump where the game checks its function keys leads to it. Each
place is stored as shipped and as patched, and the patch goes in only where
the code is as shipped, judged as for one-button firing, which goes in
first. There's no setting.

New far calls into another segment need their segment word relocated:

- **Patch files** get them as `RW` values, which CKPatch relocates; lines
  hold at most 96 values, as CKPatch stops at longer ones ("Parameter is
  too long"). `patchfile.rs` reads `RW` and `RL` values too, as written at
  segment 0. CKPatch takes them from 0.10 on; KDrPatch 0.9.0 and a few
  other patchers mods ship stop at them, and the mod wouldn't start. So a
  patch file gets these lines only if the patcher that runs it is one known
  to take them (by SHA-256: the bundled ones, 0.11.x, and those found in
  mods). For older patchers whose mods start the same with the one
  BloogBase brings (`STANDS_IN_FOR`: CKPatch 0.5.1 and 0.9.0, MultiMania's
  KDrPatch 0.9.0, each mod that ships one checked in DOSBox against its own
  patcher), the composed folder gets the bundled patcher under the old
  one's name, and the patch file is adapted to it as for a missing patcher
  (`ckpatch::as_older_versions`). Any other patcher is left alone with its
  patch file, and QuickSave counts as not available.
- **An executable run directly** is written unpacked with a new relocation
  table: entries inside the patched places go, the new segment words are
  added.
- **A patch file made at every start** isn't there yet when the folder is
  composed: Keen 1 Randomiser's `RANDKEEN.EXE` writes `RNDKEEN1.PAT`, then
  its batch file runs the patcher. If a batch file runs a program of the mod
  before the patcher and the patch file is missing, the patch goes into the
  episode's executable instead, which the patcher then loads. Worlds kept
  from before get it too. BloogBase can't tell what such a program will
  write; the Randomiser's source and its patch files for several seeds stay
  clear of the patch. Only for patches without far calls (Keen 1-3).

## Custom patches

A player can enter patch file lines for a game copy in the "Settings"
tab of its profile page (`custom_patches.rs`). They're stored with the install
(`installs.custom_patches`), never exported, and go into the composed folder
of the game and of every mod played on that copy, after one-button firing
and QuickSave, so they come last. A copy with custom patches is composed even without a
mod. BloogBase ships no patches for this field and doesn't look for
particular ones.

- Only for versions with a `patchVersion` (or a `repackaged` build of one);
  other versions get no field.
- `%ext`, `%end` and `%version` are refused when saving, with the line:
  BloogBase writes them itself. So are offsets and values of `%patch` and
  `%patchfile` lines the patcher wouldn't take: CKPatch 0.10 reads every
  line, also in sections for other versions, and stops at the first bad one
  ("Invalid numeric format"), which would stop every mod on the copy.
  Checked in DOSBox Staging with Keen 4 v1.4: a trailing `%version 1.4`
  section in a patch file without sections of its own applies, and a bad
  value in a `%version 1.0` section stops the patcher too.
- **Patch files** of what the profile runs (the same targets as one-button
  firing) get the lines before their `%end`, added as one-button firing's
  are. Only where the mod brings an episode executable whose load image
  isn't the copy's do they get a `%version <patchVersion>` section in any
  case, so the patcher skips them on another version. Words and longs
  (`$0203W`) are written as single bytes: 9 of the 32 patchers, CKPatch
  before 0.10, stop at them. `RW` and `RL` values stay, and stop those.
- **The episode's executable run directly** (the game itself, or a mod
  without a patch file) is written unpacked with the lines' `%patch` and
  `%patchfile` writes. Lines with other directives can't be applied that
  way, and an executable BloogBase can't unpack (PKLITE) can't be patched:
  then nothing is applied.
- **A program of the mod's own** is left alone.

The game's "Settings" tab says when its own start skips them; a mod's says
whether it gets them, with a link to the game copy. The text is part of the
composed folder's hash, so a change applies from the next start.
