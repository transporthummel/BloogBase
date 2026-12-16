//! View (Share), LB and RB of the controllers while a game runs, for the
//! notices over it (`notice.rs`): DOSBox presses F6 and F9 inside the game
//! for them (`keymap.rs`), where the app can't see them. Windows only, as the
//! notices.

// Elsewhere only the tests use it.
#![cfg_attr(not(windows), allow(dead_code))]

use std::time::{Duration, Instant};

/// The buttons held down, by their place on an Xbox controller.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Held {
    pub view: bool,
    pub lb: bool,
    pub rb: bool,
}

impl Held {
    fn or(self, other: Held) -> Held {
        Held {
            view: self.view || other.view,
            lb: self.lb || other.lb,
            rb: self.rb || other.rb,
        }
    }
}

/// The buttons in an input report of a PlayStation controller, its ID in
/// byte 0; `None` for reports without them. Layouts as in Linux's
/// `hid-playstation.c`. `product`: its USB product ID (`controller.rs`).
pub fn playstation(product: u32, report: &[u8]) -> Option<Held> {
    let dualsense = matches!(product, 0x0CE6 | 0x0DF2);
    let at = match (dualsense, report.first()?) {
        // By cable; over Bluetooth the same ID has the DualShock 4's layout.
        (true, 0x01) if report.len() == 64 => 9,
        (_, 0x01) => 6,
        // Over Bluetooth, once a program has switched on the long reports.
        (false, 0x11) => 8,
        (true, 0x31) => 10,
        _ => return None,
    };
    let buttons = report.get(at)?;
    Some(Held {
        view: buttons & 0x10 != 0,
        lb: buttons & 0x01 != 0,
        rb: buttons & 0x02 != 0,
    })
}

/// How long View+LB may be held to count as QuickLoad where LB also picks
/// letters: held longer, the player is naming a save.
const TAP: Duration = Duration::from_millis(400);

/// Tells QuickSave and QuickLoad from the buttons held.
pub struct Taps {
    /// View+LB held is the second layer of letters too (Keen 4-6, Dreams).
    letters: bool,
    before: Held,
    /// Since when LB is held with View, if View was there first.
    loading: Option<Instant>,
}

impl Taps {
    pub fn new(letters: bool) -> Self {
        Taps {
            letters,
            before: Held::default(),
            loading: None,
        }
    }

    /// Whether QuickSave and QuickLoad were just pressed, given what's held
    /// `now`. With `letters`, QuickLoad counts when it's let go.
    pub fn look(&mut self, held: Held, now: Instant) -> (bool, bool) {
        let save = held.view && held.rb && !self.before.rb;
        let mut load = false;
        if held.view && held.lb {
            if !self.before.lb {
                self.loading = Some(now);
                load = !self.letters;
            }
        } else if let Some(since) = self.loading.take() {
            load = self.letters && now.duration_since(since) < TAP;
        }
        self.before = held;
        (save, load)
    }
}

#[cfg(windows)]
pub use windows::Pads;

#[cfg(windows)]
mod windows {
    use std::collections::HashMap;
    use std::io;
    use std::ptr::{null, null_mut};
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::XboxController::{
        XINPUT_GAMEPAD_BACK, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_RIGHT_SHOULDER,
        XINPUT_STATE, XInputGetState,
    };
    use windows_sys::Win32::UI::Input::{
        GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
        RIDEV_INPUTSINK, RIDEV_REMOVE, RIM_TYPEHID, RegisterRawInputDevices,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
        PostThreadMessageW, WM_INPUT, WM_QUIT,
    };

    use super::{Held, playstation};
    use crate::controller::playstation_product;

    /// How often to look for Xbox controllers in empty slots, which is slow,
    /// and for PlayStation controllers that are gone.
    const LOOK_FOR_PADS: Duration = Duration::from_secs(2);

