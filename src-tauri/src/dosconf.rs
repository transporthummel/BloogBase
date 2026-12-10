//! The DOSBox config layers (PLAN.md §6.1): shipped defaults per engine, the
//! options from the settings page, the user's global and per-profile
//! overrides, and the generated launch layer.
//! Reads and writes the layer files and shows what they add up to.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::catalog::{self, Engine};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::keymap;
use crate::paths::AppPaths;
use crate::profiles::{self, Layers};
use crate::recipe;
use crate::settings;

pub const GLOBAL_TEMPLATE: &str = "\
# Your DOSBox Staging settings for all games. They override BloogBase's
# defaults; per-game overrides override these.
# [autoexec] sections are ignored: BloogBase starts the games itself.
";

pub const PROFILE_TEMPLATE: &str = "\
# Your DOSBox Staging settings for this game only. They override BloogBase's
# defaults and your global settings.
# [autoexec] sections are ignored: BloogBase starts the game itself.
";

/// The shipped defaults for an engine: its file name stem and content.
pub fn defaults(engine: Engine) -> (&'static str, &'static str) {
    match engine {
        Engine::Vorticons => ("vorticons", include_str!("../configs/vorticons.conf")),
        Engine::Galaxy => ("galaxy", include_str!("../configs/galaxy.conf")),
        Engine::Dreams => ("dreams", include_str!("../configs/dreams.conf")),
    }
}

/// A machine a mod needs instead of the default S3 SVGA, as its patch shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Machine {
    /// It draws for a CGA composite monitor. Staging's composite emulation
    /// (`auto`, early-era for CGA) switches itself on in its graphics mode.
    CompositeCga,
    /// It uses video memory only a Paradise SVGA gives it.
    ParadiseSvga,
}

impl Machine {
    /// What it adds to the defaults.
    fn conf(self) -> &'static str {
        match self {
            Machine::CompositeCga => {
                "# Added for this mod: it draws its graphics for a CGA composite monitor.
[dosbox]
machine = cga
"
            }
            Machine::ParadiseSvga => {
                "# Added for this mod: it uses video memory only a Paradise SVGA gives it.
[dosbox]
machine = svga_paradise
"
            }
        }
    }
}

/// The machine a profile's mod needs, if not the default one.
pub fn mod_machine(layers: &Layers) -> Option<Machine> {
    let m = layers.mod_layer.as_ref()?;
    let patch = m.recipe.patch_file()?;
    // Found as DOS would, whatever the case.
    let path = fs::read_dir(&m.files)
        .ok()?
        .filter_map(|e| e.ok())
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(patch))?
        .path();
    let text = fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&text);
    if recipe::sets_composite_mode(&text) {
        Some(Machine::CompositeCga)
    } else {
        recipe::maps_128k_video_memory(&text).then_some(Machine::ParadiseSvga)
    }
}

/// What a profile's mod needs on top of its engine's defaults.
pub fn mod_defaults(layers: &Layers) -> Option<&'static str> {
    mod_machine(layers).map(Machine::conf)
}

/// A profile's defaults layer: its engine's, plus what its mod needs.
fn profile_defaults(engine: Engine, extra: Option<&str>) -> String {
    let content = defaults(engine).1;
    match extra {
        Some(extra) => format!(
            "{content}
{extra}"
        ),
        None => content.to_string(),
    }
}

/// The simple options on the settings page, for all games. Written as their
/// own layer right after the defaults, so the user's own DOSBox settings
/// still win.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DisplayOptions {
    pub fullscreen: bool,
    /// Staging's adaptive CRT shader; off is its sharp shader.
    pub crt: bool,
    /// Against tearing while scrolling, at the cost of a little input lag.
    pub vsync: bool,
    /// What the game does while its window isn't the active one.
    pub inactive: WhenInactive,
    /// Like a PC of the time: a slow hard disk you can hear.
    pub legacy_pc: bool,
    /// Staging's reverb and chorus together, for a sense of space.
    pub ambience: Ambience,
}

impl Default for DisplayOptions {
    fn default() -> Self {
        DisplayOptions {
            fullscreen: true,
            crt: true,
            vsync: false,
            inactive: WhenInactive::Run,
            legacy_pc: false,
            ambience: Ambience::Off,
        }
    }
}

/// How much room the sound gets: one of Staging's `reverb` presets with
/// one of its `chorus` presets. Off is the dry sound of the time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Ambience {
    #[default]
    Off,
    /// Staging's `small` reverb, meant for games that play music and sound
    /// effects on one synth (Keen 4-6 with AdLib), and a light chorus.
    Light,
    Medium,
    /// Staging's large hall.
    Strong,
}

impl Ambience {
    fn as_str(self) -> &'static str {
        match self {
            Ambience::Off => "off",
            Ambience::Light => "light",
            Ambience::Medium => "medium",
            Ambience::Strong => "strong",
        }
    }

    fn from_str(s: &str) -> Option<Self> {
        [
            Ambience::Off,
            Ambience::Light,
            Ambience::Medium,
            Ambience::Strong,
        ]
        .into_iter()
        .find(|a| a.as_str() == s)
    }

    /// The `reverb` and `chorus` presets behind it.
    fn presets(self) -> (&'static str, &'static str) {
        match self {
            Ambience::Off => ("off", "off"),
            Ambience::Light => ("small", "light"),
            Ambience::Medium => ("medium", "normal"),
            Ambience::Strong => ("large", "strong"),
        }
    }
}

