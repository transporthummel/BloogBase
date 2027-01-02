<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo.png">
    <img src="docs/logo-light.png" alt="BloogBase" width="640">
  </picture>
</p>

<p align="center">
  <strong>A cozy home for Commander Keen.</strong><br>
  Play the Keen games and the community's mods with a single click.<br>
  For Windows, macOS and Linux. Free and open source.
</p>

<p align="center">
  <a href="https://github.com/transporthummel/BloogBase/releases/latest"><strong>Download BloogBase</strong></a>
  ·
  <a href="https://transporthummel.github.io/BloogBase/">Website</a>
  ·
  <a href="#features">Features</a>
  ·
  <a href="#suggest-a-mod-or-give-feedback">Suggest a mod</a>
  ·
  <a href="#security">Security</a>
  ·
  <a href="#for-developers">For developers</a>
</p>

<p align="center"><img src="docs/screenshots/library.png" alt="The BloogBase library with covers drawn from each game's and mod's title screen" width="900"></p>

For more than thirty years, fans have built new adventures for Commander
Keen: new levels, new graphics, whole new episodes. Playing them used to mean
finding the right version of the game, unzipping archives into its folder,
running a patcher and setting up DOSBox by hand.

**BloogBase does all of that for you.** Pick a mod, click Install, click Play.
It downloads DOSBox Staging and the free shareware episodes, finds the games
you own on Steam and GOG, keeps every game's and mod's saves apart and safe,
and never touches your original game files.

It's made for people who remember Keen from their childhood and have never
opened DOSBox, for parents who want to let their kids dive into the
Keeniverse without a lot of setting up, and just as much for the fans who
know every mod on KeenWiki and want them all in one place.

## Download

<!-- Keep in step with .github/release-downloads.md, shown on every release. -->

