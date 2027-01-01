# Changelog

## Unreleased

### Features

- The page of a game or mod leads to "What's inside?": its levels and, for a mod, which are new and what else it changes.
- "What's inside?" shows small pictures of the levels, the whole one when you pick it, and the tiles the levels are built from.
- "What's inside?" shows the characters, items and pictures a mod has of its own.
- "What's inside?" counts the sounds and pieces of music, and how many of them are the mod's own.
- "What's inside?" plays the music and sounds of a game or mod, also the music of Keen 1-3 mods, Keen Dreams Gold Edition and Operation Station Infiltration. Music repeats until stopped.
- "What's inside?" exports the music and sounds of a game or mod as WAV files to a folder.
- "What's inside?" lists Keen, the enemies and items with their pictures, and how many there are in each level, in Keen 4-6 on the difficulty shown. Items that give the same but look different are listed one by one.
- "What's inside?" shows the enemies and items of Atroxian Realm, Foray in the Forest, Keen Dreams Gold Edition, Return to the Shadowlands, Operation Station Infiltration and DarkAle's New Keen 5 Levelpack too, though they have programs of their own.
- "What's inside?" marks a mod's levels that aren't on its world map, and leaves out those left over of the original game.
- "What's inside?" shows the levels of the current world in mods that generate them, with its name or seed.
- "What's inside?" names the common patches a mod makes to the game's program, with links to KeenWiki.
- "What's inside?" exports pictures of all levels in original size to a folder.
- "What's inside?" exports pictures of the characters and items of a game or mod to a folder.
- "What's inside?" shows the levels with Keen, enemies, platforms and items, in Keen 4-6 for each difficulty, and exports pictures with them too.
- "What's inside?" starts single levels of Keen 1-6 (in Keen 4-6 even the high scores), Keen Dreams and most of their mods on their own, in Keen 1 with the pogo if you like, in Keen 4-6 and Keen Dreams on the difficulty you pick.
- The page of a game or mod has a Notes tab for your own notes, shared by all its versions, variants and worlds.
- Players without a GitHub account can write an email to bloogbase@transporthummel.de, from About and with a bug report.
- Esc or B/Circle on the controller calls off a game's start while BloogBase waits for DOSBox.
- Moving through BloogBase with a controller plays short retro bleeps, and a jingle when a game starts; Settings > Controls sets their volume or turns them off.

### Improvements

- Saves of Keen 4-6, Keen Dreams and their mods say which level they are in.
- One-button firing works in Keen 1 v1.32 and v1.34 and in Keen 2 and 3 v1.32 too.
- The notes that one-button firing or quicksaves don't work in a version are shorter, worded alike and lead to a version where they do.

### Bug Fixes

- While a game starts, the notice window over it no longer takes the keyboard from BloogBase's window.
- "New levels" gives Keen the pogo in Keen 1 level packs with an old patcher too.
- Custom patches work in mods with an old patcher too.
- Quicksaves and one-button firing work in The Last Moon.
- Quicksaves of Return to the Shadowlands load from the game's menu too, and F9 loads a save made there in slot 6. Older quicksaves are repaired at the next start.
- Commander Keen Xmas 2010, Keen Dreams Plus and Keen Dreams Modette quit without an error message about LOADSCN.EXE.

### Misc

- Updated zbus on Linux for a security fix (RUSTSEC-2026-0724).
- Updated dependencies, among them Tauri 2.13.1.

## 1.7.0 (2026-12-17)

### Features

- Quicksaves: F6 saves the game at once and F9 loads it again, in Keen 1-6, Keen Dreams and most mods.
- Controller: Quicksave with View+RB/Share+R1, quickload with View+LB/Share+L1.
- The page of a game or mod says whether it supports quicksaving.
- On Windows, saves, screenshots and videos get notifications over the game.
- Games sound as if from speakers in a room (can be turned off in the settings).
- An incomplete save, as on a full disk, is noticed and repaired.
- All settings can be reset at once.
- Mods that aren't from the mod list can be renamed.
- Game pages link to KeenWiki, and those of Keen 6 and Keen Dreams to their original scanned manual.
- A series' page describes the series and links to KeenWiki.

### Improvements

- Keen 1-3: The controller's save menu is now on View+L3.
- Ctrl+F9 no longer quits DOSBox, so F9 also loads while jumping.
- Keen Dreams mods get KDrPatch from CKPatch 0.11.3, which reads more of their patch files.
- Keen 1-3: The new levels dialog starts with choosing "New Game".
- Keen 4-6: Picking a new level starts with the level and difficulty played last.
- A level pack's page says "New levels" on its button, as its card does.
- The page of a mod waiting for its game shows how to get the game.
- Adding a mod's missing game looks on Steam and GOG first.
- Only the last dialog before a game starts says "Play".
- Tooltips name the keyboard shortcuts.
- The export dialog names the DOSBox config file it adds.

