//! Notices over the game: "Game quicksaved" for a moment when QuickSave writes its
//! slot, and a word when QuickLoad's F9 finds no QUICK save. DOSBox Staging draws nothing it is told to, so the notice is a
//! window of our own: see-through, never focused, clicks go through it,
//! laid over DOSBox's picture while it shows (`notice.html`, `src/notice.ts`).
//! Windows only so far.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

/// The slots QuickSave writes, as file names without the extension:
/// Keen 1-3, Keen 4-6 and Keen Dreams (docs/patching.md).
const QUICK_SLOTS: [&str; 3] = ["SAVED9", "SAVEGAM5", "SAVEGM6"];

/// Whether `name` is a QuickSave slot of any episode.
fn is_quick_slot(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("");
    QUICK_SLOTS
        .iter()
        .any(|slot| slot.eq_ignore_ascii_case(stem))
}

/// The QuickSave slots in `state`, with when each last changed.
fn quick_saves(state: &Path) -> HashMap<String, SystemTime> {
    let Ok(entries) = fs::read_dir(state) else {
        return HashMap::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !is_quick_slot(&name) {
                return None;
            }
            Some((name, entry.metadata().ok()?.modified().ok()?))
        })
        .collect()
}

/// Whether a slot is new in `now` or changed since `before`.
fn saved(before: &HashMap<String, SystemTime>, now: &HashMap<String, SystemTime>) -> bool {
    now.iter().any(|(name, at)| before.get(name) != Some(at))
}

/// The notices, as the page knows them (`src/notice.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Notice {
    /// QuickSave wrote its slot.
    Saved,
    /// F9 with no QUICK save to load.
    NothingToLoad,
}

impl Notice {
    /// The name the page plays it by.
    fn name(self) -> &'static str {
        match self {
            Notice::Saved => "saved",
            Notice::NothingToLoad => "nothingToLoad",
        }
    }
}

/// The notices' texts in the app's `language`, as a JSON object by name.
fn texts(language: &str) -> String {
    let (saved, nothing) = if language.starts_with("de") {
        (
            "Spiel schnellgespeichert",
            "Kein Schnellspeicherstand vorhanden",
        )
    } else {
        ("Game quicksaved", "No quicksave available")
    };
    serde_json::json!({
        Notice::Saved.name(): saved,
        Notice::NothingToLoad.name(): nothing,
    })
    .to_string()
}

#[cfg(windows)]
pub use windows::follow;

#[cfg(not(windows))]
pub fn follow(
    _app: tauri::AppHandle,
    _pid: u32,
    _state: std::path::PathBuf,
    _language: &str,
    _done: std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
}

#[cfg(windows)]
mod windows {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use tauri::{
        AppHandle, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    };

    use super::{Notice, quick_saves, saved, texts};

    /// How often to look at the F9 key: often enough not to miss a tap.
    const TICK: Duration = Duration::from_millis(25);
    /// How often to look at the slots, in ticks (250 ms).
    const SLOTS_EVERY: u32 = 10;
    /// How long a notice stays: its animation in `notice.html` (3 s) and
    /// a little more, so it has faded out before the window hides.
    const SHOWN_FOR: Duration = Duration::from_millis(3100);
    /// A save the slots show in two looks in a row is one save.
    const SAME_SAVE: Duration = Duration::from_millis(600);