Download the newest release for your system from the
[releases page](https://github.com/transporthummel/BloogBase/releases/latest).
BloogBase is a free fan project, so its installers aren't signed with paid
certificates; your system will ask once before the first start:

- **Windows:** `BloogBase_…_x64-setup.zip`. Open the ZIP and start the installer
  in it. If "Windows protected your PC" appears, click _More info_ →
  _Run anyway_. Or install it with winget:
  `winget install transporthummel.BloogBase`.
- **macOS:** `BloogBase_…_aarch64.dmg` (Apple Silicon) or `…_x64.dmg` (Intel).
  Move BloogBase to Applications and start it. When macOS blocks it, open
  _System Settings → Privacy & Security_ and click _Open Anyway_.

  <details>
  <summary>What this looks like (macOS 15)</summary>

  <img src="docs/screenshots/macos-blocked.png" alt="macOS: “BloogBase” Not Opened, with Done and Move to Trash" width="260">
  <img src="docs/screenshots/macos-open-anyway.png" alt="System Settings, Privacy &amp; Security: “BloogBase” was blocked to protect your Mac, with Open Anyway" width="480">

  Click _Done_ (not _Move to Trash_), then _Open Anyway_.
  </details>

- **Linux** (Ubuntu 22.04, Debian 12 or newer): `BloogBase_…_amd64.AppImage` (make it executable and start it) or
  the `.deb` for Debian/Ubuntu.

After that, BloogBase keeps itself up to date.

## Features

### Mods with one click

<img src="docs/screenshots/discover.png" alt="Discover: the mod list with search, filters and recommended mods" width="900">

**Discover** lists more than a hundred community mods for every Keen game,
with descriptions, authors and links to their KeenWiki pages. Search and
filter them, or start with the recommended ones. One click downloads a mod
from its original source, checks it, puts it on the right copy of the game
and works out how it starts. The list updates itself, so new mods show up
without an app update.

### Play with a controller

<a href="docs/controller.md"><img src="docs/controller/keen4-6-xbox.svg" alt="What each button of an Xbox controller does in Keen 4–6, while playing and, with View held, in the menus" width="560"></a>

Xbox and PlayStation controllers (DualShock 4, DualSense) work in every game and in
BloogBase itself, without any setup. In the games, the controller presses
the keys the game is set to, your own ones too; with View or Share held it
presses the keys of the menus, picks save slots and types the name of a
save. In BloogBase, the stick or D-pad moves between buttons and cards, A
opens, B goes back, and an on-screen keyboard types into text fields. The
Controls tab on every page draws the controller with what each button does;
[docs/controller.md](docs/controller.md) has the charts for every series.

### Any mod from KeenWiki

<img src="docs/screenshots/keenwiki.png" alt="Adding a mod by pasting its KeenWiki link" width="560">

Found a mod on [KeenWiki](https://keenwiki.shikadi.net/) that isn't in the
list? Paste the link to its page. BloogBase reads the page, downloads the mod
and takes its title, description, authors and credits along. A ZIP or folder
of your own works too: drop it on the window, and BloogBase tells games from
mods and sets them up.

### Ready on the first start

<img src="docs/screenshots/setup.png" alt="The setup wizard suggesting mods for the games it found" width="900">

A short setup downloads DOSBox Staging, looks for Keen on Steam and GOG, and
offers the free shareware episodes: Keen 1, Keen 4 and Keen Dreams, complete
games that hundreds of mods are made for. It suggests a few mods that run
on what you have, some of which need no game at all. A few minutes after
installing, you're playing.

### Your saves are safe

<img src="docs/screenshots/saves.png" alt="The saves of a game with their details and backups" width="900">

Every game and every mod gets its own play profile with its own saves,
settings and high scores. The original game files are never changed, and a
save is in its final place the moment the game writes it. When a session
overwrites a save, BloogBase keeps the earlier one; any save can go back to an
earlier version, and removed games and mods offer their saves back when you
add them again. A save the game couldn't finish writing, as on a full disk,
is put back to its last complete version. Saves from an old copy of a game or mod come over from its
folder. Export a game or mod into a folder or ZIP file with all its saves and
a DOSBox config that starts it, to play it without BloogBase or take it to
another computer; adding that folder or ZIP again brings everything back.

### A fan museum for your collection

<img src="docs/screenshots/mod-page.png" alt="A mod's page with its title screen, credits and readme" width="900">

Covers are drawn from each game's and mod's own title screen, right from the
files on your computer. Every mod's page credits its authors, links to
KeenWiki and the forums, and shows its readme. BloogBase tracks your play
time, keeps the screenshots and videos you take in DOSBox (and plays them
back), and greets you with a made-up Commander Keen fact.

### What's inside?

<img src="docs/screenshots/inside.png" alt="What's inside The Keys of Krodacia: what the mod changes, and its levels as small pictures with a Play button each" width="900">

"What's inside?" on the page of a game or mod shows its levels, enemies and
items, and what a mod changes: new levels, its own graphics and sounds, and
patches to the program. Each level is drawn in full from the installed files,
with its enemies and items; most can be played right away. Listen to the
music and sounds, or export them as WAV files and the pictures as PNG.

### Two themes

<img src="docs/screenshots/library-light.png" alt="The library in the Vintage Beige theme" width="900">

**Midnight Galaxy** for the night sky over Vorticon VI, **Vintage Beige** for
the case of the PC you first played Keen on. The library at the top is
Midnight Galaxy; above it is in Vintage Beige. In English and German.

### And much more

**Playing**

- F6 saves at once and F9 loads again, with no menu, in most versions of
  Keen 1-6 and Keen Dreams and in many mods (Keen 1-3 on the world map). On
  Windows a short notice over the game says the game was saved.
- One-button firing in Keen 1-3, on unless switched off: Space shoots
  instead of Ctrl+Alt, also in mods.
- Esc, or B on the controller, calls off a start.
- A controls cheat sheet for each series on every game's page, for the
  keyboard and the controller, shown before its first start, with the known
  cheat codes folded away.
- BloogBase itself in fullscreen (F11), with games following it; Ctrl+F
  jumps to the search, Ctrl+1, Ctrl+2 and Ctrl+, open the library, Discover
  and Settings, Backspace goes a page back.
- Sound, music, the score box and keys set once for all games; while you're
  in another window, a game keeps running, goes quiet or pauses.
- A Legacy PC mode makes the hard disk slow and audible, as on a PC of the
  time; room sound adds reverb and chorus.
- Fullscreen, a CRT monitor effect and tear-free scrolling as simple
  switches; every DOSBox setting as text for all games or per game.
- BloogBase updates the DOSBox Staging it downloaded to the version each
  release was tested with.
- Keys follow your keyboard layout, so a German or French keyboard
  answers "Y" with Y.
- When a game ends with a message on the DOS screen, BloogBase shows it.

**Games**

- Knows 50 releases of the seven games by their files: every version from
  v1.0 to v1.93, EGA and CGA, FormGen, GT Interactive and id Anthology
  releases, and even the betas and demos (also in Discover). A renamed
  executable doesn't fool it.
- Several versions of a game side by side, shown as one game with its
  versions, each with its own page and saves. Mods go on the copy they fit
  best, and you can switch.
- A mod made for Keen 1, Keen 4 or Keen Dreams brings their free shareware
  episode along when you don't have it; any other mod can be installed
  before its game, waits and tells you where to get it.
- Your own patch lines for a copy of a game go into it and every mod played
  on it.

**Mods that just work**

- Finds how a mod starts, even with renamed patchers or unusual batch files.
- Brings what mods leave out: CKPatch, KDrPatch and a DPMI host for DJGPP
  programs, unmodified and with their licences.
- Some mods bring their whole game along, like Foray in the Forest: they
  play without any copy of Keen. Mods with all of their game's files play on
  any version of it, and for Keen 1, Keen 4 and Keen Dreams without one.
- Level packs made for another mod are played over it, each with its own
  saves.
- Keen 1-3 level packs start with only their new levels open: the levels
  they don't change are marked done on the world map, Keen starts by the
  nearest new one, and gets the pogo where a skipped level holds it. Keen
  4-6 level packs start one of their new levels right away, picked by name
  with its difficulty. "What's inside?" starts any other level of Keen 4-6
  and most of their mods the same way, and those of Keen 1-3 v1.31 and
  later, Keen Dreams v1.13 and v1.93 and their mods, in Keen 1 with the pogo or without.
- Mods of a series, like Shadow Keen or The Universe is Toast, show which
  part they are and lead to the next one; the series' page lists every part
  and marks the one to go on with.
- Mods with several ways to play, like difficulty levels or a second part,
  install all of them: pick one, switch any time, each with its own saves.
- Mods that make new levels at every start, like Keen 1 Randomiser, keep
  each set as a world you can play again by its seed.
- Runs DOSBox as the machine a mod needs: a composite CGA for the Composite
  CGA editions, an SVGA for 640x480 mods.
- Checks installed mods for updates in the mod list and on KeenWiki; updating
  keeps the saves.
- Shows every document a mod brings, in old DOS encodings, RTF and Word.

**Everything else**

- "What's new" on start: changes in BloogBase, new mods, updates for yours.
- A Notes tab on every game's and mod's page for your own notes.
- Library searchable, sorted or grouped your way, with play time, saves and disk space at
  a glance.
- Keyboard and controller friendly, with screen reader labels, and respects
  reduced motion. With a controller, BloogBase plays short retro bleeps; the
  settings turn them off.
- No telemetry. You copy diagnostics for bug reports yourself, with personal
  paths taken out.

## Supported games

| Game                                        | How to get it                                  |
| ------------------------------------------- | ---------------------------------------------- |
| Commander Keen 1: Marooned on Mars          | Free shareware episode, installed by BloogBase |
| Commander Keen 2: The Earth Explodes        | Your copy, e.g. from Steam or GOG              |
| Commander Keen 3: Keen Must Die!            | Your copy, e.g. from Steam or GOG              |
| Commander Keen 4: Secret of the Oracle      | Free shareware episode, installed by BloogBase |
| Commander Keen 5: The Armageddon Machine    | Your copy, e.g. from Steam or GOG              |
| Commander Keen 6: Aliens Ate My Babysitter! | Your own copy (not sold at the moment)         |
| Commander Keen in Keen Dreams               | Free shareware release, installed by BloogBase |

BloogBase finds Steam and GOG installs by itself; any other copy can be added
as a folder or ZIP. It contains no game data: the shareware episodes are
downloaded unchanged from public archives.

## Suggest a mod or give feedback

**A mod is missing from the list?** Install it from its KeenWiki page, then
use _Suggest it for the mod list_ on its page in BloogBase: it opens a GitHub
issue with the entry already drafted. Or
[open an issue](https://github.com/transporthummel/BloogBase/issues/new) with
the link. If you'd like to write the entry yourself,
[index/README.md](index/README.md) explains the format; send it as a pull
request.

**Found a bug or have an idea?**
[Open an issue](https://github.com/transporthummel/BloogBase/issues/new), or
without a GitHub account write to
[bloogbase@transporthummel.de](mailto:bloogbase@transporthummel.de). For
bugs, _About → Diagnostics_ in BloogBase collects what helps (versions, your
games, the end of the logs, with personal paths taken out) and opens a new
issue or an email with it; nothing is sent by itself. For a mod that won't start, _Mod
won't start?_ in its _Options_ menu does the same with what's needed for that
mod; BloogBase offers it by itself when a mod quits right away the first
time.

**You made a mod?** Thank you! Tell us if its entry needs fixing (a new
version, a better description, a start that doesn't work), or if you'd rather
not have it listed; it's taken out right away. BloogBase never hosts mods: it
downloads them from where you published them and credits you on every page.

## Security

BloogBase runs mods made by the community, so it treats every download,
archive and readme as untrusted:

- App updates and the mod list are signed, and every download from the mod
  list is checked against its SHA-256 before it's used.
- Archives can't write outside their folder, and oversized downloads and
  archive entries are refused.
- Mods run in DOSBox's secure mode: they see their own game folder, not the
  rest of your computer.
- Readmes and descriptions are shown as plain text; links open in your
  browser.
- The signing keys never reach pull requests, the workflows using them run
  only pinned actions, and the dependencies are checked for known
  vulnerabilities every week.

[docs/security.md](docs/security.md) explains all of it, including what it
doesn't cover. **Found a security problem?** Please
[report it privately](https://github.com/transporthummel/BloogBase/security/advisories/new)
instead of opening an issue.

## For developers

BloogBase is a [Tauri 2](https://tauri.app/) app: a Rust core does all the
work with files, DOSBox, downloads and the database; a React and TypeScript
interface talks to it through typed commands.

BloogBase is written with [Claude Code](https://claude.com/claude-code), by a
developer with more than 20 years of experience. I review all of its code
myself.

```
src/              interface: React 19, TanStack Router and Query, Tailwind CSS
src-tauri/
  src/            Rust core: library, profiles, launcher, mods, saves, index
  keen-graphics/  title screens, levels, sprites and sounds from the game files
  keen-saves/     reading saved games of all seven games
  catalog/        known game releases and the free downloads
  assets/         CKPatch, KDrPatch and CWSDPMI, unmodified
  migrations/     SQLite schema
index/            the mod list (one YAML file per mod) and its build tool
site/             the project website
docs/             how BloogBase works inside
scripts/          releases, licences, tests, screenshots
```

Requirements: Node.js 24, pnpm, Rust (stable) and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS.

```bash
pnpm install
pnpm tauri dev
```

Debug builds keep their data folder in `.local/dev-data` (and on Windows
their WebView2 profile in `.local/dev-webview`), so they don't touch an
installed BloogBase's library; `BLOOGBASE_DATA_DIR` points them at another.

Checks: `pnpm lint`, `pnpm format:check`, `pnpm typecheck`, `pnpm test`, and
in `src-tauri/` `cargo fmt --check`, `cargo clippy --all-targets` and
`cargo test`. `pnpm test:all` runs all of them plus the tests with real games
and mods. See [docs/testing.md](docs/testing.md) for those,
[docs/releasing.md](docs/releasing.md) for releases and
[docs/screenshots.md](docs/screenshots.md) for the screenshots above and
[docs/website.md](docs/website.md) for the website.

How BloogBase works inside:

- [docs/games.md](docs/games.md): finding, recognizing and importing games
- [docs/saves.md](docs/saves.md): reading saves, backups and restoring them
- [docs/recipes.md](docs/recipes.md): how a mod starts
- [docs/patching.md](docs/patching.md): composing and patching a mod's files
  before it starts
- [docs/keenwiki.md](docs/keenwiki.md): installing mods from KeenWiki
- [docs/mod-matching.md](docs/mod-matching.md): index entries, mods played over
  others, new versions
- [docs/level-packs.md](docs/level-packs.md): telling level packs and
  playing only their new levels
- [docs/readmes.md](docs/readmes.md): finding and showing mod documents
- [docs/covers.md](docs/covers.md): drawing covers from the title screens
- [docs/whats-inside.md](docs/whats-inside.md): showing a game's or mod's
  levels, enemies, graphics and sounds
- [docs/dosbox.md](docs/dosbox.md): setting up and running DOSBox Staging
- [docs/captures.md](docs/captures.md): reading and playing DOSBox's screenshots
  and videos
- [docs/controller.md](docs/controller.md): controllers in the games and in
  the app
- [docs/security.md](docs/security.md): how BloogBase handles untrusted mods,
  downloads and archives, and how to report a vulnerability
- [docs/dependencies.md](docs/dependencies.md): what BloogBase pulls in and
  how to bring it up to date

## Thanks

To the Keen community, whose mods, research and documentation BloogBase is
built on: the mod authors credited on every mod's page,
[KeenWiki](https://keenwiki.shikadi.net/) and its admins, the
[Shikadi ModdingWiki](https://moddingwiki.shikadi.net/) for documenting the
games' file formats, and the [PCKF](https://pckf.com/) and Keen: Modding
forums. And to the [DOSBox Staging](https://www.dosbox-staging.org/) team,
whose emulator runs every game.

## License

BloogBase is released under the [MIT license](LICENSE). Games run in
[DOSBox Staging](https://www.dosbox-staging.org/) (GPL-2.0-or-later), which
BloogBase downloads from its official releases. CKPatch and KDrPatch (GPL 2.0)
and CWSDPMI ship unmodified with their licences; the About page links their
source code. The mod list in `index/` is licensed under
[CC BY-SA 4.0](index/LICENSE). Fonts: Inter and Press Start 2P (SIL Open Font
License); icons: Lucide (ISC).

Commander Keen is a trademark of id Software. BloogBase is an unofficial fan
project and is not affiliated with or endorsed by id Software, ZeniMax Media,
Apogee or Softdisk. It contains no game data.