    /// All connected controllers together, also while another window has the
    /// keyboard.
    pub struct Pads {
        slots: [bool; 4],
        looked: Option<Instant>,
    }

    impl Pads {
        pub fn open() -> Pads {
            let mut shared = shared();
            if shared.users == 0 {
                shared.thread = start(shared.reports.clone());
            }
            shared.users += 1;
            Pads {
                slots: [false; 4],
                looked: None,
            }
        }

        pub fn held(&mut self) -> Held {
            let now = Instant::now();
            let look = self
                .looked
                .is_none_or(|at| now.duration_since(at) >= LOOK_FOR_PADS);
            if look {
                self.looked = Some(now);
            }
            let mut all = Held::default();
            let mut add = |held: Held| all = all.or(held);
            // A press is one controller's: View of one and LB of another
            // together hardly ever happen.
            for (slot, connected) in (0..).zip(&mut self.slots) {
                if *connected || look {
                    let held = xbox(slot);
                    *connected = held.is_some();
                    add(held.unwrap_or_default());
                }
            }
            add(reported(&mut lock(&shared().reports), look, |device| {
                playstation_product(device as _).is_some()
            }));
            all
        }
    }

    /// What the PlayStation controllers hold by their last reports. Some
    /// report only when something changes, so silence means nothing; with
    /// `look`, those no longer `connected` go.
    pub(super) fn reported(
        reports: &mut HashMap<usize, Held>,
        look: bool,
        connected: impl Fn(usize) -> bool,
    ) -> Held {
        if look {
            reports.retain(|device, _| connected(*device));
        }
        reports
            .values()
            .fold(Held::default(), |all, held| all.or(*held))
    }

