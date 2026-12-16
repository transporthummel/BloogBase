//! Letter keys on non-US keyboard layouts. Keen and most DOS games read raw
//! scancodes, so DOSBox's `keyboard_layout` doesn't reach them: on a German
//! keyboard the key labelled Y arrives as Z. A DOSBox mapper file that binds
//! each emulated letter to the host key that types it fixes that.
//!
//! A mapper file replaces all of DOSBox's default bindings, so it repeats
//! them (DOSBox Staging 0.83, `CreateDefaultBinds` in `gui/mapper.cpp`) and
//! only moves the letters.
//!
//! It also puts an Xbox controller on the keys the game plays with, so games
//! need no joystick setup or calibration, and on its menu keys while View
//! is held. Those keys are the game's own (its settings file, with the
//! global settings), so each profile has a mapper file of its own, written
//! at every start.

use crate::catalog::Engine;
use crate::controller::Controller;
use crate::dosconf::write_if_changed;
use crate::error::Result;
use crate::game_settings::ActionKeys;
use crate::paths::AppPaths;

mod host;

/// The host key (SDL scancode) of each letter on the active keyboard layout,
/// empty where it can't be told. Asked on the main thread, where the
/// systems answer.
pub async fn host_letters<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Vec<(char, u16)> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    if let Err(e) = app.run_on_main_thread(move || {
        let _ = tx.send(host::letters());
    }) {
        tracing::warn!("could not ask for the keyboard layout: {e}");
        return Vec::new();
    }
    rx.await.unwrap_or_default()
}

/// DOSBox's emulated keys and their default host key (SDL scancode).
#[rustfmt::skip]
const KEYS: &[(&str, u16)] = &[
    ("f1", 58), ("f2", 59), ("f3", 60), ("f4", 61), ("f5", 62), ("f6", 63),
    ("f7", 64), ("f8", 65), ("f9", 66), ("f10", 67), ("f11", 68), ("f12", 69),
    ("1", 30), ("2", 31), ("3", 32), ("4", 33), ("5", 34), ("6", 35),
    ("7", 36), ("8", 37), ("9", 38), ("0", 39),
    ("a", 4), ("b", 5), ("c", 6), ("d", 7), ("e", 8), ("f", 9), ("g", 10),
    ("h", 11), ("i", 12), ("j", 13), ("k", 14), ("l", 15), ("m", 16),
    ("n", 17), ("o", 18), ("p", 19), ("q", 20), ("r", 21), ("s", 22),
    ("t", 23), ("u", 24), ("v", 25), ("w", 26), ("x", 27), ("y", 28),
    ("z", 29),
    ("space", 44), ("esc", 41), ("equals", 46), ("grave", 53), ("tab", 43),
    ("enter", 40), ("bspace", 42), ("lbracket", 47), ("rbracket", 48),
    ("minus", 45), ("capslock", 57), ("semicolon", 51), ("quote", 52),
    ("backslash", 49), ("lshift", 225), ("rshift", 229), ("lalt", 226),
    ("ralt", 230), ("lctrl", 224), ("rctrl", 228), ("lgui", 227),
    ("rgui", 231), ("comma", 54), ("period", 55), ("slash", 56),
    ("printscreen", 70), ("scrolllock", 71), ("pause", 72), ("pagedown", 78),
    ("pageup", 75), ("insert", 73), ("home", 74), ("delete", 76), ("end", 77),
    ("up", 82), ("left", 80), ("down", 81), ("right", 79),
    ("kp_1", 89), ("kp_2", 90), ("kp_3", 91), ("kp_4", 92), ("kp_5", 93),
    ("kp_6", 94), ("kp_7", 95), ("kp_8", 96), ("kp_9", 97), ("kp_0", 98),
    ("numlock", 83), ("kp_divide", 84), ("kp_multiply", 85), ("kp_minus", 86),
    ("kp_plus", 87), ("kp_period", 99), ("kp_enter", 88),
    ("oem102", 100), ("abnt1", 135),
];

