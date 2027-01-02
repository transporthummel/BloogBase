# DOSBox Staging

BloogBase doesn't emulate anything itself: every game runs in
[DOSBox Staging](https://www.dosbox-staging.org/), started as a separate
program. This covers how BloogBase gets DOSBox, how it configures it, what
it gives DOSBox to run, and what it reads back. The code is mostly in
`src-tauri/src/runtime.rs`, `dosconf.rs`, `launcher.rs` and, for a play
session from start to end, `session.rs`.

## The runtime

### Managed install

BloogBase pins one DOSBox Staging version, currently 0.83.1, in
`src-tauri/runtimes/dosbox-staging.json`: for Windows, Linux and macOS the
URL of the official GitHub release, its SHA-256, size, archive type and
where the executable is inside. The setup wizard and the settings page offer
to install it:

1. The archive is downloaded into the cache and checked against size and
   SHA-256. Like every download with a known hash, it stops at twice the
   expected size, so a server can't fill the disk.
2. It's extracted into a scratch folder: ZIP on Windows, `.tar.xz` on Linux.
   On macOS the DMG is attached with `hdiutil` and the `.app` is copied with
   `ditto`, which keeps its signature, then the quarantine attribute is
   removed. A single top-level folder is stripped.
3. If the executable is there, the folder replaces
   `runtimes/dosbox-staging/<version>/` and the runtime is registered in the
   database.
4. Except on macOS, an empty `dosbox-staging.conf` next to the executable
   puts Staging in portable mode: it keeps its own config folder (shell
   history, mapper files) there instead of sharing the user's. Writing into
   the macOS app bundle would break its signature.

Only one install runs at a time. BloogBase runs only the DOSBox Staging it
installed itself, so every launch gets the version it was tested with. A
player's own executable, which earlier versions could choose, is forgotten
by a database migration; the managed one is then installed like on a first
start. Platforms without a pinned build (e.g. Linux on ARM, for which there's
no BloogBase build either) can't start games.

When a new BloogBase pins a newer version, a managed DOSBox in use is updated
without asking: after each successful check of the mod list (at start and
every few hours, so offline starts don't fail a download each time), the
pinned build is installed as a job in the Downloads panel. Games already
running keep the old version, the next start takes the new one. Once the
pinned version is installed, older managed ones are removed, folder and
record, right after the install and at every later check, but not while a
game runs; a DOSBox still running from one (a game left running when
BloogBase quit, its `dosbox.exe` can't be opened for writing) keeps that
version until the next check.

Among installed versions, the pinned one wins, else the newest. Runtimes
whose executable is gone are skipped.

Changing the managed version means checking everything that copies Staging
0.83's behavior, above all the default key bindings in `keymap.rs`.

## Configuration

Each launch loads five config files with `--conf`, in this order; a later
one wins for every setting it sets:

| Layer    | File                                                  | Written                                 |
| -------- | ----------------------------------------------------- | --------------------------------------- |
| Defaults | `configs/defaults/<engine>.conf` or the profile's own | Every launch, from `src-tauri/configs/` |
| Options  | `configs/options.conf`                                | Every launch, from the settings page    |
| Global   | `configs/global-override.conf`                        | By the player; a template if missing    |
| Profile  | `profiles/<id>/config/override.conf`                  | By the player; a template if missing    |
| Launch   | `profiles/<id>/generated/launch.conf`                 | Every launch                            |

- **Defaults** per engine: `aspect = on`,
  `fullscreen_mode = forced-borderless` (exclusive fullscreen garbled the
  picture when Alt+Enter switched to it during a game), the normal core, 4000 cycles for
  the speed-sensitive Keen 1-3, 20000 for Keen 4-6 and Keen Dreams. A mod
  whose patch needs another machine gets a defaults file of its own with
  `machine = cga` (composite CGA graphics, Staging then switches on its
  composite emulation) or `machine = svga_paradise` (128K of video memory
  at A0000h). The patch file decides ([recipes.md](recipes.md)).
- **Options** from the settings page: fullscreen, CRT shader (`crt-auto`,
  else `sharp`), vsync, what a game does in the background
  (`mute_when_inactive`, `pause_when_inactive`) and the legacy PC mode
  (`[dosbox] hard_disk_speed = slow` and `[disknoise] hard_disk_noise = on`,
  else `maximum` and `off`), and room sound turned off
  (`[mixer] reverb = off`, `chorus = off`). On, which is the default, the
  options leave both to the engine's defaults: `reverb = tiny` for Keen 1-3
  (Staging's preset for a small speaker in a room, as the PC speaker),
  `small` for Keen 4-6 and Dreams (its preset for games playing music and
  effects on one synth), each with `chorus = light`. Stronger presets make
  the reverb stand out. `crossfeed` would change nothing: Keen's OPL2
  music is mono.
  The app's language goes there too: `language = de` for German, else `en`,
  so DOS messages (errors after the game, say) match the app. Staging 0.83.1
  no longer follows the system's language.
  If the global override sets the same setting, the settings page says so
  and disables the switch.
- **Global and profile overrides** are the player's own DOSBox settings,
  edited in the app (settings page and the profile's config tab, with
  CodeMirror). Saving reports lines DOSBox would skip: syntax errors,
  settings before the first section, and `[autoexec]` sections, which never
  run. The profile's tab also shows the defaults and what all layers add up
  to, with the layer each setting comes from. Resetting all settings
  (settings page) puts both back to their templates only when ticked.
- **Launch** settings belong to the launch itself and come last so they
  can't be broken by accident: `automount = off`, `startup_verbosity =
quiet`, the window title ("<game or mod> – BloogBase", with the variant
  played in brackets after a mod's name, and a game's version after its
  title when the library has more than one copy of the game; without
  cycles and mouse hints), `capture_dir` and the profile's mapper file (below). DOSBox
  resolves a relative `capture_dir` and `mapperfile` against the config
  file's folder, so they are `../capture` and `keyboard.map`. While BloogBase's
  own window is in fullscreen, the launch also sets `fullscreen = on`, over
  every other layer.

Files are only written when their content changes.

### Music off in Keen 1-3

Keen 1-3 only use the PC Speaker. A mod's music comes from TSRMUSIC.COM, whose
INT 65h its patch makes the game call. So "music off" in the settings mutes
the OPL channel with `mixer opl 0`, before secure mode locks the session.
`oplmode = none` won't do: the TSR then refuses to install while the game
still calls its interrupt. Keen 4-6 and Dreams play effects over OPL too, and
get the setting through their settings file ([saves.md](saves.md)).

### The keyboard and controller

Keen and most DOS games read raw scancodes, so DOSBox's `keyboard_layout`
doesn't reach them: on a German keyboard the key labeled Y arrives as Z.
BloogBase asks the system on its main thread for the active layout's key
for each letter (`keymap/host.rs`: Windows `MapVirtualKeyExW`, macOS
`UCKeyTranslate` on the current keyboard layout, Linux GDK's keymap on X11
and Wayland, taking the first of several layouts) and writes a mapper file
that binds each emulated letter to the host key that types it. A mapper file replaces all of DOSBox's default bindings, so it
repeats Staging 0.83's (`CreateDefaultBinds` in `gui/mapper.cpp`) and moves
only the letters.

The same file puts the controller on the keys the game plays with, for the
controller's layout (Xbox or PlayStation) and the system's SDL2 numbering.
Those keys are the game's own, so each profile has a file of its own,
`profiles/<id>/generated/keyboard.map`, written at every start after the
global settings (only when it changed) and named in the launch layer.
Buttons, layouts, detection and DOSBox's limits with controllers are in
[controller.md](controller.md).

## What DOSBox runs

### Drive C

The game's files are never written to. Drive C is two layers:

- **Lower:** the game install in the library, read only. For a mod, with
  one-button firing on, or for Keen 1, a composed folder in the cache: the
  install, the mod below if any, and the mod's files on top, plus whatever
  the start needs (an unpacked executable for old patchers, CKPatch for mods
  without one, CWSDPMI for DJGPP programs, the firing patch, Keen 1's
  graphics unpacked). It's rebuilt when its
  inputs or the recipe change (`compose.rs`).
- **Upper:** `profiles/<id>/state/`, mounted over it with Staging's overlay
  mount. Everything the game writes (saves, settings, high scores) lands
  there. Staging marks deleted files with `DBOVERLAY_DEL_` and
  `DBOVERLAY_RMD_` files; `overlay_view.rs` applies them so saves, backups
  and covers see the same files DOS does.

### The command line

```
dosbox --noprimaryconf --nolocalconf
       --conf <defaults> --conf <options> --conf <global> --conf <profile> --conf <launch>
       --noautoexec
       -c "@mount C \"<lower>\" > NUL"
       -c "@mount C \"<upper>\" -t overlay > NUL"
       -c "@mount X \"<exit folder>\" > NUL"
       -c "@config -securemode > NUL"
       -c "@C:"
       -c "@<start>"                (or "@call <file>.BAT")
       -c "X:\SCREEN.COM X:\SCREEN.BIN"
       -c "exit"
```

- `--noprimaryconf` and `--nolocalconf` keep the player's own
  `dosbox-staging.conf` and any `dosbox.conf` in the working folder out.
- Staging joins the `[autoexec]` sections of all config files. Instead of
  relying on `autoexec_section = overwrite`, launches pass `--noautoexec`
  and send their commands with `-c`, so no `[autoexec]` ever runs.
- `config -securemode` comes right after BloogBase's own mounts. A mod runs
  its own programs and batch files, and DOSBox is no sandbox: `MOUNT` would
  reach any folder on the computer. In secure mode Staging refuses `MOUNT`,
  `IMGMOUNT`, `config -writeconf` and `config -r` (a restart, which could
  leave secure mode); batch files and the exit screen on X: work as before.
  `config -set` still changes settings at runtime, e.g. a modem on the serial
  port, but none of them reaches the computer's files.
- `@` and `> NUL` keep BloogBase's own commands off the screen. A batch file
  is started with `call`, or `exit` would never run.
- DOSBox Staging 0.83 turns every `'` in a `-c` command into `"`, but not
  in batch files. A start with an apostrophe (Billy Can't's
  `CK5PATCH.EXE Can't.pat`) is written to `X:\START.BAT` in the exit folder
  and started with `@call X:\START.BAT`.
- It also can't start a batch file with a space in its name, quoted or not,
  and its short name (`DASBRO~1.BAT`) depends on the other files. Such a
  batch file (DasBrot's First Mod's `DasBrots First Mod.bat`) is copied to
  `X:\START.BAT` and started from there; it runs on drive C as before.
- The start is the mod's recipe ([recipes.md](recipes.md)), or the version's
  start program or the episode's executable, in catalog order.
- DOSBox Staging 0.83 crashes on mount paths with non-ASCII characters (an
  umlaut in the Windows user name), so it runs in the data folder and gets
  only paths relative to it.

DOSBox's console window is hidden on Windows. Its output goes to
`logs/dosbox-<profile>.log`. The diagnostics on the About page include the
end of the last played profile's log, next to the end of `logs/bloogbase.log`.

## While it runs

- **One at a time per profile.** Starting a profile that's already running
  is refused, and so is starting one while BloogBase changes its files (an
  update, a variant switch, a move to the entry's folder); the message says
  which. Different profiles may run side by side. An update from the mod
  list waits for the game to end instead of failing.
- **Startup.** The app shows the launch until DOSBox's log reports the
  first video mode it presents (`DISPLAY: … mode … scaled to …`). Then, on
  Windows, the DOSBox window gets BloogBase's terminal icon, so the taskbar
  tells it apart from the app. Until then Esc, or B on the controller, calls
  the start off (`launcher::Starts`): the game is stopped as soon as it runs,
  and it doesn't count as a session.
- **Play time.** A session starts at launch and ends when DOSBox exits,
  with its exit code.
- **Backups.** Saves are backed up before the launch and compared after the
  session.
- **Screenshots and videos** use DOSBox's own hotkeys (Ctrl+F5, Ctrl+F7) and
  land in the profile's capture folder, where the profile page shows them.
  Videos are DOSBox's ZMBV AVI files; the app reads their first frame and
  length itself.
- **Quitting BloogBase** while games run asks first: stop them, so their
  play time counts in full, or let them run on, ending their sessions now.

## After it ends

DOSBox closes right after the game, so nobody could read what it printed,
and patchers end with errorlevel 0 even after an error. So after the game,
a 72-byte program (`SCREEN.COM`, written into the profile's
`generated/exit/` folder, mounted as X:) saves the 80×25 text screen to
`SCREEN.BIN`. It does nothing in a graphics mode.

BloogBase then takes the lines between the prompt that started the game
and the one that saved the screen. They only count as a message if all of
them are plain light-grey text: games end with colorful screens (like
Keen's ordering info) on purpose, while DOS, patchers and error messages
print plain text. Farewells of tools such as the Adlib music TSR are left
out. The app shows the message once the game has closed, e.g. CKPatch's
"Unrecognised version of KEEN4C.EXE".

## Licenses

DOSBox Staging is GPL-2.0-or-later. BloogBase downloads the official,
unmodified release and starts it as a separate program; the About page
links its source code.