/// What the game does while another window is active: Staging's
/// `mute_when_inactive` and `pause_when_inactive`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WhenInactive {
    /// It runs on as before, with sound.
    #[default]
    Run,
    Mute,
    /// The emulation stops, sound and all, until the window is active again.
    Pause,
}

impl WhenInactive {
    fn as_str(self) -> &'static str {
        match self {
            WhenInactive::Run => "run",
            WhenInactive::Mute => "mute",
            WhenInactive::Pause => "pause",
        }
    }

    fn from_str(s: &str) -> Option<Self> {
        [WhenInactive::Run, WhenInactive::Mute, WhenInactive::Pause]
            .into_iter()
            .find(|w| w.as_str() == s)
    }
}

const FULLSCREEN_KEY: &str = "dosbox.fullscreen";
const CRT_KEY: &str = "dosbox.crt";
const VSYNC_KEY: &str = "dosbox.vsync";
const INACTIVE_KEY: &str = "dosbox.inactive";
const LEGACY_PC_KEY: &str = "dosbox.legacy_pc";
const AMBIENCE_KEY: &str = "dosbox.ambience";

pub fn options(db: &Db) -> Result<DisplayOptions> {
    let d = DisplayOptions::default();
    let flag = |key, default: bool| -> Result<bool> {
        Ok(settings::get(db, key)?.map_or(default, |v| v == "1"))
    };
    Ok(DisplayOptions {
        fullscreen: flag(FULLSCREEN_KEY, d.fullscreen)?,
        crt: flag(CRT_KEY, d.crt)?,
        vsync: flag(VSYNC_KEY, d.vsync)?,
        inactive: settings::get(db, INACTIVE_KEY)?
            .and_then(|v| WhenInactive::from_str(&v))
            .unwrap_or(d.inactive),
        legacy_pc: flag(LEGACY_PC_KEY, d.legacy_pc)?,
        ambience: settings::get(db, AMBIENCE_KEY)?
            .and_then(|v| Ambience::from_str(&v))
            .unwrap_or(d.ambience),
    })
}

pub fn set_options(db: &Db, o: &DisplayOptions) -> Result<()> {
    for (key, on) in [
        (FULLSCREEN_KEY, o.fullscreen),
        (CRT_KEY, o.crt),
        (VSYNC_KEY, o.vsync),
        (LEGACY_PC_KEY, o.legacy_pc),
    ] {
        settings::set(db, key, if on { "1" } else { "0" })?;
    }
    settings::set(db, INACTIVE_KEY, o.inactive.as_str())?;
    settings::set(db, AMBIENCE_KEY, o.ambience.as_str())
}

/// Each option's name and the DOSBox settings behind it.
const OPTION_SETTINGS: [(&str, &str, &str); 9] = [
    ("fullscreen", "sdl", "fullscreen"),
    ("crt", "render", "shader"),
    ("vsync", "sdl", "vsync"),
    ("inactive", "sdl", "mute_when_inactive"),
    ("inactive", "sdl", "pause_when_inactive"),
    ("legacyPc", "dosbox", "hard_disk_speed"),
    ("legacyPc", "disknoise", "hard_disk_noise"),
    ("ambience", "mixer", "reverb"),
    ("ambience", "mixer", "chorus"),
];

/// `language`: the app's. DOS speaks it where Staging has a translation,
/// else English; since 0.83.1 Staging no longer follows the system's.
pub fn options_conf(o: &DisplayOptions, language: &str) -> String {
    let on_off = |on: bool| if on { "on" } else { "off" };
    format!(
        "# Generated by BloogBase from its settings page. Do not edit; your own\n\
         # DOSBox settings for all games or one game override these.\n\
         [sdl]\n\
         fullscreen = {}\n\
         vsync = {}\n\
         mute_when_inactive = {}\n\
         pause_when_inactive = {}\n\
         \n\
         [render]\n\
         shader = {}\n\
         \n\
         [dosbox]\n\
         language = {}\n\
         hard_disk_speed = {}\n\
         \n\
         [disknoise]\n\
         hard_disk_noise = {}\n\
         \n\
         [mixer]\n\
         reverb = {}\n\
         chorus = {}\n",
        on_off(o.fullscreen),
        on_off(o.vsync),
        on_off(o.inactive == WhenInactive::Mute),
        on_off(o.inactive == WhenInactive::Pause),
        if o.crt { "crt-auto" } else { "sharp" },
        dos_language(language),
        if o.legacy_pc { "slow" } else { "maximum" },
        on_off(o.legacy_pc),
        o.ambience.presets().0,
        o.ambience.presets().1,
    )
}

/// The DOS messages' language for the app's: German or English.
fn dos_language(app: &str) -> &'static str {
    match app.split('-').next() {
        Some("de") => "de",
        _ => "en",
    }
}

/// The options whose setting the user's global override sets as well, so
/// they have no effect.
pub fn overridden_options(paths: &AppPaths) -> Result<Vec<String>> {
    let global = read_or(&paths.global_override_conf(), GLOBAL_TEMPLATE)?;
    let (set, _) = parse(&global, ConfigLayer::Global);
    let mut names: Vec<String> = OPTION_SETTINGS
        .iter()
        .filter(|(_, section, key)| set.iter().any(|s| s.section == *section && s.key == *key))
        .map(|(name, ..)| name.to_string())
        .collect();
    // An option with two settings behind it, both set.
    names.dedup();
    Ok(names)
}