/// Everything after the keys, as DOSBox Staging 0.83 binds it on Windows and
/// Linux. Hotkeys of machines BloogBase doesn't emulate are left out, and
/// so are Ctrl+F9 (quit), Ctrl+F6 (record audio) and Ctrl+Alt+F6 (record
/// MIDI): with jump on Ctrl and pogo on Alt, they would catch QuickLoad's F9
/// and QuickSave's F6. macOS
/// gets the same, so its hotkeys are on Ctrl instead of Staging's ⌘ there
/// (⌘+F5 also turns on VoiceOver); the Controls, Screenshots and Videos tabs
/// say so.
const REST: &str = "\
mod_1 \"key 228\" \"key 224\"
mod_2 \"key 230\" \"key 226\"
mod_3 \"key 231\" \"key 227\"
hand_mapper \"key 58 mod1\"
hand_fullscr \"key 40 mod2\"
hand_restart \"key 74 mod1 mod2\"
hand_capmouse \"key 67 mod1\"
hand_pause \"key 72 mod2\"
hand_mute \"key 65 mod1\"
hand_speedlock \"key 69 mod2\"
hand_cycledown \"key 68 mod1\"
hand_cycleup \"key 69 mod1\"
hand_reloadshader \"key 59 mod1\"
hand_previmageadj \"key 66 mod3\"
hand_nextimageadj \"key 67 mod3\"
hand_decimageadj \"key 68 mod3\"
hand_incimageadj \"key 69 mod3\"
hand_scrshot \"key 62 mod1\"
hand_rendshot \"key 62 mod2\"
hand_video \"key 64 mod1\"
hand_swapimg \"key 61 mod1\"
jbutton_0_0 \"stick_0 button 0\"
jbutton_0_1 \"stick_0 button 1\"
jbutton_0_2 \"stick_0 button 2\"
jbutton_0_3 \"stick_0 button 3\"
jbutton_0_4 \"stick_0 button 4\"
jbutton_0_5 \"stick_0 button 5\"
jbutton_1_0 \"stick_1 button 0\"
jbutton_1_1 \"stick_1 button 1\"
jaxis_0_0- \"stick_0 axis 0 0\"
jaxis_0_0+ \"stick_0 axis 0 1\"
jaxis_0_1- \"stick_0 axis 1 0\"
jaxis_0_1+ \"stick_0 axis 1 1\"
jaxis_0_2- \"stick_0 axis 2 0\"
jaxis_0_2+ \"stick_0 axis 2 1\"
jaxis_0_3- \"stick_0 axis 3 0\"
jaxis_0_3+ \"stick_0 axis 3 1\"
jaxis_1_0- \"stick_1 axis 0 0\"
jaxis_1_0+ \"stick_1 axis 0 1\"
jaxis_1_1- \"stick_1 axis 1 0\"
jaxis_1_1+ \"stick_1 axis 1 1\"
jhat_0_0_0 \"stick_0 hat 0 1\"
jhat_0_0_1 \"stick_0 hat 0 2\"
jhat_0_0_2 \"stick_0 hat 0 4\"
jhat_0_0_3 \"stick_0 hat 0 8\"
";

/// A controller input, named after its place on an Xbox controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    View,
    Menu,
    /// The sticks pressed in.
    LsClick,
    RsClick,
    Up,
    Right,
    Down,
    Left,
    LsUp,
    LsRight,
    LsDown,
    LsLeft,
    RsUp,
    RsRight,
    RsDown,
    RsLeft,
    Lt,
    Rt,
}

/// How SDL2 numbers a controller's inputs, which depends on the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Numbering {
    /// Windows, where SDL2 reads Xbox controllers through XInput or Raw
    /// Input and PlayStation controllers itself (HIDAPI). macOS is taken to
    /// number them alike (not measured).
    Windows,
    /// Linux, where SDL2 reads every controller through the kernel's evdev.
    Linux,
}

impl Numbering {
    /// The numbering of the system BloogBase runs on.
    pub const HOST: Numbering = if cfg!(target_os = "linux") {
        Numbering::Linux
    } else {
        Numbering::Windows
    };
}

/// How DOSBox names an input of the first controller.
fn binding(numbering: Numbering, pad: Controller, input: Input) -> &'static str {
    match numbering {
        Numbering::Windows => sdl(pad, input),
        Numbering::Linux => sdl_linux(pad, input),
    }
}

/// How DOSBox names an input of the first controller, as SDL2 numbers it
/// on Windows, on each layout. An Xbox controller (XInput or Raw Input): buttons A 0,
/// B 1, X 2, Y 3, LB 4, RB 5, View 6, Menu 7, left stick click 8, right
/// stick click 9; the D-pad is hat 0 (up 1, right 2, down 4, left 8). A
/// PlayStation controller (HIDAPI): Cross 0, Circle 1, Square 2, Triangle 3,
/// Share 4, PS 5, Options 6, L3 7, R3 8, L1 9, R1 10, D-pad buttons up 11,
/// down 12, left 13, right 14, touchpad 15; no hat. Both: axes left stick 0
/// and 1, right stick 2 and 3, triggers 4 and 5 (at rest at the negative
/// end).
fn sdl(pad: Controller, input: Input) -> &'static str {
    use Input::*;
    let ps = pad == Controller::Playstation;
    match input {
        A => "stick_0 button 0",
        B => "stick_0 button 1",
        X => "stick_0 button 2",
        Y => "stick_0 button 3",
        Lb if ps => "stick_0 button 9",
        Lb => "stick_0 button 4",
        Rb if ps => "stick_0 button 10",
        Rb => "stick_0 button 5",
        View if ps => "stick_0 button 4",
        View => "stick_0 button 6",
        Menu if ps => "stick_0 button 6",
        Menu => "stick_0 button 7",
        LsClick if ps => "stick_0 button 7",
        LsClick => "stick_0 button 8",
        RsClick if ps => "stick_0 button 8",
        RsClick => "stick_0 button 9",
        Up if ps => "stick_0 button 11",
        Up => "stick_0 hat 0 1",
        Right if ps => "stick_0 button 14",
        Right => "stick_0 hat 0 2",
        Down if ps => "stick_0 button 12",
        Down => "stick_0 hat 0 4",
        Left if ps => "stick_0 button 13",
        Left => "stick_0 hat 0 8",
        LsUp => "stick_0 axis 1 0",
        LsRight => "stick_0 axis 0 1",
        LsDown => "stick_0 axis 1 1",
        LsLeft => "stick_0 axis 0 0",
        RsUp => "stick_0 axis 3 0",
        RsRight => "stick_0 axis 2 1",
        RsDown => "stick_0 axis 3 1",
        RsLeft => "stick_0 axis 2 0",
        Lt => "stick_0 axis 4 1",
        Rt => "stick_0 axis 5 1",
    }
}