### Bug Fixes

- Patch files with comments are read as CKPatch reads them.
- Searching the library keeps a series' parts together.
- The Prisoner's Dilemma: Rick's saves are listed and backed up.
- The new levels dialog shows again after a start cancelled at the controls.
- The library no longer points to Discover when all mods are installed.
- Screen readers read buttons as they're labelled.

### Misc

- Updated dependencies, among them Tauri 2.13.0.

## 1.6.0 (2026-12-10)

### Features

- Mods that bring only new levels are labelled level packs, and grouping the library by type shows them apart.
- An export can bring a DOSBox config file that automatically starts it with your settings.
- Added support for incomplete level packs that only replace some levels and keep the rest from the original game.
- Keen 1-3: Option to play only the new levels, the old ones count as done, and Keen starts by the nearest new one.
- Keen 4-6: Choose which new level you want to play. The game ends when it's done.
- Added Keyboard shortcuts (⌘ on macOS): Jump to the search using Ctrl+F/⌘+F
- Open the library, Discover and Settings with Ctrl+1/⌘+1, Ctrl+2/⌘+2 and Ctrl+,/⌘+,.

### Improvements

- Keen 1 and its mods start about four seconds sooner, without "Decompressing graphics".
- A grouped library can collapse and expand all its groups at once.
- The keys shown before a game's first start and on its Controls tab lead to the keys for all games in Settings.
- A mod waiting for its game offers "Add game" on its library card, which adds just that game.
- Renamed the button beside the KeenWiki link to "Check link", so it no longer reads as a search.
- After setup, the library points to all the mods in Discover until you first go there.
- The screenshot and video viewer has a close button.
- A game or mod opened from its series' page leads back to the series, not the library.

### Bug Fixes

- On a series' page, the bonus parts' cards are no longer bigger than the episodes'.
- Removed the ability to choose your own DOSBox: It is confusing to users and won't keep it up to date.

### Misc

- Updated dependencies, among them serde_json for security fixes (RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659).

## 1.5.0 (2026-12-03)

### Features

- Mods of a series show the series' title and which part they are.
- Added the ability to navigate through parts of a series.
- Each series has a page with all its parts in order.
- Both searches now find mods by their series, and the library can be grouped by series.
- "Export…" copies a game or mod with its saves into a folder or ZIP file that plays without BloogBase.
- Adding such an export to BloogBase imports it again, saves included.
- A game's copies, such as the full version, the shareware and a demo, show as one game with its versions.

### Improvements

- Removing a game or mod offers to export it first.
- Screenshots and videos of all of a game's versions show together on its page.
- The library's groups fold away by their heading.
- Updated DOSBox Staging to version 0.83.1, a bug fix release.
- BloogBase updates a DOSBox Staging it installed by itself and leaves the player's own alone.
- DOS messages, such as an error after a game, are in German when the app is.
- In the Variants and Worlds tabs, a click on a variant or world makes it current without playing.
- Keen 1–3's one-button firing note says when the copy isn't version 1.31, and leads to that version when the library has it.
- "N variants" on a library card or a page opens the Variants tab.
- With the controller, left and right change number fields.
- A level pack over a mod that needs no game now plays without the game too.
- Sizes are shown in KB at the least ("0.7 KB" instead of "711 byte").

### Bug Fixes

- Games set to joystick no longer read an unmoving joystick while a controller is connected.
- On Windows, adding games, installing mods and starting games no longer fail while a virus scanner holds a file.
- Without a network connection, buttons no longer stay greyed out and pages no longer stay empty.
- A mod added by hand over a mod installed with the free shareware now goes on that shareware too.

### Misc

- Updated dependencies, among them Tauri 2.12.7.

## 1.4.0 (2026-11-23)

### Features

- Mods with several ways to play, such as difficulty levels or other graphics, install all of them as variants.
- The first Play asks which variant to play, and the arrow beside Play starts the others.
- The new Variants tab lists a mod's variants, each with its own saves.
- Mods that make new levels at every start (Keen 1 Randomiser, Simulator Keen) keep each set as a world with its own saves.
- "New world" starts one from a seed and the randomiser's options, and the new Worlds tab lists every world.
- Discover's filters are buttons instead of drop-downs, and several can be picked at once.
- The Saves tab imports saves from a folder, such as an old copy of the game.
- On the controller, R3 takes a screenshot and View+LT starts or stops a video.
- Library cards of mods with variants or worlds have the arrow beside Play too.
- A game's page shows a description, its developer and the release date of its version.

### Improvements

