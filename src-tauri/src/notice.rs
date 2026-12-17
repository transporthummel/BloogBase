//! Notices over the game, for what happens while it runs: "Game saved"
//! whenever the game writes a save, by QuickSave or its own menu; a word
//! when QuickLoad's F9 finds no QUICK save, or when F6 or F9 are pressed
//! where QuickSave isn't available; "Screenshot saved" when DOSBox
//! takes one, and a word when it starts and ends a video; and that a controller connected after the start needs the
//! game started again. DOSBox Staging draws nothing it is told to, so the
//! notice is a window of our own: see-through, never focused, clicks go
//! through it, laid over DOSBox's picture while it shows (`notice.html`,
//! `src/notice.ts`). Windows only so far; the settings page can turn them
//! all off.

// Elsewhere `follow` does nothing, so what it uses on Windows is unused.
#![cfg_attr(not(windows), allow(dead_code))]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::catalog::Game;
use crate::db::Db;
use crate::error::Result;
use crate::quicksave::QuickSave;
use crate::save_guard::{Outcome, Repair};
use crate::settings;

pub(crate) const SETTING_KEY: &str = "games.notices";

/// How the notice windows' labels start, the game's process id after it.
pub const WINDOW_LABEL: &str = "notice-";

/// Whether the window `label` is a notice's.
pub fn is_notice_window(label: &str) -> bool {
    label.starts_with(WINDOW_LABEL)
}

/// Whether games show notices, from the settings page; on by default.
pub fn enabled(db: &Db) -> Result<bool> {
    Ok(settings::get(db, SETTING_KEY)?.is_none_or(|v| v == "1"))
}

pub fn set_enabled(db: &Db, on: bool) -> Result<()> {
    settings::set(db, SETTING_KEY, if on { "1" } else { "0" })
}

/// The slots QuickSave writes, as file names without the extension:
/// Keen 1-3, Keen 4-6, Keen Dreams and Keen Dreams Gold Edition
/// (docs/patching.md).
const QUICK_SLOTS: [&str; 4] = ["SAVED9", "SAVEGAM5", "SAVEGM6", "KDGOLD5"];

/// Whether `name` is a QuickSave slot of any episode.
fn is_quick_slot(name: &str) -> bool {
    let stem = name.rsplit('/').next().unwrap_or(name);
    let stem = stem.split('.').next().unwrap_or("");
    QUICK_SLOTS
        .iter()
        .any(|slot| slot.eq_ignore_ascii_case(stem))
}

/// The screenshots DOSBox took in `capture`, with when each last changed.
fn screenshots_in(capture: &Path) -> HashMap<String, SystemTime> {
    let Ok(entries) = fs::read_dir(capture) else {
        return HashMap::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !name.to_ascii_lowercase().ends_with(".png") {
                return None;
            }
            Some((name, entry.metadata().ok()?.modified().ok()?))
        })
        .collect()
}

/// The videos DOSBox records into a capture folder, to tell when one starts
/// and when it's done.
struct Videos {
    /// The files done, and those there from the start: a recording cut off
    /// by a crash never gets done.
    old: HashSet<String>,
    recording: bool,
}

impl Videos {
    fn new(capture: &Path) -> Self {
        Self {
            old: videos_in(capture).collect(),
            recording: false,
        }
    }

    /// Looks at `capture` again and says what happened since the last time.
    /// DOSBox goes on in a new file when the picture's size changes, which
    /// is still the same recording to the player.
    fn look(&mut self, capture: &Path) -> Option<Notice> {
        let (mut recording, mut done) = (false, false);
        for name in videos_in(capture) {
            if self.old.contains(&name) {
                continue;
            }
            if video_done(&capture.join(&name)) {
                self.old.insert(name);
                done = true;
            } else {
                recording = true;
            }
        }
        let was_recording = std::mem::replace(&mut self.recording, recording);
        match (recording, done) {
            (true, _) => (!was_recording).then_some(Notice::VideoStarted),
            (false, true) => Some(Notice::VideoSaved),
            (false, false) => None,
        }
    }
}