/// How DOSBox names an input of the first controller, as SDL2 numbers it
/// on Linux (evdev), on each layout: buttons and axes in the order of the
/// kernel's codes, so the same rule for both. An Xbox controller (xpad): A
/// 0, B 1, X 2, Y 3, LB 4, RB 5, View 6, Menu 7, Xbox 8, left stick click
/// 9, right stick click 10. A DualShock 4 (hid-playstation, measured
/// 2026-11-12): Cross 0, Circle 1, Triangle 2, Square 3, L1 4, R1 5, L2 6,
/// R2 7, Share 8, Options 9, PS 10, L3 11, R3 12. Both: the D-pad is hat 0;
/// axes left stick 0 and 1, left trigger 2, right stick 3 and 4, right
/// trigger 5 (triggers at rest at the negative end).
fn sdl_linux(pad: Controller, input: Input) -> &'static str {
    use Input::*;
    let ps = pad == Controller::Playstation;
    match input {
        A => "stick_0 button 0",
        B => "stick_0 button 1",
        X if ps => "stick_0 button 3",
        X => "stick_0 button 2",
        Y if ps => "stick_0 button 2",
        Y => "stick_0 button 3",
        Lb => "stick_0 button 4",
        Rb => "stick_0 button 5",
        View if ps => "stick_0 button 8",
        View => "stick_0 button 6",
        Menu if ps => "stick_0 button 9",
        Menu => "stick_0 button 7",
        LsClick if ps => "stick_0 button 11",
        LsClick => "stick_0 button 9",
        RsClick if ps => "stick_0 button 12",
        RsClick => "stick_0 button 10",
        Up => "stick_0 hat 0 1",
        Right => "stick_0 hat 0 2",
        Down => "stick_0 hat 0 4",
        Left => "stick_0 hat 0 8",
        LsUp => "stick_0 axis 1 0",
        LsRight => "stick_0 axis 0 1",
        LsDown => "stick_0 axis 1 1",
        LsLeft => "stick_0 axis 0 0",
        RsUp => "stick_0 axis 4 0",
        RsRight => "stick_0 axis 3 1",
        RsDown => "stick_0 axis 4 1",
        RsLeft => "stick_0 axis 3 0",
        Lt => "stick_0 axis 2 1",
        Rt => "stick_0 axis 5 1",
    }
}

/// With View held (DOSBox's third modifier).
const V: &str = " mod3";
/// With View and LB held (and the first modifier).
const VL: &str = " mod1 mod3";

/// Events and the inputs bound to them, each with the modifiers it needs.
///
/// Each menu key has a button of its own: Keen answers a question with the
/// last key pressed, so a button pressing two keys only gives the second.
type Pad = &'static [(&'static str, &'static [(Input, &'static str)])];

/// Menus in Keen 1-3, with View held.
const MENU_VORTICONS: Pad = {
    use Input::*;
    &[
        // View+A: confirm; View+B: the title screen.
        ("key_enter", &[(A, V)]),
        ("key_t", &[(B, V)]),
        // View+X: no; View+Y: yes.
        ("key_n", &[(X, V)]),
        ("key_y", &[(Y, V)]),
        // View+Menu: quit to DOS.
        ("key_d", &[(Menu, V)]),
        // View+left stick click: save. The stick's directions would open it by
        // accident when View is pressed while running.
        ("key_f5", &[(LsClick, V)]),
        // Save slots. View+right stick up, right, down, left: 1-4; View+D-pad:
        // 5-8; View+right stick click: 9.
        ("key_1", &[(RsUp, V)]),
        ("key_2", &[(RsRight, V)]),
        ("key_3", &[(RsDown, V)]),
        ("key_4", &[(RsLeft, V)]),
        ("key_5", &[(Up, V)]),
        ("key_6", &[(Right, V)]),
        ("key_7", &[(Down, V)]),
        ("key_8", &[(Left, V)]),
        ("key_9", &[(RsClick, V)]),
    ]
};

/// Menus in Keen 4-6 and Keen Dreams, with View held.
const MENU_GALAXY: Pad = {
    use Input::*;
    &[
        // View+A: confirm; View+B: back.
        ("key_enter", &[(A, V)]),
        ("key_esc", &[(B, V)]),
        // View+X: no; View+Y: yes.
        ("key_n", &[(X, V)]),
        ("key_y", &[(Y, V)]),
        // Letters for naming a save. View+LB is a second layer: LB pressed with
        // View held is DOSBox's first modifier (and not pogo).
        ("mod_1", &[(Lb, V)]),
        // View+D-pad up, right, down, left: A-D; View+LB: O-R.
        ("key_a", &[(Up, V)]),
        ("key_b", &[(Right, V)]),
        ("key_c", &[(Down, V)]),
        ("key_d", &[(Left, V)]),
        ("key_o", &[(Up, VL)]),
        ("key_p", &[(Right, VL)]),
        ("key_q", &[(Down, VL)]),
        ("key_r", &[(Left, VL)]),
        // View+right stick up, right, down, left, click: E-I; View+LB: S-W.
        ("key_e", &[(RsUp, V)]),
        ("key_f", &[(RsRight, V)]),
        ("key_g", &[(RsDown, V)]),
        ("key_h", &[(RsLeft, V)]),
        ("key_i", &[(RsClick, V)]),
        ("key_s", &[(RsUp, VL)]),
        ("key_t", &[(RsRight, VL)]),
        ("key_u", &[(RsDown, VL)]),
        ("key_v", &[(RsLeft, VL)]),
        ("key_w", &[(RsClick, VL)]),
        // View+left stick up, right, down, left, click: J-N; View+LB: X, Y, Z,
        // space, backspace.
        ("key_j", &[(LsUp, V)]),
        ("key_k", &[(LsRight, V)]),
        ("key_l", &[(LsDown, V)]),
        ("key_m", &[(LsLeft, V)]),
        ("key_n", &[(LsClick, V)]),
        ("key_x", &[(LsUp, VL)]),
        ("key_y", &[(LsRight, VL)]),
        ("key_z", &[(LsDown, VL)]),
        ("key_space", &[(LsLeft, VL)]),
        ("key_bspace", &[(LsClick, VL)]),
    ]
};