- Removing a game or mod says how many screenshots and videos go with it and can copy them first.
- The Screenshots and Videos tabs can copy them to a folder.
- Mods that KeenWiki calls Alpha, Beta or Abandoned are marked so.
- Revival of Bliss starts its own menu and keeps the saves of Keen, Craig and the epilogue apart.
- Restoring saves makes an automatic backup only when there is something to replace.
- The saved games line on a library card shows only when there are saves, and opens the Saves tab.
- Tabs that don't fit a narrow window go into a "More" menu.
- The menu beside Play is now called "Options", and the "DOSBox & patches" tab "Settings".
- Long descriptions are cut to three lines with "Read more", so Play and the tabs stay in view.
- "Runs on …" under a mod leads to the game's page.
- In a wide window, the Controls, Variants and Worlds tabs use the whole width.
- A game's page without a README opens on its Saves tab.
- A folder or ZIP with a mod and its game offers the game only when the library has no copy of it.
- A mod from the mod list is recognised in the player's own files, even unpacked or repacked, and installs as that entry.
- Mods added by hand or from KeenWiki become the mod list's entry when it has them.
- Updates of mods from the mod list show on their page by themselves, with an "Update" button.
- Mods from the mod list can no longer be replaced with a local copy; another version installs alongside.
- Updating a mod while it runs waits for the game to end.
- Mods from the mod list take over changes to their entry, such as a fixed name, without an update.
- Discover shows the recommended mods under a heading of their own instead of a badge on each.
- Text fields no longer check spelling.
- The library's search keeps up in a big library.
- With one-button firing on, a page says why it stays off there.
- Removing a game names the mod played on it.

### Bug Fixes

- Moving up or down with the controller no longer jumps to the sidebar while there is more on the page.
- A game folder with a mod's levels copied into it is added as a mod, not as the game.
- "Undo" after deleting a save is no longer offered once its backup is gone.
- Keen 1–3 mods with oversized level files (Robot Rebellion, Hiding from the Sky) no longer crash DOSBox after quitting to DOS.
- The top of a game's or mod's page no longer jitters at some window widths.
- A standalone mod that patches its game's program is no longer marked "Source mod".

### Misc

- Updated url and cookie for security fixes (RUSTSEC-2026-0592, RUSTSEC-2026-0594).

## 1.3.0 (2026-11-14)

### Features

- Xbox and PlayStation controllers play every game without setup, also on Linux.
- With View (Share) held, the controller presses the keys of the menus, save slots and save names.
- The settings can set the controller's layout (Xbox or PlayStation) for controllers found wrongly or not at all.
- A controller connected while a game runs brings a hint to start the game again.
- The Controls tab shows what each controller button does, while playing and in the menus.
- BloogBase itself can be used with a controller, with an on-screen keyboard for text fields.

### Improvements

- Keys follow the keyboard layout on Linux and macOS too.
- On macOS, keys are named as on Mac keyboards (⌃, ⌥, ↩, ⌫).
- With a search or filter set, Discover's count says how many of the mods are shown ("12 of 96 mods").
- Adding a mod shows how many saves come with it.
- A game whose executable was renamed is recognised and gets its usual name back.
- A mod that doesn't run on the player's copy of its game says which version that copy is, with "Learn more" explaining why.
- Steam and GOG games already in the library show their version when importing.
- A mod that brings all of its game's files plays on any version of the game, and for Keen 1, Keen 4 and Keen Dreams without a copy at all.
- Discover's "Works with my games" filter is now "Hide mods I can't play", and "No game needed" is now "Standalone".
- A mod made for a free shareware version the library lacks installs it along with the mod.
- "What's new" shows the newest version's changes and folds away the versions skipped in between.
- Without DOSBox, Play turns red as "DOSBox missing" and the page says where to get it.
- Release builds carry the mod list, so mods can be found and installed before BloogBase first goes online.
- "Add game or mod" puts the cursor in the KeenWiki link's field.

### Bug Fixes

- At 150 % display scaling, pages no longer jump by a pixel when a menu or dialog opens or closes.
- On macOS, the Controls, Screenshots and Videos tabs name Ctrl+F5 and Ctrl+F7 instead of ⌘+F5 and ⌘+F7.
- A cover whose image file has gone missing is extracted again instead of showing empty.
- The Controls tab no longer greys out the Up and Down arrow keys for Keen 1–3.

### Misc

- The Linux package (deb) carries a description, which Ubuntu's App Center showed as "(none)" before.
- Updated dependencies, among them the built-in SQLite for a security fix (RUSTSEC-2026-0459).

## 1.2.1 (2026-11-10)

### Improvements

- A folder or ZIP holding a mod and its game asks whether to add the game, the mod or both.
- Source mods from the mod list are recognised in the player's own folder or ZIP, older versions too, and install as that entry.

### Bug Fixes