/// The names of the videos in `capture`, the one being recorded included.
fn videos_in(capture: &Path) -> impl Iterator<Item = String> + use<> {
    fs::read_dir(capture)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.to_ascii_lowercase().ends_with(".avi"))
}

/// Whether DOSBox has stopped recording the video: it leaves zeros for the
/// header and fills it in at the end.
fn video_done(path: &Path) -> bool {
    let mut head = [0u8; 4];
    fs::File::open(path).is_ok_and(|mut f| f.read_exact(&mut head).is_ok() && &head == b"RIFF")
}

/// Whether a file is new in `now` or changed since `before`.
fn saved(before: &HashMap<String, SystemTime>, now: &HashMap<String, SystemTime>) -> bool {
    now.iter().any(|(path, at)| before.get(path) != Some(at))
}

/// Whether `saves` hold a QUICK save for QuickLoad.
fn has_quick_save(saves: &HashMap<String, SystemTime>) -> bool {
    saves.keys().any(|path| is_quick_slot(path))
}

/// The notices, as the page knows them (`src/notice.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Notice {
    /// The game wrote a save.
    Saved,
    /// The game couldn't write a save completely (`save_guard.rs`).
    SaveFailed,
    /// Such a save was found before the start; its last complete version is
    /// back.
    SaveRestored,
    /// Such a save was found before the start, with no complete version to
    /// put back.
    SaveSetAside,
    /// F9 with no QUICK save to load.
    NothingToLoad,
    /// F6 or F9 in a mod QuickSave can't go into.
    NoQuickSaveMod,
    /// F6 or F9 in a version of a game QuickSave can't go into.
    NoQuickSaveGame,
    /// DOSBox took a screenshot.
    Screenshot,
    /// DOSBox started recording a video.
    VideoStarted,
    /// DOSBox stopped recording a video.
    VideoSaved,
    /// A controller was connected after DOSBox started, which looks for
    /// one only at its start.
    ControllerTooLate,
}

impl Notice {
    /// What to say about the saves repaired before the start: one the player
    /// has to write again counts most, and one still broken says nothing here.
    pub fn of_repairs(repairs: &[Repair]) -> Option<Notice> {
        let any = |outcome| repairs.iter().any(|r| r.outcome == outcome);
        if any(Outcome::Removed) {
            Some(Notice::SaveSetAside)
        } else {
            any(Outcome::Restored).then_some(Notice::SaveRestored)
        }
    }

    const ALL: [Notice; 11] = [
        Notice::Saved,
        Notice::SaveFailed,
        Notice::SaveRestored,
        Notice::SaveSetAside,
        Notice::NothingToLoad,
        Notice::NoQuickSaveMod,
        Notice::NoQuickSaveGame,
        Notice::Screenshot,
        Notice::VideoStarted,
        Notice::VideoSaved,
        Notice::ControllerTooLate,
    ];