    /// While the game of DOSBox process `pid` runs, until `done`, shows
    /// "Game quicksaved" each time a QuickSave slot in `state` changes, and says so
    /// when F9 is pressed in the game's window with no QUICK save there.
    pub fn follow(app: AppHandle, pid: u32, state: PathBuf, language: &str, done: Arc<AtomicBool>) {
        let texts = texts(language);
        tauri::async_runtime::spawn(async move {
            let window = match notice_window(&app, pid, &texts) {
                Ok(window) => window,
                Err(e) => {
                    tracing::warn!("no notice window: {e}");
                    return;
                }
            };
            let mut before = quick_saves(&state);
            // When the notice showing started, and when it goes.
            let mut shown: Option<(Instant, Instant)> = None;
            let mut f9_was_down = false;
            let mut tick = 0u32;
            while !done.load(Ordering::Relaxed) {
                tokio::time::sleep(TICK).await;
                tick = tick.wrapping_add(1);

                let f9_down = f9_down() && in_front(pid);
                if f9_down && !f9_was_down && quick_saves(&state).is_empty() {
                    show(&window, pid, Notice::NothingToLoad);
                    shown = Some((Instant::now(), Instant::now() + SHOWN_FOR));
                }
                f9_was_down = f9_down;

                if tick.is_multiple_of(SLOTS_EVERY) {
                    let now = quick_saves(&state);
                    // A save written in several goes counts once; another
                    // save plays the notice again.
                    let same = shown.is_some_and(|(at, _)| at.elapsed() < SAME_SAVE);
                    if saved(&before, &now) && !same {
                        show(&window, pid, Notice::Saved);
                        shown = Some((Instant::now(), Instant::now() + SHOWN_FOR));
                    }
                    before = now;
                }

                match shown {
                    Some((_, until)) if Instant::now() >= until => {
                        let _ = window.hide();
                        shown = None;
                    }
                    // Follows the game's window while it shows.
                    Some(_) if tick.is_multiple_of(SLOTS_EVERY) => place(&window, pid),
                    _ => {}
                }
            }
            let _ = window.destroy();
        });
    }

    /// The notice's window, hidden until it has something to say. Has no
    /// capability, so its page can't call the app.
    fn notice_window(app: &AppHandle, pid: u32, texts: &str) -> tauri::Result<WebviewWindow> {
        let window = WebviewWindowBuilder::new(
            app,
            format!("notice-{pid}"),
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
            "window.playNotice && window.playNotice({:?})",
            notice.name()
        ));
        let _ = window.show();
    }

    /// Whether F9 is down, wherever the keyboard's input goes.
    fn f9_down() -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_F9};
        // SAFETY: plain Win32 call.
        unsafe { GetAsyncKeyState(i32::from(VK_F9)) as u16 & 0x8000 != 0 }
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

    #[test]
    fn knows_the_quicksave_slots_of_every_episode() {
        for name in [
            "SAVED9.CK1",
            "saved9.ck3",
            "SAVEGAM5.CK4",
            "SAVEGAM5.CK6",
            "SAVEGM6.KDR",
        ] {
            assert!(is_quick_slot(name), "{name}");
        }
        for name in ["SAVED8.CK1", "SAVEGAM0.CK4", "CONFIG.CK4"] {
            assert!(!is_quick_slot(name), "{name}");
        }
    }

    #[test]
    fn the_page_gets_every_notice_in_the_language() {
        let de: serde_json::Value = serde_json::from_str(&texts("de")).unwrap();
        assert_eq!(de["saved"], "Spiel schnellgespeichert");
        assert_eq!(de["nothingToLoad"], "Kein Schnellspeicherstand vorhanden");
        let en: serde_json::Value = serde_json::from_str(&texts("en")).unwrap();
        assert_eq!(en["saved"], "Game quicksaved");
        assert_eq!(en["nothingToLoad"], "No quicksave available");
    }

    #[test]
    fn a_new_or_changed_slot_is_a_save() {
        let tmp = tempfile::tempdir().unwrap();
        let before = quick_saves(tmp.path());
        fs::write(tmp.path().join("SAVEGAM0.CK4"), b"slot 1").unwrap();
        assert!(!saved(&before, &quick_saves(tmp.path())));
        fs::write(tmp.path().join("SAVEGAM5.CK4"), b"quick").unwrap();
        let now = quick_saves(tmp.path());
        assert!(saved(&before, &now));
        assert!(!saved(&now, &quick_saves(tmp.path())));
    }
}