- A mod's page no longer shows its old version after an update from the mod list.
- The add dialog no longer offers to set up a source mod from the mod list by hand, where it wouldn't run.
- A mod kept while its game was uninstalled no longer shows an empty cover once the game is back.

## 1.2.0 (2026-11-08)

### Features

- Sound, music, the sound device, the score box and keys can be set once for all games and mods in the settings.
- BloogBase can go fullscreen, from a button in the sidebar or with F11, and games then start in fullscreen too.
- A "Quit BloogBase" button at the bottom of the sidebar closes the app, also in fullscreen.
- A new setting says what a game does while another window is active: keep running, mute, or pause.
- A "Legacy PC mode" setting makes the hard disk slow and audible, as on a PC of the time.
- BloogBase knows 50 releases now, eight more.
- Custom patches for a game copy, entered in the new "DOSBox & patches" tab, go into the game and every mod played on it.
- Source mods that bring their whole game with them can play without a copy of the game, under "No game needed".
- Added support for Atroxian Realm, Keen Dreams Gold Edition and Return to the Shadowlands.

### Improvements

- The Windows installer updates an older BloogBase in place instead of offering to uninstall it first.
- Download sizes under 1 MB are shown in KB instead of as 0.4 MB.
- Download sizes use the decimal comma in German (2,0 MB).
- On Windows the title bar wears BloogBase's theme.
- The settings page is split into sections, with a list that jumps to each.
- Discover keeps its search, filters and sort when you switch to another page and back.
- Source mods get a tile and a placeholder cover of their own.
- The library keeps its search when you switch to another page and back.
- The library shows its games sooner after a start.
- The library shows a hopping Bloog with "Loading your library…" until its games are there.
- Keen Dreams v1.0 and v1.05 get their title screen as cover.
- "What DOSBox gets" on a game's page names the settings page as the source of what it sets.
- Discover and a mod's page say "Released on …" before a mod's date.
- The sections of a game's "DOSBox & patches" tab fold away under their headings.
- The "Mod won't start?" and bug report dialogs say in two steps what to do.
- The sidebar shows the logo's "BloogBase" lettering.
- An older mod list from the server gets its own message instead of the one for a damaged download.
- A player's own DOSBox Staging has to be 0.82.0 or newer.
- The Windows uninstaller has the BloogBase icon.

### Bug Fixes

- Switching a running game to fullscreen with Alt+Enter no longer garbles the picture or breaks the game.
- Pixel-font headings no longer join "fi" into one glyph without the i's dot.
- A comma after a download on a KeenWiki page no longer shows up as the version's note.
- Versions a KeenWiki page lists inside a paragraph show up in the download choice too.
- Source mods with colourful cutscenes, like Atroxian Realm, get their title screen as cover.
- Mods downloaded from a link with a query, such as Dropbox's, install on Windows instead of failing.

### Misc

- `pnpm index:add <KeenWiki link>` drafts a mod index entry from the mod's page and archive.
- A debug build takes its local mod list even when the cached one is newer.
- Debug builds keep their data in `.local/dev-data`, apart from an installed BloogBase.

## 1.1.0 (2026-11-03)

### Features

- A Controls tab on every game and mod page shows the keys of its series, and the first start of a series shows them too.
- The library has a search field, as Discover has.
- The page of a game can open the folder with its files, as a mod's page does.
- Games show their own documents in a README tab, as mods do.
- "Mod won't start?" offers to report a mod that fails at its first start as a GitHub issue.

### Improvements

- New logo and app icon: a floppy disk with a planet and a rocket.
- The start screen shows the website's starry sky.
- Saves of Foray in the Forest show their details.
- Source mods that bring all their own files, like Foray in the Forest, install from the mod list or KeenWiki.
- One-button firing in Keen 1–3 is on unless switched off in the settings.
- Games start in fullscreen unless switched off in the settings.
- Saves that share a slot show their file names.
- The About page links the BloogBase website.
- A Content Security Policy keeps injected scripts from running.
- The app starts with a smaller script, as the DOSBox settings editor loads only when first opened.
- When a package manager installed BloogBase (the AUR package), the app leaves updates to it.
- "What's new" lists new mods and mod updates before the release notes.
- After the setup wizard chose another data folder, the next start removes the empty default one.

### Bug Fixes

- Setting up a mod from a KeenWiki page shows the release date from the page.
- Source mods like Foray in the Forest show their own title screen as cover.
- Saves of source mods with their own extension show up in the Saves tab and get backups.
- A data folder restored from a backup or moved elsewhere finds its games, mods and saves again.

### Misc

- Updated dependencies, among them Tauri 2.12.5.
- The Windows download is the installer in a ZIP, so Edge no longer hides it behind a warning.

## 1.0.0 (2026-10-31)

### Features

- The first release of BloogBase.