/// The capture folder as DOSBox needs it in the launch layer: DOSBox resolves
/// a relative `capture_dir` against the folder of the config file that sets
/// it (`profiles/<id>/generated/`), not against its working directory.
/// Relative, so non-ASCII user names can't break it either.
fn capture_dir() -> String {
    Path::new("..").join("capture").display().to_string()
}

/// What the DOSBox window is named after: the mod's name for a mod, with
/// the variant played in brackets (in `language`, the app's, else in
/// English), else the game's title, with the version in brackets where the
/// library has more than one copy of the game (`copies`, see
/// [`library::copies`](crate::library::copies)): its versions look alike.
pub fn window_title(
    profile: &profiles::Profile,
    game: &catalog::Game,
    language: Option<&str>,
    copies: u32,
) -> String {
    match (&profile.mod_id, &profile.active_variant) {
        (Some(_), Some(v)) => format!("{} ({})", profile.label, v.name_in(language)),
        (Some(_), None) => profile.label.clone(),
        (None, _) if copies > 1 => format!(
            "{} ({})",
            game.title,
            version_label(game, profile.version_id.as_deref(), language)
        ),
        (None, _) => game.title.clone(),
    }
}

/// A version's label from the catalog, which has them in English only;
/// "Unknown version" in `language`, as the app says it.
pub(crate) fn version_label(
    game: &catalog::Game,
    version_id: Option<&str>,
    language: Option<&str>,
) -> String {
    let known = version_id.and_then(|id| game.versions.iter().find(|v| v.id == id));
    match known {
        Some(v) => v.label.clone(),
        None if dos_language(language.unwrap_or("en")) == "de" => "Unbekannte Version".into(),
        None => "Unknown version".into(),
    }
}

/// Settings that belong to the launch itself; loaded last so users can't
/// break them by accident. `game` names the window (see [`window_title`]).
/// `fullscreen`: BloogBase itself is in fullscreen, so the game starts in
/// fullscreen too, whatever the other layers say. The profile's mapper file
/// (see [`keymap`]) sits next to this layer, which DOSBox resolves it
/// against, like `capture_dir`.
pub fn launch_conf(game: &str, fullscreen: bool) -> String {
    let capture = capture_dir();
    let mapper = keymap::FILE;
    // DOSBox rejects the whole setting over a quote or control character.
    let game: String = game
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '"' | '\''))
        .collect();
    let fullscreen = if fullscreen { "fullscreen = on\n" } else { "" };
    format!(
        "# Generated by BloogBase on every launch. Do not edit.\n\
         [dosbox]\n\
         automount = off\n\
         startup_verbosity = quiet\n\
         \n\
         [sdl]\n\
         window_titlebar = program=\"{game} – BloogBase\" cycles=off mouse=off\n\
         mapperfile = {mapper}\n\
         {fullscreen}\
         \n\
         [capture]\n\
         capture_dir = {capture}\n"
    )
}

/// Settings the original DOSBox (0.74-3) has as well and reads as DOSBox
/// Staging does, by section. An exported config has them first; the others
/// follow as Staging's alone, which the original skips.
const SHARED_SETTINGS: &[(&str, &[&str])] = &[
    ("sdl", &["fullscreen", "autolock"]),
    ("dosbox", &["machine", "memsize"]),
    ("render", &["aspect", "frameskip"]),
    (
        "cpu",
        &["core", "cputype", "cycles", "cycleup", "cycledown"],
    ),
    ("mixer", &["nosound", "rate", "blocksize", "prebuffer"]),
    (
        "speaker",
        &["pcspeaker", "pcrate", "tandy", "tandyrate", "disney"],
    ),
    (
        "sblaster",
        &[
            "sbtype", "sbbase", "irq", "dma", "hdma", "sbmixer", "oplmode", "oplemu", "oplrate",
        ],
    ),
    ("gus", &["gus", "gusrate", "gusbase", "gusirq", "gusdma"]),
    ("midi", &["mpu401", "mididevice"]),
    ("joystick", &["timed", "autofire", "swap34", "buttonwrap"]),
    ("dos", &["xms", "ems", "umb", "keyboardlayout"]),
];

/// Settings an exported config leaves out: BloogBase's launch, its folders
/// and its mapper file, and `language`, which the original DOSBox takes for
/// a file it quits without. Hiding the joystick only suits BloogBase's
/// controller, which presses keys; without it Keen's own joystick support
/// needs one.
const NOT_EXPORTED: &[(&str, &str)] = &[
    ("dosbox", "language"),
    ("dosbox", "automount"),
    ("dosbox", "startup_verbosity"),
    ("dosbox", "autoexec_section"),
    ("dosbox", "captures"),
    ("capture", "capture_dir"),
    ("sdl", "window_titlebar"),
    ("sdl", "mapperfile"),
    ("joystick", "joysticktype"),
];