    /// The name the page plays it by.
    fn name(self) -> &'static str {
        match self {
            Notice::Saved => "saved",
            Notice::SaveFailed => "saveFailed",
            Notice::SaveRestored => "saveRestored",
            Notice::SaveSetAside => "saveSetAside",
            Notice::NothingToLoad => "nothingToLoad",
            Notice::NoQuickSaveMod => "noQuickSaveMod",
            Notice::NoQuickSaveGame => "noQuickSaveGame",
            Notice::Screenshot => "screenshot",
            Notice::VideoStarted => "videoStarted",
            Notice::VideoSaved => "videoSaved",
            Notice::ControllerTooLate => "controllerTooLate",
        }
    }

    /// How long it stays, its fade-out included: long enough to read.
    fn shown_for(self) -> Duration {
        match self {
            // What the player has to do something about, or lost a save by.
            Notice::ControllerTooLate
            | Notice::SaveFailed
            | Notice::SaveRestored
            | Notice::SaveSetAside => Duration::from_secs(7),
            _ => Duration::from_secs(3),
        }
    }

    fn text(self, german: bool) -> &'static str {
        match (self, german) {
            (Notice::Saved, false) => "Game saved",
            (Notice::Saved, true) => "Spiel gespeichert",
            (Notice::SaveFailed, false) => "Saving failed",
            (Notice::SaveFailed, true) => "Speichern fehlgeschlagen",
            (Notice::SaveRestored, false) => {
                "A save was incomplete. Its last complete version is back."
            }
            (Notice::SaveRestored, true) => {
                "Ein Spielstand war unvollständig. Die letzte vollständige Fassung ist wieder da."
            }
            (Notice::SaveSetAside, false) => "An incomplete save was put aside. Please save again.",
            (Notice::SaveSetAside, true) => {
                "Ein unvollständiger Spielstand wurde beiseitegelegt. Bitte speichere neu."
            }
            (Notice::NothingToLoad, false) => "No quicksave available",
            (Notice::NothingToLoad, true) => "Kein Schnellspeicherstand vorhanden",
            (Notice::NoQuickSaveMod, false) => "Quicksave isn’t available in this mod",
            (Notice::NoQuickSaveMod, true) => "Schnellspeichern ist in dieser Mod nicht verfügbar",
            (Notice::NoQuickSaveGame, false) => "Quicksave isn’t available in this version",
            (Notice::NoQuickSaveGame, true) => {
                "Schnellspeichern ist in dieser Version nicht verfügbar"
            }
            (Notice::Screenshot, false) => "Screenshot saved",
            (Notice::Screenshot, true) => "Screenshot gespeichert",
            (Notice::VideoStarted, false) => "Video recording started",
            (Notice::VideoStarted, true) => "Videoaufnahme gestartet",
            (Notice::VideoSaved, false) => "Video saved",
            (Notice::VideoSaved, true) => "Video gespeichert",
            (Notice::ControllerTooLate, false) => {
                "Controller found. Start the game again to play with it."
            }
            (Notice::ControllerTooLate, true) => {
                "Controller erkannt. Starte das Spiel neu, um damit zu spielen."
            }
        }
    }
}

/// The notices' texts in the app's `language`, as a JSON object by name,
/// and the page's language as `lang`.
fn texts(language: &str) -> String {
    let german = language.starts_with("de");
    let texts: serde_json::Map<String, serde_json::Value> = Notice::ALL
        .iter()
        .map(|n| (n.name().to_string(), n.text(german).into()))
        .chain([("lang".to_string(), if german { "de" } else { "en" }.into())])
        .collect();
    serde_json::Value::Object(texts).to_string()
}

/// What to watch for one game.
pub struct Watch {
    /// DOSBox's process.
    pub pid: u32,
    /// The profile's `state/`, where its saves are.
    pub state: PathBuf,
    /// Where DOSBox puts screenshots and videos.
    pub capture: PathBuf,
    /// The game as the profile plays it, for the names of its saves.
    pub game: &'static Game,
    /// The app's.
    pub language: String,
    /// A mod's profile, not a game's.
    pub mod_profile: bool,
    /// Where what runs stands with QuickSave; `None` for games without it.
    pub quicksave: Option<QuickSave>,
}

impl Watch {
    /// Whether F9 loads the QUICK slot, so it has nothing to load without
    /// one. A mod's own QuickLoad takes the slot used last, or asks.
    fn loads_quick_slot(&self) -> bool {
        self.quicksave != Some(QuickSave::ModsOwn)
    }

    /// What F6 and F9 say where QuickSave isn't available.
    fn unavailable(&self) -> Option<Notice> {
        let available = self.quicksave.is_none_or(QuickSave::available);
        (!available).then_some(if self.mod_profile {
            Notice::NoQuickSaveMod
        } else {
            Notice::NoQuickSaveGame
        })
    }
}

#[cfg(windows)]
pub use windows::follow;

#[cfg(not(windows))]
pub fn follow(
    _app: tauri::AppHandle,
    _watch: Watch,
    _told: tokio::sync::mpsc::UnboundedReceiver<Notice>,
    _done: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
}