/// QuickSave and QuickLoad, in every engine: View+RB F6, View+LB F9. In
/// Keen 4-6 and Keen Dreams LB is the second layer of letters too: naming a
/// save ignores F9, and the patch reads it only while playing. Bound only
/// where the game has QuickSave; elsewhere F9 is Keen 4-6's boss key and F6
/// opens the control panel.
const QUICKSAVE: Pad = {
    use Input::*;
    &[("key_f6", &[(Rb, V)]), ("key_f9", &[(Lb, V)])]
};

/// The emulated key of each DOS scancode a game can be set to. The arrows
/// are the gray ones, the other keys of the number pad its own.
#[rustfmt::skip]
const SCANCODES: &[(u8, &str)] = &[
    (0x01, "esc"), (0x02, "1"), (0x03, "2"), (0x04, "3"), (0x05, "4"),
    (0x06, "5"), (0x07, "6"), (0x08, "7"), (0x09, "8"), (0x0A, "9"),
    (0x0B, "0"), (0x0C, "minus"), (0x0D, "equals"), (0x0E, "bspace"),
    (0x0F, "tab"), (0x10, "q"), (0x11, "w"), (0x12, "e"), (0x13, "r"),
    (0x14, "t"), (0x15, "y"), (0x16, "u"), (0x17, "i"), (0x18, "o"),
    (0x19, "p"), (0x1A, "lbracket"), (0x1B, "rbracket"), (0x1C, "enter"),
    (0x1D, "lctrl"), (0x1E, "a"), (0x1F, "s"), (0x20, "d"), (0x21, "f"),
    (0x22, "g"), (0x23, "h"), (0x24, "j"), (0x25, "k"), (0x26, "l"),
    (0x27, "semicolon"), (0x28, "quote"), (0x29, "grave"), (0x2A, "lshift"),
    (0x2B, "backslash"), (0x2C, "z"), (0x2D, "x"), (0x2E, "c"), (0x2F, "v"),
    (0x30, "b"), (0x31, "n"), (0x32, "m"), (0x33, "comma"), (0x34, "period"),
    (0x35, "slash"), (0x36, "rshift"), (0x37, "kp_multiply"), (0x38, "lalt"),
    (0x39, "space"), (0x3A, "capslock"), (0x3B, "f1"), (0x3C, "f2"),
    (0x3D, "f3"), (0x3E, "f4"), (0x3F, "f5"), (0x40, "f6"), (0x41, "f7"),
    (0x42, "f8"), (0x43, "f9"), (0x44, "f10"), (0x45, "numlock"),
    (0x46, "scrolllock"), (0x47, "kp_7"), (0x48, "up"), (0x49, "kp_9"),
    (0x4A, "kp_minus"), (0x4B, "left"), (0x4C, "kp_5"), (0x4D, "right"),
    (0x4E, "kp_plus"), (0x4F, "kp_1"), (0x50, "down"), (0x51, "kp_3"),
    (0x52, "kp_0"), (0x53, "kp_period"), (0x56, "oem102"), (0x57, "f11"),
    (0x58, "f12"),
];

/// DOSBox's event for the emulated key of a DOS scancode.
fn event(scancode: u8) -> Option<String> {
    SCANCODES
        .iter()
        .find(|(code, _)| *code == scancode)
        .map(|(_, name)| format!("key_{name}"))
}

const SPACE: u8 = 0x39;
const ENTER: u8 = 0x1C;

/// What the controller presses while playing, as DOS scancodes, and whether
/// it has QuickSave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controls {
    pub up: u8,
    pub down: u8,
    pub left: u8,
    pub right: u8,
    pub jump: u8,
    pub pogo: Option<u8>,
    /// Pressed in this order.
    pub fire: Vec<u8>,
    pub status: u8,
    /// Whether F6 and F9 save and load (`QuickSave::available`).
    pub quicksave: bool,
}

/// The controls of a game playing with `keys`. `firing`: Keen 1-3's fire
/// key, where one-button firing is on or built in. `quicksave`: whether F6 and
/// F9 save and load.
pub fn controls(
    engine: Engine,
    keys: &ActionKeys,
    firing: Option<u8>,
    quicksave: bool,
) -> Controls {
    let (fire, status) = match engine {
        // Without one-button firing, Jump and Pogo together shoot, and Space
        // opens the status window.
        Engine::Vorticons => match firing {
            Some(key) => (vec![key], ENTER),
            None => ([keys.jump].into_iter().chain(keys.pogo).collect(), SPACE),
        },
        // Keen 4's special demo has no fire key and fires with Space.
        Engine::Galaxy => (vec![keys.fire.unwrap_or(SPACE)], ENTER),
        Engine::Dreams => (vec![keys.fire.unwrap_or(0x38)], SPACE),
    };
    Controls {
        up: keys.up,
        down: keys.down,
        left: keys.left,
        right: keys.right,
        jump: keys.jump,
        pogo: keys.pogo,
        fire,
        status,
        quicksave,
    }
}

/// A key's event, or that of its default where DOSBox has no key for it.
fn key(scancode: u8, default: u8) -> String {
    event(scancode)
        .or_else(|| event(default))
        .expect("defaults have keys")
}