    impl Drop for Pads {
        fn drop(&mut self) {
            let mut shared = shared();
            shared.users -= 1;
            if shared.users == 0
                && let Some((id, thread)) = shared.thread.take()
            {
                // SAFETY: plain Win32 call; the thread runs until this.
                unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) };
                // Before the next game may register anew.
                let _ = thread.join();
                lock(&shared.reports).clear();
            }
        }
    }

    /// The buttons of the Xbox controller in an XInput slot, if there's one.
    fn xbox(slot: u32) -> Option<Held> {
        let mut state = XINPUT_STATE::default();
        // SAFETY: XInputGetState only writes into the state we pass.
        if unsafe { XInputGetState(slot, &mut state) } != ERROR_SUCCESS {
            return None;
        }
        let down = |button| state.Gamepad.wButtons & button != 0;
        Some(Held {
            view: down(XINPUT_GAMEPAD_BACK),
            lb: down(XINPUT_GAMEPAD_LEFT_SHOULDER),
            rb: down(XINPUT_GAMEPAD_RIGHT_SHOULDER),
        })
    }

    /// The last report of each PlayStation controller, by device handle.
    type Reports = Arc<Mutex<HashMap<usize, Held>>>;

    /// Windows keeps one Raw Input registration per kind of device and
    /// process, so all running games share one thread.
    #[derive(Default)]
    struct Shared {
        users: usize,
        thread: Option<(u32, JoinHandle<()>)>,
        reports: Reports,
    }

    /// Whether PlayStation controllers are read.
    #[cfg(test)]
    pub fn reading() -> bool {
        shared().thread.is_some()
    }

    fn shared() -> MutexGuard<'static, Shared> {
        static SHARED: std::sync::LazyLock<Mutex<Shared>> =
            std::sync::LazyLock::new(Mutex::default);
        lock(&SHARED)
    }

    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts the thread that reads PlayStation controllers, and its ID;
    /// `None` if Windows doesn't let it, then only Xbox controllers count.
    fn start(reports: Reports) -> Option<(u32, JoinHandle<()>)> {
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("pads".into())
            .spawn(move || read_playstation(&reports, &tx))
            .ok()?;
        match rx.recv() {
            Ok(Ok(id)) => Some((id, thread)),
            Ok(Err(e)) => {
                tracing::warn!("no notices for PlayStation controllers: {e}");
                None
            }
            Err(_) => None,
        }
    }

    /// Registers for game controllers' reports, sends its thread ID once it
    /// gets them, and keeps the last of each until `WM_QUIT`.
    fn read_playstation(reports: &Reports, ready: &mpsc::Sender<io::Result<u32>>) {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: a window only for messages, of a class Windows brings; its
        // name ends in a zero.
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            )
        };
        if window.is_null() {
            let _ = ready.send(Err(io::Error::last_os_error()));
            return;
        }
        // Generic desktop page, game pads; also while in the background.
        let mut pads = RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x05,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: window,
        };
        let size = size_of::<RAWINPUTDEVICE>() as u32;
        // SAFETY: one entry of `size` bytes.
        if unsafe { RegisterRawInputDevices(&pads, 1, size) } != 0 {
            // SAFETY: plain Win32 call.
            let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
            let mut products: HashMap<usize, Option<u32>> = HashMap::new();
            let mut message = MSG::default();
            // SAFETY: fills the message we pass; 0 is WM_QUIT, -1 an error.
            while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
                if message.message == WM_INPUT {
                    read(message.lParam as HRAWINPUT, &mut products, reports);
                }
                // SAFETY: a message from GetMessageW; frees the input.
                unsafe { DispatchMessageW(&message) };
            }
            pads.dwFlags = RIDEV_REMOVE;
            pads.hwndTarget = null_mut();
            // SAFETY: as above.
            unsafe { RegisterRawInputDevices(&pads, 1, size) };
        } else {
            let _ = ready.send(Err(io::Error::last_os_error()));
        }
        // SAFETY: this thread's own window.
        unsafe { DestroyWindow(window) };
    }

    /// Keeps what a PlayStation controller's report says.
    fn read(input: HRAWINPUT, products: &mut HashMap<usize, Option<u32>>, reports: &Reports) {
        let header = size_of::<RAWINPUTHEADER>() as u32;
        let mut size = 0u32;
        // SAFETY: a null buffer asks only for the size.
        unsafe { GetRawInputData(input, RID_INPUT, null_mut(), &mut size, header) };
        if (size as usize) < size_of::<RAWINPUTHEADER>() {
            return;
        }
        // In u64s, so it's aligned for RAWINPUT, and at least as large.
        let len = (size as usize).max(size_of::<RAWINPUT>()).div_ceil(8);
        let mut buffer = vec![0u64; len];
        // SAFETY: the buffer has at least `size` bytes.
        let read = unsafe {
            GetRawInputData(
                input,
                RID_INPUT,
                buffer.as_mut_ptr().cast(),
                &mut size,
                header,
            )
        };
        if read == u32::MAX {
            return;
        }
        // SAFETY: aligned, large enough and filled by Windows.
        let raw = unsafe { &*buffer.as_ptr().cast::<RAWINPUT>() };
        if raw.header.dwType != RIM_TYPEHID {
            return;
        }
        let device = raw.header.hDevice;
        let product = products
            .entry(device as usize)
            .or_insert_with(|| playstation_product(device));
        let Some(product) = *product else {
            return;
        };
        // SAFETY: a HID device's input fills the `hid` variant.
        let hid = unsafe { &raw.data.hid };
        let start = hid.bRawData.as_ptr() as usize - buffer.as_ptr() as usize;
        let (each, count) = (hid.dwSizeHid as usize, hid.dwCount as usize);
        // SAFETY: the buffer's own bytes.
        let bytes =
            unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), buffer.len() * 8) };
        // Several reports may come at once; the last one counts.
        let Some(last) = count.checked_sub(1) else {
            return;
        };
        let at = start + last * each;
        if let Some(held) = bytes
            .get(at..at + each)
            .and_then(|report| playstation(product, report))
        {
            lock(reports).insert(device as usize, held);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Games share the reading thread: the next one still gets it after the
    /// first ended, and after all ended.
    #[cfg(windows)]
    #[test]
    fn games_come_and_go() {
        let first = Pads::open();
        let mut second = Pads::open();
        drop(first);
        assert!(windows::reading());
        second.held();
        drop(second);
        assert!(!windows::reading());
        let _third = Pads::open();
        assert!(windows::reading());
    }

    const LOAD: Held = Held {
        view: true,
        lb: true,
        rb: false,
    };
    const SAVE: Held = Held {
        view: true,
        lb: false,
        rb: true,
    };
    const NONE: Held = Held {
        view: false,
        lb: false,
        rb: false,
    };

    /// What `Taps` says to each state, `ms` after the start.
    fn taps(letters: bool, states: &[(u64, Held)]) -> Vec<(bool, bool)> {
        let start = Instant::now();
        let mut taps = Taps::new(letters);
        states
            .iter()
            .map(|&(ms, h)| taps.look(h, start + Duration::from_millis(ms)))
            .collect()
    }

    /// Some pads report only when something changes: a button held stays held
    /// until the pad says otherwise or is gone.
    #[cfg(windows)]
    #[test]
    fn a_silent_pad_keeps_its_buttons_until_its_gone() {
        let mut reports = std::collections::HashMap::from([(1, LOAD)]);
        assert_eq!(windows::reported(&mut reports, false, |_| true), LOAD);
        assert_eq!(windows::reported(&mut reports, true, |_| true), LOAD);
        assert_eq!(windows::reported(&mut reports, true, |_| false), NONE);
    }

    #[test]
    fn keen_1_3_load_at_once_and_only_once() {
        let said = taps(false, &[(0, NONE), (25, LOAD), (50, LOAD), (75, NONE)]);
        assert_eq!(
            said,
            [
                (false, false),
                (false, true),
                (false, false),
                (false, false)
            ]
        );
    }

    #[test]
    fn with_letters_only_a_short_press_loads() {
        assert_eq!(
            taps(true, &[(0, LOAD), (200, NONE)]),
            [(false, false), (false, true)]
        );
        assert_eq!(
            taps(true, &[(0, LOAD), (900, NONE)]),
            [(false, false), (false, false)]
        );
    }

    #[test]
    fn view_and_rb_save_in_every_series() {
        for letters in [true, false] {
            assert_eq!(
                taps(letters, &[(0, SAVE), (25, SAVE)]),
                [(true, false), (false, false)]
            );
        }
    }

    #[test]
    fn the_bumpers_alone_are_pogo() {
        // View only comes while LB and RB are already held.
        let pogo = Held {
            view: false,
            lb: true,
            rb: true,
        };
        let late = Held { view: true, ..pogo };
        for letters in [true, false] {
            let said = taps(letters, &[(0, pogo), (25, late), (50, NONE)]);
            assert_eq!(said, [(false, false); 3]);
        }
    }

    #[test]
    fn reads_playstation_reports() {
        for (product, id, len, byte) in [
            (0x09CC, 0x01, 64, 6),
            (0x09CC, 0x11, 547, 8),
            (0x0CE6, 0x01, 64, 9),
            (0x0CE6, 0x01, 78, 6),
            (0x0CE6, 0x31, 78, 10),
        ] {
            let mut report = vec![0u8; len];
            report[0] = id;
            assert_eq!(playstation(product, &report), Some(NONE));
            report[byte] = 0x11;
            assert_eq!(
                playstation(product, &report),
                Some(LOAD),
                "{product:#x} {id:#x}"
            );
            report[byte] = 0x12;
            assert_eq!(playstation(product, &report), Some(SAVE));
        }
        assert_eq!(playstation(0x09CC, &[0x01, 0]), None);
        assert_eq!(playstation(0x09CC, &[0x02; 64]), None);
    }
}