#[cfg(windows)]
mod windows {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use tauri::{
        AppHandle, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    };
    use tokio::sync::mpsc::UnboundedReceiver;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_F6, VK_F9};

    use crate::catalog::Engine;
    use crate::pad_buttons::{Pads, Taps};

    use super::{Notice, Videos, Watch, has_quick_save, saved, screenshots_in, texts};
    use crate::saves;

    /// How often to look at F6 and F9: often enough not to miss a tap.
    const TICK: Duration = Duration::from_millis(25);
    /// How often to look at the files, in ticks (250 ms).
    const FILES_EVERY: u32 = 10;
    /// What the window stays beyond a notice's time, so it has faded out
    /// before the window hides.
    const AFTER: Duration = Duration::from_millis(100);
    /// A file the folder shows changed in two looks in a row is written
    /// once: a screenshot written in several goes counts once.
    const SAME_FILE: Duration = Duration::from_millis(600);

    /// While the game runs, until `done`, shows what happens:
    /// screenshots and videos as they're written, F9 in the game's window with no
    /// QUICK save, F6 and F9 where QuickSave isn't available (View+RB and
    /// View+LB on the controller alike), and what the app is `told`,
    /// saves among it.
    pub fn follow(
        app: AppHandle,
        watch: Watch,
        mut told: UnboundedReceiver<Notice>,
        done: Arc<AtomicBool>,
    ) {
        let texts = texts(&watch.language);
        let unavailable = watch.unavailable();
        let loads_quick_slot = watch.loads_quick_slot();
        tauri::async_runtime::spawn(async move {
            let Watch {
                pid,
                state,
                capture,
                game,
                ..
            } = watch;
            let window = match notice_window(&app, pid, &texts) {
                Ok(window) => window,
                Err(e) => {
                    tracing::warn!("no notice window: {e}");
                    return;
                }
            };
            let mut shots = screenshots_in(&capture);
            let mut videos = Videos::new(&capture);
            // When each notice last started, and when the one showing goes.
            let mut started: HashMap<Notice, Instant> = HashMap::new();
            let mut until: Option<Instant> = None;
            let (mut f6_was_down, mut f9_was_down) = (false, false);
            let mut pads = Pads::open();
            let mut taps = Taps::new(game.engine != Engine::Vorticons);
            let mut tick = 0u32;
            while !done.load(Ordering::Relaxed) {
                tokio::time::sleep(TICK).await;
                tick = tick.wrapping_add(1);

                while let Ok(notice) = told.try_recv() {
                    play(&window, pid, notice, &mut started, &mut until);
                }

                let (f6, f9) = (key_down(VK_F6), key_down(VK_F9));
                let front = (f6 || f9) && in_front(pid);
                let (f6_pressed, f9_pressed) =
                    (f6 && front && !f6_was_down, f9 && front && !f9_was_down);
                let (save, load) = taps.look(pads.held(), Instant::now());
                let pad_front = (save || load) && in_front(pid);
                let f6_pressed = f6_pressed || (save && pad_front);
                let f9_pressed = f9_pressed || (load && pad_front);
                if let Some(notice) = unavailable {
                    if f6_pressed || f9_pressed {
                        play(&window, pid, notice, &mut started, &mut until);
                    }
                } else if f9_pressed
                    && loads_quick_slot
                    && !has_quick_save(&saves::written_in(game, &state))
                {
                    play(
                        &window,
                        pid,
                        Notice::NothingToLoad,
                        &mut started,
                        &mut until,
                    );
                }
                (f6_was_down, f9_was_down) = (f6 && front, f9 && front);

                if tick.is_multiple_of(FILES_EVERY) {
                    let now = screenshots_in(&capture);
                    if saved(&shots, &now) && !just(&started, Notice::Screenshot) {
                        play(&window, pid, Notice::Screenshot, &mut started, &mut until);
                    }
                    shots = now;
                    if let Some(notice) = videos.look(&capture) {
                        play(&window, pid, notice, &mut started, &mut until);
                    }
                }

                match until {
                    Some(at) if Instant::now() >= at => {
                        let _ = window.hide();
                        until = None;
                    }
                    // Follows the game's window while it shows.
                    Some(_) if tick.is_multiple_of(FILES_EVERY) => place(&window, pid),
                    _ => {}
                }
            }
            let _ = window.destroy();
        });
    }

    /// Shows `notice` and notes when it started and when it goes.
    fn play(
        window: &WebviewWindow,
        pid: u32,
        notice: Notice,
        started: &mut HashMap<Notice, Instant>,
        until: &mut Option<Instant>,
    ) {
        show(window, pid, notice);
        started.insert(notice, Instant::now());
        *until = Some(Instant::now() + notice.shown_for() + AFTER);
    }

    /// Whether `notice` started so recently that a change now is the same
    /// file still being written.
    fn just(started: &HashMap<Notice, Instant>, notice: Notice) -> bool {
        started
            .get(&notice)
            .is_some_and(|at| at.elapsed() < SAME_FILE)
    }

    /// The notice's window, hidden until it has something to say. Has no
    /// capability, so its page can't call the app.
    fn notice_window(app: &AppHandle, pid: u32, texts: &str) -> tauri::Result<WebviewWindow> {
        let window = WebviewWindowBuilder::new(
            app,
            format!("{}{pid}", super::WINDOW_LABEL),
            WebviewUrl::App("notice.html".into()),
        )
        .title("BloogBase")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .visible(false)
        .initialization_script(format!("window.__NOTICES__ = {texts};"))
        .build()?;
        window.set_ignore_cursor_events(true)?;
        Ok(window)
    }

    fn show(window: &WebviewWindow, pid: u32, notice: Notice) {
        place(window, pid);
        let _ = window.eval(format!(
            "window.playNotice && window.playNotice({:?}, {})",
            notice.name(),
            notice.shown_for().as_millis()
        ));
        let _ = window.show();
    }

    /// Whether the key `vk` is down, wherever the keyboard's input goes.
    fn key_down(vk: u16) -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        // SAFETY: plain Win32 call.
        unsafe { GetAsyncKeyState(i32::from(vk)) as u16 & 0x8000 != 0 }
    }

    /// Whether a window of process `pid` has the keyboard.
    fn in_front(pid: u32) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        let mut front = 0;
        // SAFETY: plain Win32 calls; a null window gives process 0.
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut front) };
        front == pid
    }

    /// Lays `window` over the picture of DOSBox's window.
    fn place(window: &WebviewWindow, pid: u32) {
        if let Some((x, y, width, height)) = game_area(pid) {
            let _ = window.set_position(PhysicalPosition::new(x, y));
            let _ = window.set_size(PhysicalSize::new(width, height));
        }
    }

    /// The client area of the biggest visible window of process `pid`, in
    /// screen pixels: x, y, width, height.
    fn game_area(pid: u32) -> Option<(i32, i32, u32, u32)> {
        use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT, TRUE};
        use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetClientRect, GetWindowThreadProcessId, IsWindowVisible,
        };

        struct Search {
            pid: u32,
            best: Option<(i32, i32, u32, u32)>,
        }
        unsafe extern "system" fn each(window: HWND, search: LPARAM) -> i32 {
            // SAFETY: `search` is the `Search` passed to `EnumWindows` below.
            let search = unsafe { &mut *(search as *mut Search) };
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(window, &mut pid) };
            if pid != search.pid || unsafe { IsWindowVisible(window) } == 0 {
                return TRUE;
            }
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let mut origin = POINT { x: 0, y: 0 };
            // SAFETY: plain Win32 calls on a window handle we were given.
            if unsafe { GetClientRect(window, &mut rect) } == 0
                || unsafe { ClientToScreen(window, &mut origin) } == 0
            {
                return TRUE;
            }
            let (width, height) = (
                (rect.right - rect.left) as u32,
                (rect.bottom - rect.top) as u32,
            );
            let bigger = search.best.is_none_or(|(_, _, w, h)| {
                u64::from(width) * u64::from(height) > u64::from(w) * u64::from(h)
            });
            if width > 0 && height > 0 && bigger {
                search.best = Some((origin.x, origin.y, width, height));
            }
            TRUE
        }

        let mut search = Search { pid, best: None };
        // SAFETY: `search` outlives `EnumWindows`.
        unsafe { EnumWindows(Some(each), &mut search as *mut Search as LPARAM) };
        search.best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saves;

    fn keen4() -> &'static Game {
        crate::catalog::game("keen4").unwrap()
    }

    #[test]
    fn notice_windows_are_told_by_their_label() {
        assert!(is_notice_window(&format!("{WINDOW_LABEL}1234")));
        assert!(!is_notice_window("main"));
    }

    #[test]
    fn notices_are_on_until_turned_off() {
        let db = Db::open_in_memory().unwrap();
        assert!(enabled(&db).unwrap());
        set_enabled(&db, false).unwrap();
        assert!(!enabled(&db).unwrap());
        set_enabled(&db, true).unwrap();
        assert!(enabled(&db).unwrap());
    }

    #[test]
    fn knows_the_quicksave_slots_of_every_episode() {
        for name in [
            "SAVED9.CK1",
            "saved9.ck3",
            "SAVEGAM5.CK4",
            "SAVES/SAVEGAM5.CK6",
            "SAVEGM6.KDR",
            "KDGOLD5.SAV",
        ] {
            assert!(is_quick_slot(name), "{name}");
        }
        for name in ["SAVED8.CK1", "SAVEGAM0.CK4", "KDGOLD0.SAV", "CONFIG.CK4"] {
            assert!(!is_quick_slot(name), "{name}");
        }
    }

    #[test]
    fn repairs_before_the_start_say_whether_to_save_again() {
        let repair = |outcome| Repair {
            file: "SAVEGAM5.CK4".into(),
            slot: Some(6),
            outcome,
        };
        let (restored, removed) = (repair(Outcome::Restored), repair(Outcome::Removed));
        assert_eq!(Notice::of_repairs(&[]), None);
        assert_eq!(Notice::of_repairs(&[repair(Outcome::Failed)]), None);
        assert_eq!(
            Notice::of_repairs(std::slice::from_ref(&restored)),
            Some(Notice::SaveRestored)
        );
        assert_eq!(
            Notice::of_repairs(&[restored, removed]),
            Some(Notice::SaveSetAside)
        );
    }

    #[test]
    fn a_save_that_failed_stays_longer_than_one_that_worked() {
        assert!(Notice::SaveFailed.shown_for() > Notice::Saved.shown_for());
        assert!(Notice::SaveRestored.shown_for() > Notice::Saved.shown_for());
        assert!(Notice::SaveSetAside.shown_for() > Notice::Saved.shown_for());
    }

    #[test]
    fn the_page_gets_every_notice_in_the_language() {
        let de: serde_json::Value = serde_json::from_str(&texts("de")).unwrap();
        assert_eq!(de["lang"], "de");
        assert_eq!(de["saved"], "Spiel gespeichert");
        assert_eq!(de["nothingToLoad"], "Kein Schnellspeicherstand vorhanden");
        let en: serde_json::Value = serde_json::from_str(&texts("en")).unwrap();
        assert_eq!(en["lang"], "en");
        assert_eq!(en["saved"], "Game saved");
        assert_eq!(en["nothingToLoad"], "No quicksave available");
        assert_eq!(en["screenshot"], "Screenshot saved");
        assert_eq!(en["saveFailed"], "Saving failed");
        assert_eq!(de["saveFailed"], "Speichern fehlgeschlagen");
        assert_eq!(
            en["saveSetAside"],
            "An incomplete save was put aside. Please save again."
        );
        assert_eq!(
            de["saveRestored"],
            "Ein Spielstand war unvollständig. Die letzte vollständige Fassung ist wieder da."
        );
        assert_eq!(
            de["controllerTooLate"],
            "Controller erkannt. Starte das Spiel neu, um damit zu spielen."
        );
    }

    #[test]
    fn f6_and_f9_say_so_where_quicksave_isnt_available() {
        let watch = |mod_profile, quicksave| Watch {
            pid: 0,
            state: PathBuf::new(),
            capture: PathBuf::new(),
            game: keen4(),
            language: "en".into(),
            mod_profile,
            quicksave,
        };
        assert_eq!(watch(true, Some(QuickSave::BuiltIn)).unavailable(), None);
        assert_eq!(watch(false, None).unavailable(), None);
        // A mod's own QuickLoad doesn't need the QUICK slot.
        let own = watch(true, Some(QuickSave::ModsOwn));
        assert_eq!(own.unavailable(), None);
        assert!(!own.loads_quick_slot());
        assert!(watch(true, Some(QuickSave::BuiltIn)).loads_quick_slot());
        assert_eq!(
            watch(true, Some(QuickSave::ModPatches)).unavailable(),
            Some(Notice::NoQuickSaveMod)
        );
        assert_eq!(
            watch(false, Some(QuickSave::OtherVersion)).unavailable(),
            Some(Notice::NoQuickSaveGame)
        );
        let de: serde_json::Value = serde_json::from_str(&texts("de")).unwrap();
        assert_eq!(
            de["noQuickSaveMod"],
            "Schnellspeichern ist in dieser Mod nicht verfügbar"
        );
    }

    #[test]
    fn any_new_or_changed_save_is_a_save() {
        let tmp = tempfile::tempdir().unwrap();
        let before = saves::written_in(keen4(), tmp.path());
        fs::write(tmp.path().join("CONFIG.CK4"), b"settings").unwrap();
        let now = saves::written_in(keen4(), tmp.path());
        assert!(!saved(&before, &now), "settings aren't a save");
        fs::write(tmp.path().join("SAVEGAM0.CK4"), b"slot 1").unwrap();
        let now = saves::written_in(keen4(), tmp.path());
        assert!(saved(&before, &now));
        assert!(!saved(&now, &saves::written_in(keen4(), tmp.path())));
        assert!(!has_quick_save(&now));
        fs::write(tmp.path().join("SAVEGAM5.CK4"), b"quick").unwrap();
        assert!(has_quick_save(&saves::written_in(keen4(), tmp.path())));
    }

    #[test]
    fn a_new_png_is_a_screenshot() {
        let tmp = tempfile::tempdir().unwrap();
        let before = screenshots_in(tmp.path());
        fs::write(tmp.path().join("keen4_000.avi"), b"video").unwrap();
        assert!(!saved(&before, &screenshots_in(tmp.path())));
        fs::write(tmp.path().join("keen4_000.png"), b"png").unwrap();
        assert!(saved(&before, &screenshots_in(tmp.path())));
    }

    #[test]
    fn a_video_starts_and_is_saved_once() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let (recording, done) = ([0u8; 500], b"RIFF\0\0\0\0AVI ");
        // One cut off by a crash, long ago.
        fs::write(dir.join("video0001.avi"), recording).unwrap();
        let mut videos = Videos::new(dir);
        assert_eq!(videos.look(dir), None);

        // Still empty, as DOSBox writes through a buffer.
        fs::write(dir.join("video0002.avi"), b"").unwrap();
        assert_eq!(videos.look(dir), Some(Notice::VideoStarted));
        fs::write(dir.join("video0002.avi"), recording).unwrap();
        assert_eq!(videos.look(dir), None);
        // The picture's size changes: DOSBox goes on in a new file.
        fs::write(dir.join("video0002.avi"), done).unwrap();
        fs::write(dir.join("video0003.avi"), recording).unwrap();
        assert_eq!(videos.look(dir), None);
        fs::write(dir.join("video0003.avi"), done).unwrap();
        assert_eq!(videos.look(dir), Some(Notice::VideoSaved));
        assert_eq!(videos.look(dir), None);

        // Over between two looks.
        fs::write(dir.join("video0004.avi"), done).unwrap();
        assert_eq!(videos.look(dir), Some(Notice::VideoSaved));
    }

    #[test]
    fn looks_in_the_folders_a_mod_saves_in() {
        let tmp = tempfile::tempdir().unwrap();
        let mut game = keen4().clone();
        game.save_dirs = vec!["MOD".into()];
        fs::create_dir(tmp.path().join("MOD")).unwrap();
        fs::write(tmp.path().join("MOD/SAVEGAM5.CK4"), b"quick").unwrap();
        let saves = saves::written_in(&game, tmp.path());
        assert!(saves.contains_key("MOD/SAVEGAM5.CK4"));
        assert!(has_quick_save(&saves));
    }
}