/// The lines for playing, in file order: the order an input bound to several
/// keys presses them.
fn play(engine: Engine, c: &Controls) -> Vec<(String, Vec<Input>)> {
    use Input::*;
    let defaults = ActionKeys::defaults(engine);
    let mut lines = Vec::new();
    if engine == Engine::Dreams {
        // A: 5, then the jump key.
        lines.push(("key_5".to_string(), vec![A]));
    }
    // A: jump.
    lines.push((key(c.jump, defaults.jump), vec![A]));
    // Menu: main menu.
    lines.push(("key_esc".to_string(), vec![Menu]));
    // Left stick and D-pad: move.
    for (code, default, binds) in [
        (c.up, defaults.up, [Up, LsUp]),
        (c.right, defaults.right, [Right, LsRight]),
        (c.down, defaults.down, [Down, LsDown]),
        (c.left, defaults.left, [Left, LsLeft]),
    ] {
        lines.push((key(code, default), binds.to_vec()));
    }
    // View held is DOSBox's third modifier and switches to the menu keys. A
    // binding with the modifier wins over the same input without it, so the
    // game doesn't see both.
    lines.push(("mod_3".to_string(), vec![View]));
    // B, LB, RB: pogo.
    if let Some(pogo) = c.pogo {
        let default = defaults.pogo.unwrap_or(0x38);
        lines.push((key(pogo, default), vec![B, Lb, Rb]));
    }
    // X, LT, RT: fire, throw in Keen Dreams.
    for &fire in &c.fire {
        lines.push((key(fire, SPACE), vec![X, Lt, Rt]));
    }
    // Y: status window.
    lines.push((key(c.status, ENTER), vec![Y]));
    lines
}

/// The menu keys of an engine, with View held.
fn menu(engine: Engine) -> Pad {
    match engine {
        Engine::Vorticons => MENU_VORTICONS,
        Engine::Galaxy | Engine::Dreams => MENU_GALAXY,
    }
}

/// DOSBox's own hotkeys on the controller, in every engine. View+RT: window
/// or full screen (Alt+Enter); View+LT: start or stop a video (Ctrl+F7), both
/// free with View held. Pressing the right stick: a screenshot (Ctrl+F5),
/// free while playing; with View held it types a menu key instead. A stray
/// press only costs a picture, so it needs no View.
const HOTKEYS: Pad = {
    use Input::*;
    &[
        ("hand_fullscr", &[(Rt, V)]),
        ("hand_video", &[(Lt, V)]),
        ("hand_scrshot", &[(RsClick, "")]),
    ]
};

/// The mapper file for a layout, engine and the game's controls, given the
/// host key (SDL scancode) of each letter that has one and the controller's
/// layout. Each letter is swapped onto its host key, so the key it pushes
/// out takes the letter's old place and every host key still sends exactly
/// one emulated key. `numbering` is how the system's SDL2 numbers the
/// controller's inputs.
pub fn mapper(
    letters: &[(char, u16)],
    engine: Engine,
    controls: &Controls,
    pad: Controller,
    numbering: Numbering,
) -> String {
    let mut keys: Vec<(&str, u16)> = KEYS.to_vec();
    for &(letter, host) in letters {
        let name = letter.to_ascii_lowercase().to_string();
        let Some(i) = keys.iter().position(|(n, _)| *n == name) else {
            continue;
        };
        let Some(j) = keys.iter().position(|(_, h)| *h == host) else {
            continue;
        };
        if i != j {
            let (a, b) = (keys[i].1, keys[j].1);
            keys[i].1 = b;
            keys[j].1 = a;
        }
    }
    let mut out = String::new();
    for (name, host) in keys {
        out.push_str(&format!("key_{name} \"key {host}\"\n"));
    }
    // The controller only presses keys: as DOSBox's emulated joystick too,
    // its buttons would also select menu entries in Keen Dreams.
    for line in REST.lines().filter(|l| !l.contains("\"stick_0 ")) {
        out.push_str(line);
        out.push('\n');
    }
    // A line for an event that already has one adds to its bindings.
    let playing = play(engine, controls)
        .into_iter()
        .map(|(event, inputs)| (event, inputs.into_iter().map(|i| (i, "")).collect()));
    let quicksave = if controls.quicksave { QUICKSAVE } else { &[] };
    let menu = menu(engine)
        .iter()
        .chain(quicksave)
        .chain(HOTKEYS)
        .map(|(event, binds)| (event.to_string(), binds.to_vec()));
    for (event, binds) in playing.chain(menu) {
        out.push_str(&event);
        for (input, mods) in binds {
            out.push_str(&format!(" \"{}{mods}\"", binding(numbering, pad, input)));
        }
        out.push('\n');
    }
    out
}

/// The mapper file's name, next to the launch layer that names it.
pub const FILE: &str = "keyboard.map";