/// A config file for playing an export without BloogBase, in DOSBox Staging
/// and in the original DOSBox (0.74-3): the settings of its defaults, the
/// settings page and the player's own DOSBox settings, as far as they
/// make sense outside BloogBase, and an `[autoexec]` that mounts the folder
/// it's started in as C: and runs `start` (DOS commands). `title` names it
/// at the top. CRLF line ends, as DOS files have.
pub fn export_conf(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    engine: Engine,
    layers: &Layers,
    title: &str,
    start: &[String],
) -> Result<String> {
    let defaults = profile_defaults(engine, mod_defaults(layers));
    let options = options_conf(&options(db)?, "en");
    let global = read_or(&paths.global_override_conf(), GLOBAL_TEMPLATE)?;
    let profile = read_or(&paths.profile(profile_id).override_conf, PROFILE_TEMPLATE)?;
    let settings = merge(&[
        (&defaults, ConfigLayer::Defaults),
        (&options, ConfigLayer::Options),
        (&global, ConfigLayer::Global),
        (&profile, ConfigLayer::Profile),
    ]);
    // What BloogBase mutes with `mixer opl 0`, see `launcher::prepare`.
    let mute_opl =
        engine == Engine::Vorticons && crate::game_settings::get(db)?.music == Some(false);
    Ok(portable_conf(&settings, title, start, mute_opl))
}

/// [`export_conf`] from the settings it takes.
fn portable_conf(settings: &[Setting], title: &str, start: &[String], mute_opl: bool) -> String {
    let shared_key = |s: &Setting| {
        SHARED_SETTINGS
            .iter()
            .any(|(section, keys)| *section == s.section && keys.contains(&s.key.as_str()))
    };
    let kept: Vec<&Setting> = settings
        .iter()
        .filter(|s| {
            !NOT_EXPORTED
                .iter()
                .any(|(section, key)| *section == s.section && *key == s.key)
        })
        .collect();
    let mut shared: Vec<(String, String, String)> = kept
        .iter()
        .filter(|s| shared_key(s))
        .map(|s| (s.section.clone(), s.key.clone(), s.value.clone()))
        .collect();
    // The original DOSBox has no `cpu_cycles`; Staging still takes its
    // `cycles` and then skips `cpu_cycles`, so both run at the same speed.
    let has_cycles = kept.iter().any(|s| s.section == "cpu" && s.key == "cycles");
    if let Some(cycles) = kept
        .iter()
        .find(|s| s.section == "cpu" && s.key == "cpu_cycles")
        .and_then(|s| legacy_cycles(&s.value))
        .filter(|_| !has_cycles)
    {
        shared.push(("cpu".into(), "cycles".into(), cycles));
    }
    let mut staging: Vec<(String, String, String)> = kept
        .iter()
        .filter(|s| !shared_key(s))
        .map(|s| (s.section.clone(), s.key.clone(), s.value.clone()))
        .collect();
    // Only this file's [autoexec] runs, not also one of the player's own.
    staging.push((
        "dosbox".into(),
        "autoexec_section".into(),
        "overwrite".into(),
    ));
    shared.sort();
    staging.sort();

    // DOSBox reads its config as text: no control characters.
    let title: String = title.chars().filter(|c| !c.is_control()).collect();
    let mut lines = vec![
        format!("# {title}: exported from BloogBase."),
        "# DOSBox Staging and the original DOSBox read this file when they start".into(),
        "# in its folder. It makes the folder drive C: and starts the game.".into(),
    ];
    sections(&mut lines, &shared);
    lines.push(String::new());
    lines.push("# For DOSBox Staging only; the original DOSBox skips these.".into());
    sections(&mut lines, &staging);
    lines.push(String::new());
    lines.push("[autoexec]".into());
    lines.push("@mount c . > NUL".into());
    if mute_opl {
        // Staging calls the channel OPL, the original DOSBox FM.
        lines.push("@mixer opl 0 > NUL".into());
        lines.push("@mixer fm 0 > NUL".into());
    }
    lines.push("@c:".into());
    lines.extend(start.iter().cloned());
    lines.push("@exit".into());
    lines.iter().map(|l| format!("{l}\r\n")).collect()
}

/// Settings sorted by section, each section under its header.
fn sections(lines: &mut Vec<String>, settings: &[(String, String, String)]) {
    let mut current = None;
    for (section, key, value) in settings {
        if current != Some(section) {
            lines.push(String::new());
            lines.push(format!("[{section}]"));
            current = Some(section);
        }
        lines.push(format!("{key} = {value}"));
    }
}

/// A `cpu_cycles` value as the `cycles` setting of the original DOSBox has
/// it: a number as `fixed`, `max` as it is; others (none so far) not.
fn legacy_cycles(value: &str) -> Option<String> {
    let value = value.trim();
    if value.parse::<u32>().is_ok() {
        Some(format!("fixed {value}"))
    } else if value.starts_with("max") {
        Some(value.to_string())
    } else {
        None
    }
}

/// The config files of a launch, in the order DOSBox loads them.
pub struct LayerFiles {
    pub defaults: PathBuf,
    pub options: PathBuf,
    pub global: PathBuf,
    pub profile: PathBuf,
    pub launch: PathBuf,
}

/// Writes all layers of a profile: defaults and options refreshed, user
/// overrides only created when missing, the launch layer regenerated.
/// A mod that needs more than its engine's defaults gets a defaults layer of
/// its own. `fullscreen`: see [`launch_conf`]; `language`: the app's.
#[allow(clippy::too_many_arguments)]
pub fn ensure(
    paths: &AppPaths,
    engine: Engine,
    mod_defaults: Option<&str>,
    options: &DisplayOptions,
    profile_id: &str,
    title: &str,
    fullscreen: bool,
    language: &str,
) -> Result<LayerFiles> {
    let (stem, content) = defaults(engine);
    let dirs = paths.profile(profile_id);
    let files = LayerFiles {
        defaults: match mod_defaults {
            Some(_) => dirs.defaults_conf.clone(),
            None => paths.default_conf(stem),
        },
        options: paths.options_conf(),
        global: paths.global_override_conf(),
        profile: dirs.override_conf,
        launch: dirs.launch_conf,
    };
    match mod_defaults {
        Some(_) => write_if_changed(&files.defaults, profile_defaults(engine, mod_defaults))?,
        None => write_if_changed(&files.defaults, content)?,
    }
    write_if_changed(&files.options, options_conf(options, language))?;
    write_if_missing(&files.global, GLOBAL_TEMPLATE)?;
    write_if_missing(&files.profile, PROFILE_TEMPLATE)?;
    write_if_changed(&files.launch, launch_conf(title, fullscreen))?;
    Ok(files)
}

