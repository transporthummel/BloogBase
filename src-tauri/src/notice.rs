//! A notice over the game: "Saved" for a moment when QuickSave writes its
//! slot. DOSBox Staging draws nothing it is told to, so the notice is a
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

/// The notice's text in the app's `language`.
fn saved_text(language: &str) -> &'static str {
    if language.starts_with("de") {
        "Gespeichert"
    } else {
        "Saved"
    }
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

    use super::{quick_saves, saved, saved_text};

    /// How often to look at the slots.
    const EVERY: Duration = Duration::from_millis(250);
    /// How long the notice stays.
    const SHOWN_FOR: Duration = Duration::from_millis(1800);

    /// While the game of DOSBox process `pid` runs, until `done`, shows the
    /// notice each time a QuickSave slot in `state` changes.
    pub fn follow(app: AppHandle, pid: u32, state: PathBuf, language: &str, done: Arc<AtomicBool>) {
        let text = saved_text(language);
        tauri::async_runtime::spawn(async move {
            let window = match notice_window(&app, pid, text) {
                Ok(window) => window,
                Err(e) => {
                    tracing::warn!("no notice window: {e}");
                    return;
                }
            };
            let mut before = quick_saves(&state);
            let mut until: Option<Instant> = None;
            while !done.load(Ordering::Relaxed) {
                tokio::time::sleep(EVERY).await;
                let now = quick_saves(&state);
                if saved(&before, &now) {
                    // A save written in several goes counts once.
                    if until.is_none() {
                        show(&window, pid);
                    }
                    until = Some(Instant::now() + SHOWN_FOR);
                }
                before = now;
                match until {
                    Some(at) if Instant::now() >= at => {
                        let _ = window.hide();
                        until = None;
                    }
                    // Follows the game's window while it shows.
                    Some(_) => place(&window, pid),
                    None => {}
                }
            }
            let _ = window.destroy();
        });
    }

    /// The notice's window, hidden until a save. Has no capability, so its
    /// page can't call the app.
    fn notice_window(app: &AppHandle, pid: u32, text: &str) -> tauri::Result<WebviewWindow> {
        let text = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into());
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
        .initialization_script(format!("window.__NOTICE__ = {text};"))
        .build()?;
        window.set_ignore_cursor_events(true)?;
        Ok(window)
    }

    fn show(window: &WebviewWindow, pid: u32) {
        place(window, pid);
        let _ = window.eval("window.replayNotice && window.replayNotice()");
        let _ = window.show();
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