/// Writes a profile's mapper file for the host's keyboard layout (its
/// `letters`, `host_letters`), the controller's layout
/// (`controller::for_game`) and the game's `controls`.
pub fn ensure(
    paths: &AppPaths,
    profile_id: &str,
    engine: Engine,
    controls: &Controls,
    pad: Controller,
    letters: &[(char, u16)],
) -> Result<()> {
    // Earlier versions wrote one file for all profiles, then one per engine.
    for old in [
        "keyboard.map",
        "keyboard-vorticons.map",
        "keyboard-galaxy.map",
        "keyboard-dreams.map",
    ] {
        let _ = std::fs::remove_file(paths.configs.join(old));
    }
    write_if_changed(
        &paths.profile(profile_id).mapper,
        mapper(letters, engine, controls, pad, Numbering::HOST),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The controls with the game's default keys, Keen 1-3 with one-button
    /// firing.
    fn default(engine: Engine) -> Controls {
        let firing = (engine == Engine::Vorticons).then_some(SPACE);
        controls(engine, &ActionKeys::defaults(engine), firing, true)
    }

    /// An event's first binding, its host key.
    fn binding<'a>(map: &'a str, event: &str) -> &'a str {
        let rest = map
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{event} ")))
            .unwrap();
        let end = rest[1..].find('"').unwrap() + 2;
        &rest[..end]
    }

    #[test]
    fn us_layout_keeps_letters() {
        let us: Vec<(char, u16)> = ('a'..='z').zip(4..).collect();
        let map = mapper(
            &us,
            Engine::Galaxy,
            &default(Engine::Galaxy),
            Controller::Xbox,
            Numbering::Windows,
        );
        assert_eq!(binding(&map, "key_y"), "\"key 28\"");
        assert_eq!(binding(&map, "key_z"), "\"key 29\"");
    }

    #[test]
    fn quicksave_keys_stay_free_with_ctrl_held() {
        let map = mapper(
            &[],
            Engine::Galaxy,
            &default(Engine::Galaxy),
            Controller::Xbox,
            Numbering::Windows,
        );
        for hotkey in ["hand_shutdown ", "hand_recwave ", "hand_caprawmidi "] {
            assert!(!map.lines().any(|l| l.starts_with(hotkey)), "{hotkey}");
        }
        assert!(!map.contains("\"key 66 mod1\""));
        assert!(!map.contains("\"key 63 mod1"));
    }

    #[test]
    fn german_layout_swaps_y_and_z() {
        let map = mapper(
            &[('Y', 29), ('Z', 28), ('A', 4)],
            Engine::Galaxy,
            &default(Engine::Galaxy),
            Controller::Xbox,
            Numbering::Windows,
        );
        assert_eq!(binding(&map, "key_y"), "\"key 29\"");
        assert_eq!(binding(&map, "key_z"), "\"key 28\"");
        assert_eq!(binding(&map, "key_a"), "\"key 4\"");
        assert_eq!(binding(&map, "hand_mapper"), "\"key 58 mod1\"");
    }

    #[test]
    fn french_layout_keeps_every_host_key_bound_once() {
        // AZERTY: A and Q, Z and W swap; M sits where US has the semicolon.
        let map = mapper(
            &[('A', 20), ('Q', 4), ('Z', 26), ('W', 29), ('M', 51)],
            Engine::Vorticons,
            &default(Engine::Vorticons),
            Controller::Xbox,
            Numbering::Windows,
        );
        assert_eq!(binding(&map, "key_m"), "\"key 51\"");
        assert_eq!(binding(&map, "key_semicolon"), "\"key 16\"");
        let hosts: Vec<&str> = map
            .lines()
            .filter(|l| l.starts_with("key_"))
            .map(|l| l.split('"').nth(1).unwrap())
            .filter(|b| b.starts_with("key "))
            .collect();
        let mut unique = hosts.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), hosts.len());
    }

    /// The game's keys for playing: those without View.
    fn playing(engine: Engine, controls: &Controls) -> Vec<String> {
        mapper(&[], engine, controls, Controller::Xbox, Numbering::Windows)
            .lines()
            .filter(|l| l.contains("\"stick_0 ") && !l.contains("mod3"))
            .filter(|l| !l.starts_with("hand_"))
            .map(str::to_string)
            .collect()
    }

    const MOVE: [&str; 6] = [
        "key_esc \"stick_0 button 7\"",
        "key_up \"stick_0 hat 0 1\" \"stick_0 axis 1 0\"",
        "key_right \"stick_0 hat 0 2\" \"stick_0 axis 0 1\"",
        "key_down \"stick_0 hat 0 4\" \"stick_0 axis 1 1\"",
        "key_left \"stick_0 hat 0 8\" \"stick_0 axis 0 0\"",
        "mod_3 \"stick_0 button 6\"",
    ];
    const POGO: &str = "key_lalt \"stick_0 button 1\" \"stick_0 button 4\" \"stick_0 button 5\"";
    const FIRE: &str = "\"stick_0 button 2\" \"stick_0 axis 4 1\" \"stick_0 axis 5 1\"";

    #[test]
    fn default_keys_give_the_shipped_bindings() {
        let keen = |status: &str| {
            let mut lines = vec!["key_lctrl \"stick_0 button 0\"".to_string()];
            lines.extend(MOVE.map(String::from));
            lines.push(POGO.to_string());
            lines.push(format!("key_space {FIRE}"));
            lines.push(format!("{status} \"stick_0 button 3\""));
            lines
        };
        assert_eq!(
            playing(Engine::Galaxy, &default(Engine::Galaxy)),
            keen("key_enter")
        );
        assert_eq!(
            playing(Engine::Vorticons, &default(Engine::Vorticons)),
            keen("key_enter")
        );
        let mut dreams = vec![
            "key_5 \"stick_0 button 0\"".to_string(),
            "key_lctrl \"stick_0 button 0\"".to_string(),
        ];
        dreams.extend(MOVE.map(String::from));
        dreams.push(format!("key_lalt {FIRE}"));
        dreams.push("key_space \"stick_0 button 3\"".to_string());
        assert_eq!(playing(Engine::Dreams, &default(Engine::Dreams)), dreams);
    }

    #[test]
    fn buttons_follow_the_games_keys() {
        let keys = ActionKeys {
            jump: 0x1E,
            fire: Some(0x2D),
            up: 0x11,
            ..ActionKeys::defaults(Engine::Galaxy)
        };
        let lines = playing(
            Engine::Galaxy,
            &controls(Engine::Galaxy, &keys, None, false),
        );
        assert_eq!(lines[0], "key_a \"stick_0 button 0\"");
        assert_eq!(lines[2], "key_w \"stick_0 hat 0 1\" \"stick_0 axis 1 0\"");
        assert!(lines.contains(&format!("key_x {FIRE}")));
        assert!(!lines.iter().any(|l| l.starts_with("key_lctrl ")));
    }

    #[test]
    fn keen_1_3_without_firing_shoots_with_jump_and_pogo() {
        let keys = ActionKeys {
            pogo: Some(0x1F),
            ..ActionKeys::defaults(Engine::Vorticons)
        };
        let c = controls(Engine::Vorticons, &keys, None, false);
        assert_eq!(c.fire, [0x1D, 0x1F]);
        let lines = playing(Engine::Vorticons, &c);
        let fire: Vec<&String> = lines.iter().filter(|l| l.ends_with(FIRE)).collect();
        assert_eq!(
            fire,
            [&format!("key_lctrl {FIRE}"), &format!("key_s {FIRE}")]
        );
        assert_eq!(lines.last().unwrap(), "key_space \"stick_0 button 3\"");
    }

    #[test]
    fn keen_1_3_fires_with_the_one_button_key() {
        let keys = ActionKeys::defaults(Engine::Vorticons);
        let c = controls(Engine::Vorticons, &keys, Some(0x2D), false);
        assert_eq!((c.fire, c.status), (vec![0x2D], ENTER));
    }

    #[test]
    fn view_and_rt_toggle_full_screen_in_every_engine() {
        for engine in [Engine::Vorticons, Engine::Galaxy, Engine::Dreams] {
            let map = mapper(
                &[],
                engine,
                &default(engine),
                Controller::Xbox,
                Numbering::Windows,
            );
            let lines: Vec<&str> = map
                .lines()
                .filter(|l| l.starts_with("hand_fullscr "))
                .collect();
            // DOSBox's Alt+Enter stays, the controller adds to it.
            assert_eq!(
                lines,
                [
                    "hand_fullscr \"key 40 mod2\"",
                    "hand_fullscr \"stick_0 axis 5 1 mod3\""
                ]
            );
            // Nothing else uses RT with View held.
            assert_eq!(
                map.matches("\"stick_0 axis 5 1 mod3\"").count(),
                1,
                "{engine:?}"
            );
        }
    }

    #[test]
    fn view_and_lt_record_and_r3_takes_a_screenshot_in_every_engine() {
        for engine in [Engine::Vorticons, Engine::Galaxy, Engine::Dreams] {
            for (numbering, lt, r3) in [
                (Numbering::Windows, "stick_0 axis 4 1", "stick_0 button 9"),
                (Numbering::Linux, "stick_0 axis 2 1", "stick_0 button 10"),
            ] {
                let map = mapper(&[], engine, &default(engine), Controller::Xbox, numbering);
                let lines = |event: &str| {
                    map.lines()
                        .filter(|l| l.starts_with(&format!("{event} ")))
                        .collect::<Vec<_>>()
                };
                // DOSBox's Ctrl+F7 and Ctrl+F5 stay, the controller adds to them.
                assert_eq!(
                    lines("hand_video"),
                    [
                        "hand_video \"key 64 mod1\"",
                        &format!("hand_video \"{lt} mod3\"")
                    ]
                );
                assert_eq!(
                    lines("hand_scrshot"),
                    [
                        "hand_scrshot \"key 62 mod1\"",
                        &format!("hand_scrshot \"{r3}\"")
                    ]
                );
                // Nothing else uses LT with View held, or R3 without it.
                let what = format!("{engine:?} {numbering:?}");
                assert_eq!(map.matches(&format!("\"{lt} mod3\"")).count(), 1, "{what}");
                assert_eq!(map.matches(&format!("\"{r3}\"")).count(), 1, "{what}");
            }
        }
    }

    #[test]
    fn a_playstation_controller_gets_its_own_buttons() {
        let map = mapper(
            &[],
            Engine::Galaxy,
            &default(Engine::Galaxy),
            Controller::Playstation,
            Numbering::Windows,
        );
        let line = |event: &str| {
            map.lines()
                .filter(|l| l.starts_with(&format!("{event} ")) && l.contains("stick_0"))
                .collect::<Vec<_>>()
        };
        // Options: main menu; Share held: menu keys.
        assert_eq!(line("key_esc")[0], "key_esc \"stick_0 button 6\"");
        assert_eq!(line("mod_3"), ["mod_3 \"stick_0 button 4\""]);
        // The D-pad is four buttons, the sticks are the same axes.
        assert_eq!(
            line("key_up")[0],
            "key_up \"stick_0 button 11\" \"stick_0 axis 1 0\""
        );
        assert_eq!(
            line("key_right")[0],
            "key_right \"stick_0 button 14\" \"stick_0 axis 0 1\""
        );
        // Circle, L1, R1: pogo; Square, L2, R2: fire.
        assert_eq!(
            line("key_lalt")[0],
            "key_lalt \"stick_0 button 1\" \"stick_0 button 9\" \"stick_0 button 10\""
        );
        assert!(line("key_space").contains(&format!("key_space {FIRE}").as_str()));
        // Share+L1 is the second layer of letters; Share+R3: I.
        assert_eq!(line("mod_1"), ["mod_1 \"stick_0 button 9 mod3\""]);
        assert_eq!(line("key_i"), ["key_i \"stick_0 button 8 mod3\""]);
        assert!(!map.contains("hat"), "no hat on a PlayStation controller");
    }

    /// The lines that bind `input` with View held, by event.
    fn with_view(map: &str, input: &str) -> Vec<String> {
        map.lines()
            .filter(|l| l.contains(&format!("\"{input} mod3\"")))
            .map(|l| l.split(' ').next().unwrap().to_string())
            .collect()
    }

    #[test]
    fn view_and_the_bumpers_save_and_load() {
        for (pad, numbering, lb, rb) in [
            (Controller::Xbox, Numbering::Windows, 4, 5),
            (Controller::Playstation, Numbering::Windows, 9, 10),
            (Controller::Xbox, Numbering::Linux, 4, 5),
            (Controller::Playstation, Numbering::Linux, 4, 5),
        ] {
            for engine in [Engine::Vorticons, Engine::Galaxy, Engine::Dreams] {
                let map = mapper(&[], engine, &default(engine), pad, numbering);
                assert_eq!(with_view(&map, &format!("stick_0 button {rb}")), ["key_f6"]);
                // In Keen 4-6 and Dreams, LB is the second layer of letters too.
                let load: &[&str] = match engine {
                    Engine::Vorticons => &["key_f9"],
                    _ => &["mod_1", "key_f9"],
                };
                assert_eq!(with_view(&map, &format!("stick_0 button {lb}")), load);
            }
        }
    }

    #[test]
    fn without_quicksave_the_bumpers_leave_f6_and_f9_alone() {
        for engine in [Engine::Vorticons, Engine::Galaxy, Engine::Dreams] {
            let c = Controls {
                quicksave: false,
                ..default(engine)
            };
            let map = mapper(&[], engine, &c, Controller::Xbox, Numbering::Windows);
            let pressed = |key: &str| {
                map.lines()
                    .any(|l| l.starts_with(&format!("{key} ")) && l.contains("stick_0"))
            };
            assert!(!pressed("key_f6") && !pressed("key_f9"), "{engine:?}");
        }
    }

    #[test]
    fn keen_1_3_open_the_save_menu_with_view_and_l3() {
        for quicksave in [true, false] {
            let c = Controls {
                quicksave,
                ..default(Engine::Vorticons)
            };
            let map = mapper(
                &[],
                Engine::Vorticons,
                &c,
                Controller::Xbox,
                Numbering::Windows,
            );
            assert_eq!(with_view(&map, "stick_0 button 8"), ["key_f5"]);
            assert!(
                !map.lines()
                    .any(|l| l.starts_with("key_f2 ") && l.contains("stick_0"))
            );
        }
    }

    #[test]
    fn keys_dosbox_has_no_event_for_fall_back() {
        let keys = ActionKeys {
            jump: 0x00,
            fire: None,
            ..ActionKeys::defaults(Engine::Galaxy)
        };
        let lines = playing(
            Engine::Galaxy,
            &controls(Engine::Galaxy, &keys, None, false),
        );
        assert_eq!(lines[0], "key_lctrl \"stick_0 button 0\"");
        assert!(
            lines.contains(&format!("key_space {FIRE}")),
            "the special demo"
        );
    }

    #[test]
    fn every_scancode_names_an_emulated_key() {
        for (code, name) in SCANCODES {
            assert!(KEYS.iter().any(|(n, _)| n == name), "{code:#x} {name}");
        }
    }

    #[test]
    fn linux_numbers_the_controllers_its_own_way() {
        let line = |pad, event: &str| {
            mapper(
                &[],
                Engine::Galaxy,
                &default(Engine::Galaxy),
                pad,
                Numbering::Linux,
            )
            .lines()
            .find(|l| l.starts_with(&format!("{event} ")) && l.contains("stick_0"))
            .unwrap()
            .to_string()
        };
        // Xbox: View 6, the right stick on axes 3 and 4, LT on axis 2.
        assert_eq!(
            line(Controller::Xbox, "mod_3"),
            "mod_3 \"stick_0 button 6\""
        );
        assert_eq!(
            line(Controller::Xbox, "key_lctrl"),
            "key_lctrl \"stick_0 button 0\""
        );
        assert!(line(Controller::Xbox, "key_lalt").contains("\"stick_0 button 4\""));
        // PlayStation: Share 8, Options 9, the D-pad a hat as on Xbox.
        assert_eq!(
            line(Controller::Playstation, "mod_3"),
            "mod_3 \"stick_0 button 8\""
        );
        assert_eq!(
            line(Controller::Playstation, "key_esc"),
            "key_esc \"stick_0 button 9\""
        );
        assert_eq!(
            line(Controller::Playstation, "key_up"),
            "key_up \"stick_0 hat 0 1\" \"stick_0 axis 1 0\""
        );
        // No binding on the left trigger's axis 2 at its negative end, where
        // it rests.
        for pad in [Controller::Xbox, Controller::Playstation] {
            let map = mapper(
                &[],
                Engine::Galaxy,
                &default(Engine::Galaxy),
                pad,
                Numbering::Linux,
            );
            assert!(!map.contains("\"stick_0 axis 2 0"), "{pad:?}");
            assert!(map.contains("\"stick_0 axis 2 1"), "{pad:?}");
        }
    }
}