fn write_if_missing(path: &Path, content: &str) -> Result<()> {
    if !path.exists() {
        write_if_changed(path, content)?;
    }
    Ok(())
}

pub fn write_if_changed(path: &Path, content: impl AsRef<[u8]>) -> Result<()> {
    let content = content.as_ref();
    if fs::read(path).is_ok_and(|c| c == content) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, content)?;
    Ok(())
}

/// A user layer's text, or its template if the user never saved one.
pub fn read_or(path: &Path, template: &str) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(template.to_string()),
        Err(e) => Err(e.into()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ConfigLayer {
    Defaults,
    Options,
    Global,
    Profile,
    Launch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WarningKind {
    /// An `[autoexec]` section: BloogBase never runs it.
    Autoexec,
    /// Neither a section header, a setting nor a comment.
    Syntax,
    /// A setting before the first section header.
    NoSection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ConfigWarning {
    /// 1-based.
    pub line: u32,
    pub kind: WarningKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub section: String,
    pub key: String,
    pub value: String,
    pub layer: ConfigLayer,
}

/// The settings in one config file, plus what looks wrong in it. Section
/// and key names are lowercased, as DOSBox treats them case-insensitively.
pub fn parse(text: &str, layer: ConfigLayer) -> (Vec<Setting>, Vec<ConfigWarning>) {
    let mut settings = Vec::new();
    let mut warnings = Vec::new();
    let mut section: Option<String> = None;
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        let warn = |kind| ConfigWarning {
            line: i as u32 + 1,
            kind,
        };
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let name = name.trim().to_ascii_lowercase();
            if name == "autoexec" {
                warnings.push(warn(WarningKind::Autoexec));
            }
            section = Some(name);
            continue;
        }
        // Everything in [autoexec] is DOS commands, warned about once above.
        if section.as_deref() == Some("autoexec") {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            warnings.push(warn(WarningKind::Syntax));
            continue;
        };
        let key = key.trim();
        if key.is_empty() || key.contains(char::is_whitespace) {
            warnings.push(warn(WarningKind::Syntax));
            continue;
        }
        let Some(section) = &section else {
            warnings.push(warn(WarningKind::NoSection));
            continue;
        };
        settings.push(Setting {
            section: section.clone(),
            key: key.to_ascii_lowercase(),
            value: value.trim().to_string(),
            layer,
        });
    }
    (settings, warnings)
}

/// What the layers add up to: the last layer setting a key wins. Sorted by
/// section, then key.
pub fn merge(layers: &[(&str, ConfigLayer)]) -> Vec<Setting> {
    let mut out: Vec<Setting> = Vec::new();
    for (text, layer) in layers {
        for s in parse(text, *layer).0 {
            match out
                .iter_mut()
                .find(|o| o.section == s.section && o.key == s.key)
            {
                Some(o) => *o = s,
                None => out.push(s),
            }
        }
    }
    out.sort_by(|a, b| (&a.section, &a.key).cmp(&(&b.section, &b.key)));
    out
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ConfigView {
    /// The user's global override.
    pub global: String,
    pub global_warnings: Vec<ConfigWarning>,
    /// Asked for a profile: its layers and what they add up to.
    pub profile: Option<ProfileConfig>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProfileConfig {
    /// BloogBase's defaults for the profile's engine, read-only.
    pub defaults: String,
    pub text: String,
    pub warnings: Vec<ConfigWarning>,
    pub effective: Vec<Setting>,
}

/// `language`: the app's, see [`window_title`].
pub fn view(
    paths: &AppPaths,
    db: &Db,
    profile_id: Option<&str>,
    language: &str,
) -> Result<ConfigView> {
    let global = read_or(&paths.global_override_conf(), GLOBAL_TEMPLATE)?;
    let profile = match profile_id {
        None => None,
        Some(id) => {
            let (profile, layers) = profiles::get(db, id)?;
            let game = catalog::game(&profile.game_id)
                .ok_or_else(|| Error::NotFound(format!("game {}", profile.game_id)))?;
            let engine = game.engine;
            let defaults = &profile_defaults(engine, mod_defaults(&layers));
            let dirs = paths.profile(id);
            let text = read_or(&dirs.override_conf, PROFILE_TEMPLATE)?;
            let copies = crate::library::copies(db, &profile.game_id)?;
            let title = window_title(&profile, game, Some(language), copies);
            let launch = launch_conf(&title, false);
            let options = options_conf(&options(db)?, language);
            let effective = merge(&[
                (defaults, ConfigLayer::Defaults),
                (&options, ConfigLayer::Options),
                (&global, ConfigLayer::Global),
                (&text, ConfigLayer::Profile),
                (&launch, ConfigLayer::Launch),
            ]);
            Some(ProfileConfig {
                defaults: defaults.to_string(),
                warnings: parse(&text, ConfigLayer::Profile).1,
                text,
                effective,
            })
        }
    };
    Ok(ConfigView {
        global_warnings: parse(&global, ConfigLayer::Global).1,
        global,
        profile,
    })
}

/// The file of the global override, or of a profile's.
fn user_layer(
    paths: &AppPaths,
    db: &Db,
    profile_id: Option<&str>,
) -> Result<(PathBuf, &'static str)> {
    Ok(match profile_id {
        None => (paths.global_override_conf(), GLOBAL_TEMPLATE),
        Some(id) => {
            // Also makes sure the id names a real profile.
            profiles::get(db, id)?;
            (paths.profile(id).override_conf, PROFILE_TEMPLATE)
        }
    })
}

/// Saves a user layer as written; the warnings say what DOSBox will skip.
pub fn save(
    paths: &AppPaths,
    db: &Db,
    profile_id: Option<&str>,
    text: &str,
) -> Result<Vec<ConfigWarning>> {
    let (path, _) = user_layer(paths, db, profile_id)?;
    write_if_changed(&path, text)?;
    Ok(parse(text, ConfigLayer::Profile).1)
}

/// Puts a user layer back to its empty template.
pub fn reset(paths: &AppPaths, db: &Db, profile_id: Option<&str>) -> Result<()> {
    let (path, template) = user_layer(paths, db, profile_id)?;
    write_if_changed(&path, template)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_settings_and_flags_problems() {
        let text = "# comment\nstray = 1\n[CPU]\n  CPU_Cycles = 3000 \n; other\nnonsense\n\
                    [autoexec]\nmount c .\n[sdl]\nfull screen = on\n";
        let (settings, warnings) = parse(text, ConfigLayer::Global);
        assert_eq!(
            settings,
            vec![Setting {
                section: "cpu".into(),
                key: "cpu_cycles".into(),
                value: "3000".into(),
                layer: ConfigLayer::Global,
            }]
        );
        let kinds: Vec<(u32, WarningKind)> = warnings.iter().map(|w| (w.line, w.kind)).collect();
        assert_eq!(
            kinds,
            [
                (2, WarningKind::NoSection),
                (6, WarningKind::Syntax),
                (7, WarningKind::Autoexec),
                (10, WarningKind::Syntax),
            ]
        );
    }

    #[test]
    fn templates_and_defaults_are_clean() {
        for engine in [Engine::Vorticons, Engine::Galaxy, Engine::Dreams] {
            assert!(
                parse(defaults(engine).1, ConfigLayer::Defaults)
                    .1
                    .is_empty()
            );
        }
        for t in [GLOBAL_TEMPLATE, PROFILE_TEMPLATE] {
            assert_eq!(parse(t, ConfigLayer::Global), (vec![], vec![]));
        }
        let launch = launch_conf("Keen \"4\"\n", false);
        assert!(parse(&launch, ConfigLayer::Launch).1.is_empty());
        assert!(launch.contains("program=\"Keen 4 – BloogBase\" "));
        let fullscreen = |text: &str| {
            parse(text, ConfigLayer::Launch)
                .0
                .into_iter()
                .find(|s| s.section == "sdl" && s.key == "fullscreen")
                .map(|s| s.value)
        };
        assert_eq!(fullscreen(&launch), None);
        let forced = launch_conf("Keen 4", true);
        assert!(parse(&forced, ConfigLayer::Launch).1.is_empty());
        assert_eq!(fullscreen(&forced).as_deref(), Some("on"));
        assert!(
            parse(
                &options_conf(&DisplayOptions::default(), "en"),
                ConfigLayer::Options
            )
            .1
            .is_empty()
        );
    }

    #[test]
    fn later_layers_win() {
        let merged = merge(&[
            (
                "[cpu]\ncpu_cycles = 1\n[sdl]\nfullscreen = off\n",
                ConfigLayer::Defaults,
            ),
            ("[CPU]\ncpu_cycles = 2\n", ConfigLayer::Global),
            ("[sdl]\nfullscreen = on\n", ConfigLayer::Profile),
        ]);
        let got: Vec<(&str, &str, ConfigLayer)> = merged
            .iter()
            .map(|s| (s.key.as_str(), s.value.as_str(), s.layer))
            .collect();
        assert_eq!(
            got,
            [
                ("cpu_cycles", "2", ConfigLayer::Global),
                ("fullscreen", "on", ConfigLayer::Profile),
            ]
        );
    }

    #[test]
    fn view_save_and_reset_layers() {
        let (_tmp, paths, db) = crate::saves::tests::setup();
        let v = view(&paths, &db, Some("keen4-1"), "en").unwrap();
        assert_eq!(v.global, GLOBAL_TEMPLATE);
        let p = v.profile.unwrap();
        assert_eq!(p.text, PROFILE_TEMPLATE);
        assert!(p.defaults.contains("[cpu]"));
        let capture = p.effective.iter().find(|s| s.key == "capture_dir").unwrap();
        assert_eq!(capture.layer, ConfigLayer::Launch);
        let dirs = paths.profile("keen4-1");
        fs::create_dir_all(&dirs.capture).unwrap();
        // Linux resolves `generated/..` only if `generated` exists.
        fs::create_dir_all(dirs.launch_conf.parent().unwrap()).unwrap();
        let resolved = dirs.launch_conf.parent().unwrap().join(&capture.value);
        assert_eq!(
            fs::canonicalize(resolved).unwrap(),
            fs::canonicalize(&dirs.capture).unwrap()
        );

        save(&paths, &db, None, "[cpu]\ncpu_cycles = 5\n").unwrap();
        let warnings = save(
            &paths,
            &db,
            Some("keen4-1"),
            "[cpu]\ncpu_cycles = 7\n[autoexec]\n",
        )
        .unwrap();
        assert_eq!(warnings[0].kind, WarningKind::Autoexec);
        let v = view(&paths, &db, Some("keen4-1"), "en").unwrap();
        let cycles = v
            .profile
            .unwrap()
            .effective
            .into_iter()
            .find(|s| s.key == "cpu_cycles")
            .unwrap();
        assert_eq!(
            (cycles.value.as_str(), cycles.layer),
            ("7", ConfigLayer::Profile)
        );

        reset(&paths, &db, Some("keen4-1")).unwrap();
        let v = view(&paths, &db, Some("keen4-1"), "en").unwrap();
        assert_eq!(v.profile.unwrap().text, PROFILE_TEMPLATE);
        assert_eq!(v.global, "[cpu]\ncpu_cycles = 5\n");
        assert!(matches!(
            save(&paths, &db, Some("../x"), ""),
            Err(Error::NotFound(_))
        ));
    }

    #[test]
    fn options_are_stored_written_and_can_be_overridden() {
        let (_tmp, paths, db) = crate::saves::tests::setup();
        assert_eq!(options(&db).unwrap(), DisplayOptions::default());
        let mine = DisplayOptions {
            fullscreen: true,
            crt: false,
            vsync: true,
            inactive: WhenInactive::Pause,
            legacy_pc: true,
            ambience: Ambience::Light,
        };
        set_options(&db, &mine).unwrap();
        assert_eq!(options(&db).unwrap(), mine);

        let (set, _) = parse(&options_conf(&mine, "en"), ConfigLayer::Options);
        let value = |key: &str| set.iter().find(|s| s.key == key).map(|s| s.value.as_str());
        assert_eq!(
            (value("fullscreen"), value("vsync"), value("shader")),
            (Some("on"), Some("on"), Some("sharp"))
        );
        assert_eq!(
            (value("mute_when_inactive"), value("pause_when_inactive")),
            (Some("off"), Some("on"))
        );
        assert_eq!(
            (value("hard_disk_speed"), value("hard_disk_noise")),
            (Some("slow"), Some("on"))
        );
        assert_eq!(
            (value("reverb"), value("chorus")),
            (Some("small"), Some("light"))
        );
        let muted = DisplayOptions {
            inactive: WhenInactive::Mute,
            legacy_pc: false,
            ambience: Ambience::Off,
            ..mine
        };
        let (set, _) = parse(&options_conf(&muted, "en"), ConfigLayer::Options);
        let value = |key: &str| set.iter().find(|s| s.key == key).map(|s| s.value.as_str());
        assert_eq!(
            (value("mute_when_inactive"), value("pause_when_inactive")),
            (Some("on"), Some("off"))
        );
        assert_eq!(
            (value("hard_disk_speed"), value("hard_disk_noise")),
            (Some("maximum"), Some("off"))
        );
        assert_eq!(
            (value("reverb"), value("chorus")),
            (Some("off"), Some("off"))
        );

        // Their own layer in the result; the user's global override wins.
        assert!(overridden_options(&paths).unwrap().is_empty());
        save(&paths, &db, None, "[SDL]\nFullscreen = off\n").unwrap();
        assert_eq!(overridden_options(&paths).unwrap(), ["fullscreen"]);
        let effective = view(&paths, &db, Some("keen4-1"), "en")
            .unwrap()
            .profile
            .unwrap()
            .effective;
        let layer = |key: &str| effective.iter().find(|s| s.key == key).unwrap().layer;
        assert_eq!(layer("fullscreen"), ConfigLayer::Global);
        assert_eq!(layer("shader"), ConfigLayer::Options);

        save(
            &paths,
            &db,
            None,
            "[sdl]
mute_when_inactive = on
pause_when_inactive = off
",
        )
        .unwrap();
        assert_eq!(overridden_options(&paths).unwrap(), ["inactive"]);

        save(
            &paths,
            &db,
            None,
            "[disknoise]\nhard_disk_noise = seek-only\n",
        )
        .unwrap();
        assert_eq!(overridden_options(&paths).unwrap(), ["legacyPc"]);
    }

    #[test]
    fn dos_speaks_the_apps_language() {
        let language = |app: &str| {
            let (set, _) = parse(
                &options_conf(&DisplayOptions::default(), app),
                ConfigLayer::Options,
            );
            set.into_iter()
                .find(|s| s.section == "dosbox" && s.key == "language")
                .map(|s| s.value)
        };
        assert_eq!(language("de").as_deref(), Some("de"));
        assert_eq!(language("de-AT").as_deref(), Some("de"));
        assert_eq!(language("en").as_deref(), Some("en"));
        assert_eq!(language("fr").as_deref(), Some("en"));

        // The player's own setting wins.
        let (_tmp, paths, db) = crate::saves::tests::setup();
        let layer = |app: &str| {
            let effective = view(&paths, &db, Some("keen4-1"), app)
                .unwrap()
                .profile
                .unwrap()
                .effective;
            let s = effective.into_iter().find(|s| s.key == "language").unwrap();
            (s.value, s.layer)
        };
        assert_eq!(layer("de"), ("de".into(), ConfigLayer::Options));
        save(&paths, &db, None, "[dosbox]\nlanguage = fr\n").unwrap();
        assert_eq!(layer("de"), ("fr".into(), ConfigLayer::Global));
    }

    #[test]
    fn window_names_the_version_when_the_game_has_several() {
        let (_tmp, _paths, db) = crate::saves::tests::setup();
        let (mut profile, _) = profiles::get(&db, "keen4-1").unwrap();
        let game = catalog::game("keen4").unwrap();
        assert_eq!(window_title(&profile, game, Some("en"), 1), game.title);
        profile.version_id = None;
        assert_eq!(
            window_title(&profile, game, Some("de"), 2),
            format!("{} (Unbekannte Version)", game.title)
        );
        assert_eq!(
            window_title(&profile, game, None, 2),
            format!("{} (Unknown version)", game.title)
        );
        let version = &game.versions[0];
        profile.version_id = Some(version.id.clone());
        assert_eq!(
            window_title(&profile, game, Some("de"), 2),
            format!("{} ({})", game.title, version.label)
        );
        assert_eq!(crate::library::copies(&db, "keen4").unwrap(), 1);
        assert_eq!(crate::library::copies(&db, "keen5").unwrap(), 0);
    }

    #[test]
    fn an_exported_config_plays_in_staging_and_the_original_dosbox() {
        let (_tmp, paths, db) = crate::saves::tests::setup();
        let (_, layers) = profiles::get(&db, "keen4-1").unwrap();
        let conf = |engine| {
            export_conf(
                &paths,
                &db,
                "keen4-1",
                engine,
                &layers,
                "Keen\n4",
                &["@KEEN4E.EXE".into()],
            )
            .unwrap()
        };
        let text = conf(Engine::Galaxy);
        assert!(
            text.starts_with("# Keen4: exported from BloogBase.\r\n"),
            "{text}"
        );
        let (shared, staging) = text
            .split_once("# For DOSBox Staging only")
            .expect("both parts");
        let (staging, autoexec) = staging.split_once("[autoexec]").unwrap();
        let keys = |part: &str| -> Vec<(String, String)> {
            parse(part, ConfigLayer::Defaults)
                .0
                .into_iter()
                .map(|s| (format!("{}.{}", s.section, s.key), s.value))
                .collect()
        };
        let value = |part: &str, key: &str| {
            keys(part)
                .into_iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v)
        };
        // What both read alike first, the original's `cycles` among them.
        assert_eq!(value(shared, "cpu.cycles").as_deref(), Some("fixed 20000"));
        assert_eq!(value(shared, "cpu.core").as_deref(), Some("normal"));
        assert_eq!(value(shared, "render.aspect").as_deref(), Some("on"));
        assert_eq!(value(shared, "sdl.fullscreen").as_deref(), Some("on"));
        assert_eq!(value(shared, "cpu.cpu_cycles"), None);
        assert_eq!(value(staging, "cpu.cpu_cycles").as_deref(), Some("20000"));
        assert_eq!(value(staging, "render.shader").as_deref(), Some("crt-auto"));
        assert_eq!(
            value(staging, "dosbox.autoexec_section").as_deref(),
            Some("overwrite")
        );
        // Nothing of BloogBase's own launch, no language the original
        // would quit over, no hidden joystick.
        for key in [
            "dosbox.language",
            "joystick.joysticktype",
            "sdl.mapperfile",
            "capture.capture_dir",
            "sdl.window_titlebar",
            "dosbox.automount",
        ] {
            assert_eq!(value(&text, key), None, "{key}");
        }
        assert_eq!(
            autoexec,
            "\r\n@mount c . > NUL\r\n@c:\r\n@KEEN4E.EXE\r\n@exit\r\n"
        );
        assert_eq!(
            value(&conf(Engine::Vorticons), "cpu.cycles").as_deref(),
            Some("fixed 4000")
        );

        // The player's own settings go along; their `cycles` stays theirs.
        save(&paths, &db, None, "[sdl]\nfullscreen = off\n").unwrap();
        save(
            &paths,
            &db,
            Some("keen4-1"),
            "[cpu]\ncycles = max\n[mixer]\nreverb = large\n[dosbox]\nlanguage = de\n",
        )
        .unwrap();
        let text = conf(Engine::Galaxy);
        let (shared, staging) = text.split_once("# For DOSBox Staging only").unwrap();
        assert_eq!(value(shared, "sdl.fullscreen").as_deref(), Some("off"));
        assert_eq!(value(shared, "cpu.cycles").as_deref(), Some("max"));
        assert_eq!(value(staging, "mixer.reverb").as_deref(), Some("large"));
        assert_eq!(value(&text, "dosbox.language"), None);

        // Keen 1-3 without music, as BloogBase starts them.
        crate::game_settings::set(
            &db,
            &crate::game_settings::GameSettings {
                music: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            conf(Engine::Vorticons).contains("\r\n@mixer opl 0 > NUL\r\n@mixer fm 0 > NUL\r\n")
        );
        assert!(!conf(Engine::Galaxy).contains("@mixer"));
    }

    #[test]
    fn missing_user_layer_reads_as_template() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("x.conf");
        assert_eq!(read_or(&path, "T").unwrap(), "T");
        fs::write(&path, "mine").unwrap();
        assert_eq!(read_or(&path, "T").unwrap(), "mine");
    }
}
