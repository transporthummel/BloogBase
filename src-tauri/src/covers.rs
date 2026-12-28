//! Covers: the title screen of a profile's game or mod, extracted from its own
//! files (PLAN.md §15) and cached as PNG. Nothing is shipped; a profile
//! whose title can't be read keeps the placeholder.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use keen_graphics::Image;
use keen_graphics::egagraph::EgaGraph;
use keen_graphics::graphics::Graphics;
use keen_graphics::tiles::{Layout, Tiles};
use sha2::{Digest, Sha256};

use crate::catalog::{self, Engine, Game};
use crate::db::Db;
use crate::detect::hex;
use crate::error::{Error, Result};
use crate::mod_index::CoverFrom;
use crate::mods;
use crate::paths::AppPaths;
use crate::profiles;
use crate::recipe::{self, Recipe, has_ext};

/// Bump to extract all covers again, e.g. after an extraction fix.
const VERSION: &str = "covers v21";

/// A profile's cover.
#[derive(Debug, PartialEq, Eq)]
pub struct Cover {
    pub png: PathBuf,
    /// The graphics files don't fit together, so the game shows scrambled
    /// graphics, like the cover (as Keen Static does on purpose).
    pub scrambled: bool,
}

/// The profile's cover PNG, extracting it first if its files changed since
/// the last time. `None` if the title can't be read from them.
#[cfg(test)]
pub fn cover(paths: &AppPaths, db: &Db, profile_id: &str) -> Result<Option<Cover>> {
    cover_of(paths, db, profile_id, None)
}

/// [`cover`] of a variant of the profile's mod (§9.7); without one, of the
/// variant played.
pub fn cover_of(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    variant: Option<&str>,
) -> Result<Option<Cover>> {
    let (profile, mut layers) = profiles::get(db, profile_id)?;
    let game = catalog::game(&profile.game_id)
        .ok_or_else(|| Error::NotFound(format!("game {}", profile.game_id)))?;
    let (mut cover_program, cover_from) = match &profile.mod_id {
        Some(id) => (mods::cover_program(db, id)?, mods::cover_from(db, id)?),
        None => (None, None),
    };
    let variant = match variant {
        Some(id) => Some(
            crate::variants::definition(db, profile_id)?
                .into_iter()
                .find(|v| v.id == id)
                .ok_or_else(|| Error::NotFound(format!("variant {id} of {profile_id}")))?,
        ),
        None => profile.active_variant.clone(),
    };
    if let (Some(v), Some(m), Some(mod_id)) = (&variant, layers.mod_layer.as_mut(), &profile.mod_id)
    {
        if profile.active_variant.as_ref().is_none_or(|a| a.id != v.id) {
            m.files = paths.mod_files(mod_id, Some(&v.id));
            m.recipe = match &v.recipe {
                Some(r) => r.clone(),
                None => mods::entry_recipe(db, mod_id, profile.version_id.as_deref())?,
            };
        }
        cover_program = v.cover.clone().or(cover_program);
    }
    // A launcher's root holds no game: the cover is the title one of its
    // folders shows, played with its patch.
    let from_recipe = cover_from.as_ref().map(|c| Recipe::Patch {
        patcher: String::new(),
        patch: c.patch.clone(),
        args: Vec::new(),
    });
    let recipe = from_recipe
        .as_ref()
        .or(layers.mod_layer.as_ref().map(|m| &m.recipe));
    // A mod waiting for its game may have all it takes; once the game is
    // there, the changed files make for a new try.
    let sources = cover_sources(&layers.sources(), cover_from.as_ref());
    let files = Files::new(&sources.iter().map(PathBuf::as_path).collect::<Vec<_>>())?;

    let (png, stamp) = cache_files(paths, profile_id, variant.as_ref().map(|v| v.id.as_str()));
    let mut key = files.fingerprint(recipe);
    if let Some(program) = &cover_program {
        key = format!("{key}+{program}");
    }
    if let Some(c) = &cover_from {
        key = format!("{key}+{}/{}", c.dir, c.patch);
    }
    let wanted = |state: &str| format!("{key} {state}");
    let found = |state: &str| match state {
        "none" => None,
        _ => Some(Cover {
            png: png.clone(),
            scrambled: state == "scrambled",
        }),
    };
    match fs::read_to_string(&stamp) {
        Ok(s) if s == wanted("none") => return Ok(None),
        Ok(s) if [wanted("png"), wanted("scrambled")].contains(&s) && png.is_file() => {
            return Ok(found(&s[key.len() + 1..]));
        }
        _ => {}
    }

    let title = extract(
        game,
        profile.version_id.as_deref(),
        recipe,
        cover_program.as_deref(),
        &files,
    );
    fs::create_dir_all(stamp.parent().expect("covers have a folder"))?;
    let state = match title {
        Ok(title) => {
            write_png(&title.image, &title.colors, &png)?;
            tracing::info!("extracted the title screen of {profile_id}");
            if title.scrambled { "scrambled" } else { "png" }
        }
        Err(e) => {
            tracing::info!("no title screen for {profile_id}: {e}");
            let _ = fs::remove_file(&png);
            "none"
        }
    };
    fs::write(&stamp, wanted(state))?;
    Ok(found(state))
}

/// The folders whose files the cover comes from: those DOS sees in the
/// drive root, or with `cover_from` its folder in each of them that has it.
fn cover_sources(sources: &[&Path], cover_from: Option<&CoverFrom>) -> Vec<PathBuf> {
    let Some(c) = cover_from else {
        return sources.iter().map(|s| s.to_path_buf()).collect();
    };
    sources
        .iter()
        .filter_map(|s| {
            fs::read_dir(s)
                .ok()?
                .flatten()
                .find(|e| {
                    e.file_type().is_ok_and(|t| t.is_dir())
                        && e.file_name().to_string_lossy().eq_ignore_ascii_case(&c.dir)
                })
                .map(|e| e.path())
        })
        .collect()
}

/// Forgets the cover of a removed profile, and those of its variants.
pub fn remove(paths: &AppPaths, profile_id: &str) {
    let prefix = format!("{profile_id}@");
    let of_variants = fs::read_dir(dir(paths))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(&prefix))
        });
    let own = <[PathBuf; 2]>::from(cache_files(paths, profile_id, None));
    for file in own.into_iter().chain(of_variants) {
        if let Err(e) = fs::remove_file(&file)
            && e.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!("could not remove {}: {e}", file.display());
        }
    }
}

/// The folder the frontend may show covers from.
pub fn dir(paths: &AppPaths) -> PathBuf {
    paths.cache.join("covers")
}

/// The PNG and the stamp saying which files it was made from; a variant's
/// are `<profile>@<variant>`.
fn cache_files(paths: &AppPaths, profile_id: &str, variant: Option<&str>) -> (PathBuf, PathBuf) {
    let dir = dir(paths);
    let name = match variant {
        Some(v) => format!("{profile_id}@{v}"),
        None => profile_id.to_string(),
    };
    (
        dir.join(format!("{name}.png")),
        dir.join(format!("{name}.stamp")),
    )
}

/// The files DOS sees in the drive root: the mod's over the base game's.
pub(crate) struct Files {
    /// Bare name, path, size and modification time; earlier folders win.
    entries: Vec<(String, PathBuf, u64, u128)>,
}

impl Files {
    pub(crate) fn new(dirs: &[&Path]) -> Result<Self> {
        let mut entries: Vec<(String, PathBuf, u64, u128)> = Vec::new();
        for dir in dirs {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let meta = entry.metadata()?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if !meta.is_file() || entries.iter().any(|e| e.0.eq_ignore_ascii_case(&name)) {
                    continue;
                }
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_nanos());
                entries.push((name, entry.path(), meta.len(), modified));
            }
        }
        entries.sort();
        Ok(Files { entries })
    }

    /// Like the composed layer, files aren't changed in place, so names,
    /// sizes and times identify them.
    pub(crate) fn fingerprint(&self, recipe: Option<&Recipe>) -> String {
        let mut h = Sha256::new();
        h.update(VERSION);
        h.update(serde_json::to_string(&recipe).expect("recipes serialize"));
        for (name, path, size, modified) in &self.entries {
            h.update(format!("\n{name}\t{}\t{size}\t{modified}", path.display()));
        }
        hex(&h.finalize())
    }

    fn path(&self, name: &str) -> Option<&Path> {
        self.entries
            .iter()
            .find(|e| e.0.eq_ignore_ascii_case(name))
            .map(|e| e.1.as_path())
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.path(name).is_some()
    }

    pub(crate) fn read(&self, name: &str) -> Option<Vec<u8>> {
        fs::read(self.path(name)?).ok()
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.0.as_str())
    }
}

/// What a mod's patch file says about the graphics.
#[derive(Debug, Default, PartialEq, Eq)]
struct Patched {
    egahead: Option<String>,
    egadict: Option<String>,
    egagraph: Option<String>,
    /// File names patched into the executable as text, e.g. a graphics
    /// file renamed to `KDREAMS2.CMP`.
    renamed: Vec<String>,
    /// The colors the game sets instead of the EGA ones.
    palette: Option<[[u8; 3]; 16]>,
    /// Files patched into the executable, e.g. a CGA mod's `C16HEAD.CK4`.
    patched_in: Vec<String>,
    /// The game draws for a CGA composite monitor.
    composite: bool,
    /// The game switches to VGA's 640x480 mode.
    vga_640x480: bool,
    /// `%patch <address> "text"` lines: text written over the executable.
    texts: Vec<(usize, String)>,
}

impl Patched {
    /// The renamed files with the extension `ext` there are.
    fn renamed_to(&self, ext: &str, files: &Files) -> impl Iterator<Item = String> {
        self.renamed
            .iter()
            .filter(move |n| has_ext(n, ext) && files.path(n).is_some())
            .cloned()
    }

    /// How a picture from the graphics file is shown; `cga`: that of a CGA
    /// release.
    fn colors(&self, cga: bool) -> Colors {
        match self.palette {
            _ if cga && self.composite => Colors::Composite,
            Some(palette) => Colors::Palette(palette),
            None => Colors::Palette(keen_graphics::EGA_PALETTE),
        }
    }
}

/// How a picture's pixels become colors.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Colors {
    Palette([[u8; 3]; 16]),
    /// CGA pixels as a composite monitor shows them.
    Composite,
}

/// Where palette patches put their 16 VGA colors, each red, green and blue
/// from 0 to 63: in Keen 1, adurdin's patch over the Turbo C++ message at
/// DS:0004 and the fading palette patch, whose first palette is the bright
/// one; in Keen 4, K1n9_Duk3's patch over the old CheckCutFile code (as in
/// Revival of Bliss).
const PALETTES: [(&str, u32); 3] = [("CK1", 0x13054), ("CK1", 0x21850), ("CK4", 0x3D5E)];

fn patched(text: &str, ext: &str) -> Patched {
    let mut names = Patched::default();
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let mut words = line.split_whitespace();
        let Some(first) = words.next() else { continue };
        let first = first.to_ascii_lowercase();
        let argument = || {
            words
                .clone()
                .next()
                .map(|w| w.trim_matches('"').to_string())
        };
        match first.as_str() {
            "%egahead" => names.egahead = argument(),
            "%egadict" => names.egadict = argument(),
            "%egagraph" => names.egagraph = argument(),
            "%patchfile" => names
                .patched_in
                .extend(words.nth(1).map(|w| w.trim_matches('"').to_string())),
            "%patch" => {
                if names.palette.is_none() {
                    names.palette = words
                        .clone()
                        .next()
                        .and_then(|a| u32::from_str_radix(a.strip_prefix('$')?, 16).ok())
                        .filter(|&a| PALETTES.contains(&(ext, a)))
                        .and_then(|_| palette(&lines[i..]));
                }
                let address = words.clone().next().and_then(|a| {
                    let hex = a.strip_prefix('$').or_else(|| a.strip_prefix("0x"))?;
                    usize::from_str_radix(hex, 16).ok()
                });
                if let (Some(address), Some(text)) = (address, line.split('"').nth(1)) {
                    names.texts.push((address, text.to_string()));
                }
                // Text comes in quotes; file names have a dot.
                names.renamed.extend(
                    line.split('"')
                        .skip(1)
                        .step_by(2)
                        .filter(|s| s.contains('.') && !s.contains(' '))
                        .map(str::to_string),
                );
            }
            "%end" => break,
            _ => {}
        }
    }
    names.composite = recipe::sets_composite_mode(text);
    names.vga_640x480 = recipe::sets_vga_640x480(text);
    names
}

/// The 16 colors at the start of the `%patch` on the first of `lines`, if
/// it starts with 48 plain numbers up to 63 (decimal unless `$` hex).
fn palette(lines: &[&str]) -> Option<[[u8; 3]; 16]> {
    let values = lines
        .iter()
        .enumerate()
        .take_while(|(i, l)| *i == 0 || !l.trim_start().starts_with('%'))
        .flat_map(|(i, l)| {
            let code = l.split('#').next().unwrap_or_default();
            // Skips `%patch` and the address.
            code.split_whitespace().skip(if i == 0 { 2 } else { 0 })
        })
        .take(48)
        .map(|w| match w.strip_prefix('$') {
            Some(h) => u8::from_str_radix(h, 16).ok(),
            None => w.parse::<u8>().ok(),
        })
        .collect::<Option<Vec<u8>>>()?;
    if values.len() < 48 || values.iter().any(|&v| v > 63) {
        return None;
    }
    let mut colors = [[0; 3]; 16];
    for (color, rgb) in colors.iter_mut().zip(values.chunks(3)) {
        for (c, &v) in color.iter_mut().zip(rgb) {
            *c = v << 2 | v >> 4;
        }
    }
    Some(colors)
}

/// `CK1`-`CK6`, `KDR`.
fn extension(game: &Game) -> String {
    match game.id.strip_prefix("keen") {
        Some(n) => format!("CK{n}"),
        None => "KDR".into(),
    }
}

/// A title screen and how to show it.
#[derive(Debug)]
struct Title {
    image: Image,
    colors: Colors,
    /// See [`Cover::scrambled`].
    scrambled: bool,
}

/// `cover_program` is the one whose title screen the index entry names as
/// the cover, where the recipe runs a menu.
fn extract(
    game: &Game,
    version_id: Option<&str>,
    recipe: Option<&Recipe>,
    cover_program: Option<&str>,
    files: &Files,
) -> std::result::Result<Title, String> {
    let ext = extension(game);
    let patch = patch_of(game, recipe, files);
    let (image, cga, scrambled) =
        title(game, version_id, recipe, cover_program, files, &ext, &patch)?;
    Ok(Title {
        image,
        colors: patch.colors(cga),
        scrambled,
    })
}

/// What the patch file `recipe` applies says about the graphics.
fn patch_of(game: &Game, recipe: Option<&Recipe>, files: &Files) -> Patched {
    recipe
        .and_then(|r| patch_file(r, files))
        .and_then(|p| files.read(&p))
        .map(|t| patched(&String::from_utf8_lossy(&t), &extension(game)))
        .unwrap_or_default()
}

/// The patch file a recipe applies: its own, or the first one a program it
/// runs names, as Keen Q's `KEENQ.COM`, a compiled batch file that runs
/// `CK2PATCH GEEL.PAT`.
fn patch_file(recipe: &Recipe, files: &Files) -> Option<String> {
    if let Some(patch) = recipe.patch_file() {
        return Some(patch.to_string());
    }
    let Recipe::Program { program, .. } = recipe else {
        return None;
    };
    let program = files.read(program)?;
    recipe::patches_named_in(&program, files.names())
        .first()
        .map(|n| n.to_string())
}

/// The names a Vorticons game opens its files under, from a stem like
/// `EGAHEAD` or `LEVEL90`. A patch may write new names over the executable's
/// own (`EGAHEAD`, `LEVEL`, the extension), as Norp the Yorp 3 does to open
/// `TITLES1.NY3`; they count where a `%patch` starts right on one of those,
/// found in the unpacked executable. A file missing under the new extension
/// is taken under the old one, as Keen 0: Printed to Pluto keeps its
/// `EGAHEAD.CK1` beside `LEVEL90.CK0`.
fn vorticons_names<'a>(
    game: &Game,
    files: &'a Files,
    texts: &'a [(usize, String)],
    ext: &str,
) -> impl Fn(&str) -> String + 'a {
    let patched = renamer(game, files, texts);
    let (old_ext, ext) = (ext.to_string(), patched(ext));
    move |stem: &str| {
        let digits = stem.trim_start_matches(|c: char| !c.is_ascii_digit());
        let base = patched(&stem[..stem.len() - digits.len()]);
        let name = format!("{base}{digits}.{ext}");
        let old = format!("{base}{digits}.{old_ext}");
        if files.path(&name).is_none() && files.path(&old).is_some() {
            old
        } else {
            name
        }
    }
}

/// What a text in the game's executable became: the text a `%patch` in
/// `texts` writes right where it starts in the unpacked image, else the
/// text itself. Mods rename files this way (Keen Q's `CK2` → `CKQ`).
pub(crate) fn renamer<'a>(
    game: &Game,
    files: &Files,
    texts: &'a [(usize, String)],
) -> impl Fn(&str) -> String + 'a {
    let image = if texts.is_empty() {
        None
    } else {
        game.executables.iter().find_map(|e| unpacked(files, e))
    };
    move |original: &str| -> String {
        let renamed = image.as_ref().and_then(|image| {
            texts
                .iter()
                .find(|(address, _)| {
                    image.get(*address..address + original.len()) == Some(original.as_bytes())
                })
                .map(|(_, text)| text.trim_end_matches('\0').to_string())
        });
        renamed.unwrap_or_else(|| original.to_string())
    }
}

/// The names a Vorticons game opens the files `stems` under among `files`
/// (see [`vorticons_names`]).
pub(crate) fn vorticons_files(
    game: &Game,
    recipe: &Recipe,
    files: &Files,
    stems: impl Iterator<Item = String>,
) -> Vec<String> {
    let texts = patch_texts(game, recipe, files);
    let name = vorticons_names(game, files, &texts, &extension(game));
    stems.map(|s| name(&s)).collect()
}

/// Whether the title screen of the mod in `layers` is another than that of
/// what it's played over; `None` where one of the two can't be read.
pub(crate) fn title_changed(
    game: &Game,
    version_id: Option<&str>,
    cover_program: Option<&str>,
    layers: &profiles::Layers,
) -> Option<bool> {
    let m = layers.mod_layer.as_ref()?;
    let below: Vec<&Path> = m
        .base
        .iter()
        .chain(&layers.lower)
        .map(PathBuf::as_path)
        .collect();
    if below.is_empty() {
        return None;
    }
    let title = |dirs: &[&Path], recipe, program| {
        extract(game, version_id, recipe, program, &Files::new(dirs).ok()?).ok()
    };
    let old = title(&below, None, None)?;
    let new = title(&layers.sources(), Some(&m.recipe), cover_program)?;
    Some((new.image, new.colors) != (old.image, old.colors))
}

/// The names a Vorticons game opens its `EGAHEAD`, `EGALATCH` and
/// `EGASPRIT` under among `files`, with what the patch file `recipe`
/// applies writes over them (see [`vorticons_names`]).
pub(crate) fn vorticons_graphics(game: &Game, recipe: &Recipe, files: &Files) -> [String; 3] {
    let texts = patch_texts(game, recipe, files);
    let name = vorticons_names(game, files, &texts, &extension(game));
    ["EGAHEAD", "EGALATCH", "EGASPRIT"].map(name)
}

/// The load image of the executable `name` among `files`, unpacked. Many
/// profiles share one game's executable, so images are kept by file.
fn unpacked(files: &Files, name: &str) -> Option<Arc<Vec<u8>>> {
    type Images = HashMap<(PathBuf, u64, u128), Arc<Vec<u8>>>;
    static IMAGES: OnceLock<Mutex<Images>> = OnceLock::new();
    let (_, path, size, modified) = files
        .entries
        .iter()
        .find(|e| e.0.eq_ignore_ascii_case(name))?;
    let key = (path.clone(), *size, *modified);
    let images = IMAGES.get_or_init(Default::default);
    if let Some(image) = images.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Some(image.clone());
    }
    let image = Arc::new(keen_graphics::load_image(&fs::read(path).ok()?).ok()?);
    images
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, image.clone());
    Some(image)
}

/// The `%patch <address> "text"` lines of the patch file `recipe` applies.
pub(crate) fn patch_texts(game: &Game, recipe: &Recipe, files: &Files) -> Vec<(usize, String)> {
    patch_file(recipe, files)
        .and_then(|p| files.read(&p))
        .map(|t| texts_written(game, &String::from_utf8_lossy(&t)))
        .unwrap_or_default()
}

/// The `%patch <address> "text"` lines of the patch file `text`.
pub(crate) fn texts_written(game: &Game, text: &str) -> Vec<(usize, String)> {
    patched(text, &extension(game)).texts
}

/// Graphics files an executable opens under names of its own.
#[derive(Debug, PartialEq)]
struct OwnGraphics<'a> {
    graph: &'a str,
    head: Option<&'a str>,
    dict: Option<&'a str>,
}

/// The graphics files among `names` that a source mod's executable (its
/// unpacked `image`) opens instead of the game's `EGAGRAPH.<ext>`: Foray in
/// the Forest's FITF-X.EXE opens EGAGRAPH.CKS and EGAHEAD.CKS and has the
/// dictionary built in. Keen Dreams Gold Edition names them after itself, as
/// Keen Dreams 1.13 does: `KDGOLD.EGA`, with `.EHD` and `.EDT`.
fn own_graphics<'a>(image: &[u8], names: &[&'a str], ext: &str) -> Option<OwnGraphics<'a>> {
    let opened = recipe::files_named_in(image, names.iter().copied());
    let find = |stem: Option<&str>, file_ext: Option<&str>| {
        opened.iter().copied().find(|n| {
            n.rsplit_once('.').is_some_and(|(s, e)| {
                stem.is_none_or(|stem| s.eq_ignore_ascii_case(stem))
                    && match file_ext {
                        Some(file_ext) => e.eq_ignore_ascii_case(file_ext),
                        None => !e.eq_ignore_ascii_case(ext),
                    }
            })
        })
    };
    if let Some(graph) = find(Some("EGAGRAPH"), None) {
        return Some(OwnGraphics {
            graph,
            head: find(Some("EGAHEAD"), None),
            dict: find(Some("EGADICT"), None),
        });
    }
    let graph = find(None, Some("EGA"))?;
    let stem = graph.rsplit_once('.').map(|(s, _)| s);
    Some(OwnGraphics {
        graph,
        head: find(stem, Some("EHD")),
        dict: find(stem, Some("EDT")),
    })
}

fn title(
    game: &Game,
    version_id: Option<&str>,
    recipe: Option<&Recipe>,
    cover_program: Option<&str>,
    files: &Files,
    ext: &str,
    patch: &Patched,
) -> std::result::Result<(Image, bool, bool), String> {
    let need = |name: &str| files.read(name).ok_or(format!("{name} missing"));
    // Renamed files come first; only existing ones of the right kind count.
    let candidates = |ext: &str, standard: String| -> Vec<String> {
        patch
            .renamed_to(ext, files)
            .chain(std::iter::once(standard))
            .collect()
    };
    let mut last = String::from("no title screen");

    match game.engine {
        Engine::Vorticons => {
            // Mods with the tileset loader patch keep the title level's
            // tiles in a file of their own. Some ship a TILEHEAD naming files
            // they lack, like Fireblaze; their game draws from EGALATCH.
            let name = vorticons_names(game, files, &patch.texts, ext);
            let tileset = files
                .read(&name("TILEHEAD"))
                .and_then(|t| keen_graphics::vorticons_tileset_name(&t, 90))
                .and_then(|name| files.read(&name));
            let (head, latch) = (need(&name("EGAHEAD"))?, need(&name("EGALATCH"))?);
            let (width, height) = if patch.vga_640x480 {
                (640, 480)
            } else {
                (320, 200)
            };
            keen_graphics::vorticons_title_sized(
                &head,
                &latch,
                &need(&name("LEVEL90"))?,
                tileset.as_deref(),
                width,
                height,
            )
            .map(|image| {
                let scrambled = keen_graphics::vorticons_latch_is_short(&head, &latch);
                (image, false, scrambled)
            })
            .map_err(|e| e.to_string())
        }
        Engine::Dreams => {
            for name in candidates("CMP", "KDREAMS.CMP".into()) {
                match files.read(&name).map(|c| keen_graphics::dreams_title(&c)) {
                    Some(Ok(image)) => return Ok((image, false, false)),
                    Some(Err(e)) => last = format!("{name}: {e}"),
                    None => last = format!("{name} missing"),
                }
            }
            // v1.0 and the CGA release v1.05 draw it from a map.
            let (Some(exe), Some(maps)) = (files.read("KDREAMS.EXE"), files.read("GAMEMAPS.KDR"))
            else {
                return Err(last);
            };
            for (name, cga) in [("EGAGRAPH.KDR", false), ("CGAGRAPH.KDR", true)] {
                let Some(graphics) = files.read(name) else {
                    continue;
                };
                match keen_graphics::dreams_map_title(&exe, &graphics, &maps, cga) {
                    Ok(image) => return Ok((image, cga, false)),
                    Err(e) => last = format!("{name}: {e}"),
                }
            }
            Err(last)
        }
        Engine::Galaxy => galaxy_graphics(
            game,
            version_id,
            recipe,
            cover_program,
            files,
            patch,
            &|graph, image| graph.title(image),
        )
        .map(|(image, cga)| (image, cga, false)),
    }
}

/// Reads something from a graphics file, given with the unpacked program.
type GraphReader<'a, T> =
    dyn Fn(&EgaGraph, &[u8]) -> std::result::Result<T, keen_graphics::Error> + 'a;

/// What `read` gets from the graphics file a Keen 4-6 game or mod draws
/// from, given with the unpacked program, and whether that's a CGA release's.
/// Several files and programs may be tried until one can be read.
fn galaxy_graphics<T>(
    game: &Game,
    version_id: Option<&str>,
    recipe: Option<&Recipe>,
    cover_program: Option<&str>,
    files: &Files,
    patch: &Patched,
    read: &GraphReader<'_, T>,
) -> std::result::Result<(T, bool), String> {
    let ext = &*extension(game);
    let mut last = String::from("no graphics");
    // A mod's own program may be a changed game executable that
    // holds its own header and dictionary.
    let names: Vec<&str> = files.names().collect();
    // The index entry may name the program whose title is the
    // cover, where the recipe runs a menu.
    let program = match recipe {
        Some(Recipe::Program { program, .. }) => Some(program.as_str()),
        _ => None,
    };
    let mut exes: Vec<String> = cover_program
        .into_iter()
        .chain(program)
        .map(str::to_string)
        .collect();
    for exe_name in &exes {
        let Some(image) = unpacked(files, exe_name) else {
            continue;
        };
        let Some(own) = own_graphics(&image, &names, ext) else {
            continue;
        };
        let Some(graph) = files.read(own.graph) else {
            continue;
        };
        let (graph_name, head, dict) = (
            own.graph,
            own.head.and_then(|n| files.read(n)),
            own.dict.and_then(|n| files.read(n)),
        );
        let opened = keen_graphics::galaxy_graph(&image, &graph, head.as_deref(), dict.as_deref());
        match opened.and_then(|g| read(&g, &image)) {
            Ok(found) => return Ok((found, false)),
            Err(e) => last = format!("{graph_name} with {exe_name}: {e}"),
        }
    }
    exes.extend(
        version_id
            .and_then(|id| game.versions.iter().find(|v| v.id == id))
            .and_then(|v| v.start.clone())
            .into_iter()
            .chain(game.executables.iter().cloned())
            .filter(|e| names.iter().any(|n| n.eq_ignore_ascii_case(e))),
    );
    let head = files.read(
        patch
            .egahead
            .as_deref()
            .unwrap_or(&format!("EGAHEAD.{ext}")),
    );
    let dict = files.read(
        patch
            .egadict
            .as_deref()
            .unwrap_or(&format!("EGADICT.{ext}")),
    );
    let graph_names = patch
        .egagraph
        .iter()
        .cloned()
        .chain(patch.renamed_to(ext, files))
        .chain([format!("EGAGRAPH.{ext}")]);
    for graph_name in graph_names {
        let Some(graph) = files.read(&graph_name) else {
            last = format!("{graph_name} missing");
            continue;
        };
        for exe_name in &exes {
            let Some(image) = unpacked(files, exe_name) else {
                continue;
            };
            let opened =
                keen_graphics::galaxy_graph(&image, &graph, head.as_deref(), dict.as_deref());
            match opened.and_then(|g| read(&g, &image)) {
                Ok(found) => return Ok((found, false)),
                Err(e) => last = format!("{graph_name} with {exe_name}: {e}"),
            }
        }
    }
    // The CGA releases. Mods may rename CGAGRAPH (as C16GRAPH in
    // Keen 4 Composite CGA Edition) and patch their own header in.
    let cga = format!("CGAGRAPH.{ext}");
    let mut cga_names: Vec<String> = files
        .names()
        .filter(|n| {
            let upper = n.to_ascii_uppercase();
            upper.ends_with(&format!("GRAPH.{ext}"))
                && upper != format!("EGAGRAPH.{ext}")
                && upper != cga
        })
        .map(str::to_string)
        .collect();
    cga_names.push(cga);
    let heads: Vec<Vec<u8>> = patch
        .patched_in
        .iter()
        .filter(|n| n.to_ascii_uppercase().ends_with(&format!("HEAD.{ext}")))
        .filter_map(|n| files.read(n))
        .collect();
    for cga_name in cga_names {
        let Some(graph) = files.read(&cga_name) else {
            continue;
        };
        for exe_name in &exes {
            let Some(image) = unpacked(files, exe_name) else {
                continue;
            };
            let heads = heads.iter().map(|h| Some(h.as_slice())).chain([None]);
            for head in heads {
                let opened = keen_graphics::galaxy_cga_graph(&image, &graph, head);
                match opened.and_then(|g| read(&g, &image)) {
                    Ok(found) => return Ok((found, true)),
                    Err(e) => last = format!("{cga_name} with {exe_name}: {e}"),
                }
            }
        }
    }
    Err(last)
}

/// Where the releases have their 16x16 tiles.
fn tile_layouts(game: &Game) -> &'static [Layout] {
    const fn layout(starts: &'static [usize], background: usize, foreground: usize) -> Layout {
        Layout {
            starts,
            background,
            foreground,
        }
    }
    match game.id.as_str() {
        // Of several that fit as well, the last is taken.
        "keen4" => {
            &const {
                [
                    // Source mods: Foray in the Forest, Keen Dreams Gold
                    // Edition, Atroxian Realm.
                    layout(&[], 3168, 3780),
                    layout(&[], 1440, 1206),
                    layout(&[], 1386, 3214),
                    // 1.0 and 1.1, later ones, the special demo.
                    layout(&[515, 523, 478], 1296, 2916),
                ]
            }
        }
        "keen5" => &const { [layout(&[450], 1512, 2952)] },
        // The CGA release starts earlier; the demos have fewer.
        "keen6" => &const { [layout(&[438, 434], 2376, 2736), layout(&[324], 1296, 2736)] },
        _ => &const { [layout(&[370], 1440, 1206)] },
    }
}

/// The tiles the levels of a game or mod are built from, and how to show
/// them. Mods for Keen 1-3 may have others for each `level`.
pub(crate) fn tiles(
    game: &Game,
    version_id: Option<&str>,
    recipe: Option<&Recipe>,
    cover_program: Option<&str>,
    files: &Files,
    level: Option<u8>,
) -> std::result::Result<(Tiles, Colors), String> {
    let ext = extension(game);
    let patch = patch_of(game, recipe, files);
    let (tiles, cga) = match game.engine {
        Engine::Vorticons => {
            let name = vorticons_names(game, files, &patch.texts, &ext);
            let need = |stem: &str| {
                let name = name(stem);
                files.read(&name).ok_or(format!("{name} missing"))
            };
            let tileset = level.and_then(|level| {
                let head = files.read(&name("TILEHEAD"))?;
                files.read(&keen_graphics::vorticons_tileset_name(&head, level.into())?)
            });
            let tiles = keen_graphics::vorticons::tiles(
                &need("EGAHEAD")?,
                &need("EGALATCH")?,
                tileset.as_deref(),
            );
            (tiles.map_err(|e| e.to_string())?, false)
        }
        Engine::Galaxy => galaxy_graphics(
            game,
            version_id,
            recipe,
            cover_program,
            files,
            &patch,
            &|graph, _| Tiles::from_graph(graph, tile_layouts(game)),
        )?,
        Engine::Dreams => dreams_graphics(game, files, &patch, &|graph, _| {
            Tiles::from_graph(graph, tile_layouts(game))
        })?,
    };
    Ok((tiles, patch.colors(cga)))
}

/// The pictures and sprites of a game or mod, and how to show them.
pub(crate) fn graphics(
    game: &Game,
    version_id: Option<&str>,
    recipe: Option<&Recipe>,
    cover_program: Option<&str>,
    files: &Files,
) -> std::result::Result<(Graphics, Colors), String> {
    let patch = patch_of(game, recipe, files);
    let read: &GraphReader<Graphics> = &|graph, _| Graphics::from_graph(graph);
    let (graphics, cga) = match game.engine {
        Engine::Vorticons => {
            let name = vorticons_names(game, files, &patch.texts, &extension(game));
            let need = |stem: &str| {
                let name = name(stem);
                files.read(&name).ok_or(format!("{name} missing"))
            };
            let graphics = keen_graphics::vorticons::graphics(
                &need("EGAHEAD")?,
                &need("EGALATCH")?,
                &need("EGASPRIT")?,
            );
            (graphics.map_err(|e| e.to_string())?, false)
        }
        Engine::Galaxy => {
            galaxy_graphics(game, version_id, recipe, cover_program, files, &patch, read)?
        }
        Engine::Dreams => dreams_graphics(game, files, &patch, read)?,
    };
    Ok((graphics, patch.colors(cga)))
}

/// What `read` gets from Keen Dreams' graphics file, as
/// [`galaxy_graphics`].
fn dreams_graphics<T>(
    game: &Game,
    files: &Files,
    patch: &Patched,
    read: &GraphReader<'_, T>,
) -> std::result::Result<(T, bool), String> {
    let mut last = String::from("no graphics");
    // Often written into the program with `%patchfile`.
    let part = |named: &Option<String>, stem: &str| {
        let patched_in = || {
            patch
                .patched_in
                .iter()
                .find(|n| n.to_ascii_uppercase().starts_with(stem))
        };
        files.read(named.as_ref().or_else(patched_in)?)
    };
    let head = part(&patch.egahead, "EGAHEAD");
    let dict = part(&patch.egadict, "EGADICT");
    let ega = patch
        .egagraph
        .iter()
        .cloned()
        .chain(patch.renamed_to("EGA", files))
        .chain(["KDREAMS.EGA".into(), "EGAGRAPH.KDR".into()])
        .map(|n| (n, false));
    let cga = ["KDREAMS.CGA", "CGAGRAPH.KDR"].map(|n| (n.to_string(), true));
    for (name, cga) in ega.chain(cga) {
        let Some(graph) = files.read(&name) else {
            continue;
        };
        for image in game.executables.iter().filter_map(|e| unpacked(files, e)) {
            let opened = match &head {
                Some(head) => EgaGraph::from_files(&graph, head, 4, dict.as_deref(), &image),
                None => EgaGraph::from_exe(&graph, &image, 4),
            };
            let found = opened
                .map(|g| if cga { g.cga() } else { g })
                .and_then(|g| read(&g, &image));
            match found {
                Ok(found) => return Ok((found, cga)),
                Err(e) => last = format!("{name}: {e}"),
            }
        }
    }
    Err(last)
}

fn write_png(image: &Image, colors: &Colors, path: &Path) -> Result<()> {
    let rgb = match colors {
        Colors::Palette(palette) => image.to_rgb_with(palette),
        Colors::Composite => image.to_composite_rgb(),
    };
    write_rgb_png(image.width as u32, image.height as u32, &rgb, path)
}

pub fn write_rgb_png(width: u32, height: u32, rgb: &[u8], path: &Path) -> Result<()> {
    // Its own file: two callers may write the same image at once, and the
    // second rename would find the shared one gone.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let tmp = path.with_extension(format!("{}.tmp", NEXT.fetch_add(1, Ordering::Relaxed)));
    let written = (|| -> Result<()> {
        let file = io::BufWriter::new(fs::File::create(&tmp)?);
        let mut encoder = png::Encoder::new(file, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(io::Error::other)?;
        writer
            .write_image_data(rgb)
            .and_then(|()| writer.finish())
            .map_err(io::Error::other)?;
        Ok(crate::fs_retry::rename(&tmp, path)?)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;
    use crate::source::testutil::*;

    #[test]
    fn reads_graphics_names_from_patch_files() {
        let names = patched(
            "%ext ck4\n%version 1.4\n%egahead EGAHEAD.CK4\n%EGADICT \"dict.ck4\"\n\
             %egagraph xmm_grph.ck4\n\
             %patch $23DFD \"KDREAMS2.CMP\"\n%patch $2F1A5 \"meminfo.txt\" 0\n\
             %patch $1000 \"Press a key\" $00\n%patchfile $1EE40 \"STORY.CK4\"\n\
             %end\n%patch $1 \"AFTER.END\"\n",
            "CK4",
        );
        assert_eq!(
            names,
            Patched {
                egahead: Some("EGAHEAD.CK4".into()),
                egadict: Some("dict.ck4".into()),
                egagraph: Some("xmm_grph.ck4".into()),
                renamed: vec!["KDREAMS2.CMP".into(), "meminfo.txt".into()],
                palette: None,
                patched_in: vec!["STORY.CK4".into()],
                composite: false,
                vga_640x480: false,
                texts: vec![
                    (0x23DFD, "KDREAMS2.CMP".into()),
                    (0x2F1A5, "meminfo.txt".into()),
                    (0x1000, "Press a key".into()),
                ],
            }
        );
    }

    #[test]
    fn reads_palettes_from_patch_files() {
        // As in Sunset: decimal values over several lines, with comments.
        let mut text = String::from("%ext ck1\n#Change the palette\n%patch $13054 \n");
        for i in 0..16 {
            text += &format!("       {:02} 00 $3F  #color {i}\n", i * 4);
        }
        text += "%patch $6E46  $E8 $D3 $D5 $90 $90\n";
        let palette = patched(&text, "CK1").palette.unwrap();
        assert_eq!(palette[0], [0, 0, 255]);
        assert_eq!(palette[1], [16, 0, 255]);
        assert_eq!(palette[15], [243, 0, 255]);

        // Only Keen 1 has them there; too few colors don't count.
        assert_eq!(patched(&text, "CK2").palette, None);
        let short = "%patch $21850 00 00 00 63 63 63\n%patch $1 $00\n";
        assert_eq!(patched(short, "CK1").palette, None);
    }

    #[test]
    fn writes_the_same_png_from_several_threads_at_once() {
        // The library card and the variant menu may ask for one cover together.
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("cover.png");
        let rgb = vec![0u8; 320 * 200 * 3];
        std::thread::scope(|s| {
            let writers: Vec<_> = (0..8)
                .map(|_| s.spawn(|| write_rgb_png(320, 200, &rgb, &path)))
                .collect();
            for w in writers {
                w.join().unwrap().unwrap();
            }
        });
        assert!(path.is_file());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }

    #[test]
    fn caches_missing_titles_and_notices_changed_files() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path().join("data"));
        paths.ensure().unwrap();
        let db = Db::open_in_memory().unwrap();
        let src = tmp.path().join("k4");
        write_folder(&src, KEEN4);
        library::import(&paths, &db, &src).unwrap();

        // The test game's files are stand-ins, so there's no title.
        assert_eq!(cover(&paths, &db, "keen4-1").unwrap(), None);
        let (png, stamp) = cache_files(&paths, "keen4-1", None);
        let first = fs::read_to_string(&stamp).unwrap();
        assert!(first.ends_with(" none"));
        assert!(!png.exists());

        let base = paths.library.join("keen4-1").join("base");
        fs::write(base.join("EGAGRAPH.CK4"), b"changed").unwrap();
        assert_eq!(cover(&paths, &db, "keen4-1").unwrap(), None);
        assert_ne!(fs::read_to_string(&stamp).unwrap(), first);

        // A variant's cover goes with the profile's.
        let (_, of_variant) = cache_files(&paths, "keen4-1", Some("hard"));
        fs::write(&of_variant, "x").unwrap();
        assert!(of_variant.ends_with("keen4-1@hard.stamp"));
        remove(&paths, "keen4-1");
        assert!(!stamp.exists() && !of_variant.exists());
        assert!(cover(&paths, &db, "nope").is_err());
        assert!(cover_of(&paths, &db, "keen4-1", Some("hard")).is_err());
    }

    #[test]
    fn reads_hex_palettes_at_the_fading_patch() {
        let colors: Vec<String> = (0..48).map(|i| format!("${:02X}", i % 64)).collect();
        let text = format!("%patch $21850 {}\n%end\n", colors.join(" "));
        let palette = patched(&text, "CK1").palette.unwrap();
        assert_eq!(palette[0], [0, 4, 8]);
        assert_eq!(palette[15], [182, 186, 190]);

        // Elsewhere, or with a value over 63, it's no palette.
        assert_eq!(
            patched(&text.replace("$21850", "$21852"), "CK1").palette,
            None
        );
        assert_eq!(patched(&text.replace("$2F", "$40"), "CK1").palette, None);
    }

    #[test]
    fn reads_keen4_palettes() {
        // As in Revival of Bliss: the address with a comment, then the colors.
        let mut text = String::from(
            "%ext ck4
%patch $3D5E	# K1n9_Duk3 mod
",
        );
        for _ in 0..16 {
            text.push_str(
                "       00 00 42  #Blue
",
            );
        }
        text.push_str(
            "
#Set the palette
%patch $3CE5  $90 $90
",
        );
        assert_eq!(patched(&text, "CK4").palette, Some([[0, 0, 170]; 16]));
        assert_eq!(patched(&text, "CK5").palette, None);
    }

    /// The files of a Keen 1 title: one 16x16 tile (blue), an 8x1 title
    /// bitmap (dark grey) and a 22x15 level of that tile, as in
    /// `keen-graphics/tests/formats.rs`.
    fn keen1_title() -> Vec<(&'static str, Vec<u8>)> {
        let mut head = vec![0u8; 48];
        head[0..4].copy_from_slice(&33u32.to_le_bytes()); // plane size
        head[8..12].copy_from_slice(&48u32.to_le_bytes()); // bitmap table
        head[28..30].copy_from_slice(&1u16.to_le_bytes()); // 16x16 tiles
        head[34..36].copy_from_slice(&1u16.to_le_bytes()); // bitmaps
        head[36..40].copy_from_slice(&32u32.to_le_bytes());
        head.extend([1, 0, 1, 0, 0, 0, 0, 0]); // 1 byte wide, 1 row, at 0
        head.extend(b"TITLE\0\0\0");

        let mut latch = Vec::new();
        for plane in 0..4 {
            latch.extend([if plane == 0 { 0xFF } else { 0 }; 32]);
            latch.push(if plane == 3 { 0xFF } else { 0 });
        }

        let (w, h) = (22u16, 15u16);
        let mut level = ((16 + 2 * u32::from(w * h)) * 2).to_le_bytes().to_vec();
        for word in [w, h, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] {
            level.extend(word.to_le_bytes());
        }
        for word in [0xFEFE, w * h, 0, 0xFEFE, w * h, 0] {
            level.extend(word.to_le_bytes());
        }
        vec![
            ("EGAHEAD.CK1", head),
            ("EGALATCH.CK1", latch),
            ("LEVEL90.CK1", level),
        ]
    }

    /// A tileset loader file with one red tile, and the TILEHEAD naming it
    /// for the title level.
    fn tileset(name: &str) -> [(&'static str, Vec<u8>); 2] {
        let mut tls = vec![0u8; 64];
        tls[0..2].copy_from_slice(&1u16.to_le_bytes()); // tiles
        tls[4..6].copy_from_slice(&32u16.to_le_bytes()); // plane length
        tls[14..18].copy_from_slice(&64u32.to_le_bytes());
        for plane in 0..4 {
            tls.extend([if plane == 2 { 0xFF } else { 0 }; 32]);
        }
        let mut tilehead = vec![0u8; 91 * 16];
        tilehead[90 * 16..][..name.len()].copy_from_slice(name.as_bytes());
        [("TILEHEAD.CK1", tilehead), ("TITLE.TLS", tls)]
    }

    /// Extracts the title of `game` from `files` with a patch recipe.
    fn extract_from(game: &str, files: &[(&str, Vec<u8>)]) -> std::result::Result<Title, String> {
        let tmp = tempfile::tempdir().unwrap();
        for (name, data) in files {
            fs::write(tmp.path().join(name), data).unwrap();
        }
        let recipe = Recipe::Patch {
            patcher: "CKPATCH.EXE".into(),
            patch: "MOD.PAT".into(),
            args: Vec::new(),
        };
        let files = Files::new(&[tmp.path()]).unwrap();
        extract(
            catalog::game(game).unwrap(),
            None,
            Some(&recipe),
            None,
            &files,
        )
    }

    #[test]
    fn finds_vorticons_files_renamed_in_the_executable() {
        // As Norp the Yorp 3: new names written over the executable's.
        let strings = b"EGAHEAD\0EGALATCH\0LEVEL\0CK1\0";
        // A header of two paragraphs; the load image starts after it.
        let exe = [b"MZ".as_slice(), &[0; 6], &[2, 0], &[0; 0x16], strings].concat();
        let patch = "%patch 0x0 \"TITLES1\"\n%patch 0x8 \"LANDSCAP\"\n\
                     %patch 0x11 \"N3MAP\"\n%patch 0x17 \"NY1\"\n";
        let mut files: Vec<(&str, Vec<u8>)> = keen1_title()
            .into_iter()
            .zip(["TITLES1.NY1", "LANDSCAP.NY1", "N3MAP90.NY1"])
            .map(|((_, data), name)| (name, data))
            .collect();
        files.push(("KEEN1.EXE", exe));
        files.push(("MOD.PAT", patch.as_bytes().to_vec()));
        let pixels = extract_from("keen1", &files).unwrap().image.pixels;
        assert_eq!((pixels[0], pixels[320 + 32]), (1, 8));
    }

    #[test]
    fn finds_the_patch_file_a_program_names() {
        // As Keen Q's KEENQ.COM, a compiled batch file swapping two patches.
        let tmp = tempfile::tempdir().unwrap();
        let com = b"/C RENAME GEEL3.PAT GEEL.PAT\r\0CK2patch.exe\0 geel.pat\r";
        for (name, data) in [
            ("KEENQ.COM", com.as_slice()),
            ("GEEL.PAT", b""),
            ("GEEL3.PAT", b""),
        ] {
            fs::write(tmp.path().join(name), data).unwrap();
        }
        let files = Files::new(&[tmp.path()]).unwrap();
        let program = |name: &str| Recipe::Program {
            program: name.into(),
            args: Vec::new(),
        };
        assert_eq!(
            patch_file(&program("KEENQ.COM"), &files).as_deref(),
            Some("GEEL3.PAT")
        );
        fs::write(tmp.path().join("PLAIN.EXE"), b"no patches").unwrap();
        let files = Files::new(&[tmp.path()]).unwrap();
        assert_eq!(patch_file(&program("PLAIN.EXE"), &files), None);
    }

    #[test]
    fn takes_vorticons_files_missing_under_a_new_extension_under_the_old() {
        // As Keen 0: Printed to Pluto: LEVEL90.CK0 beside EGAHEAD.CK1.
        let exe = [b"MZ".as_slice(), &[0; 6], &[2, 0], &[0; 0x16], b"CK1\0"].concat();
        let mut files = keen1_title();
        files[2].0 = "LEVEL90.CK0";
        files.push(("KEEN1.EXE", exe));
        files.push(("MOD.PAT", b"%patch 0x0 \"CK0\"\n".to_vec()));
        let pixels = extract_from("keen1", &files).unwrap().image.pixels;
        assert_eq!((pixels[0], pixels[320 + 32]), (1, 8));
    }

    #[test]
    fn draws_the_whole_screen_of_640x480_mods() {
        // As Keen 1 640x480 Redux: mode 12h.
        let mut files = keen1_title();
        files.push(("MOD.PAT", b"%patch $6CB0 $B8 $12 $00 $CD $10".to_vec()));
        let image = extract_from("keen1", &files).unwrap().image;
        assert_eq!((image.width, image.height), (640, 480));
        assert_eq!((image.pixels[0], image.pixels[640 + 32]), (1, 8));
    }

    #[test]
    fn draws_keen1_levels_from_the_named_tileset_or_egalatch() {
        let pixel = |files: &[(&str, Vec<u8>)]| extract_from("keen1", files).unwrap().image.pixels;

        let plain = keen1_title();
        let pixels = pixel(&plain);
        assert_eq!((pixels[0], pixels[320 + 32]), (1, 8));
        assert!(!extract_from("keen1", &plain).unwrap().scrambled);

        // An EGALATCH shorter than EGAHEAD says, as in Keen Static.
        let mut short = plain.clone();
        short[1].1.truncate(99);
        let title = extract_from("keen1", &short).unwrap();
        assert!(title.scrambled);
        assert_eq!(title.image.pixels[320 + 32], 0);

        // DOS names are case-insensitive: title.tls is TITLE.TLS.
        let with_tileset = [plain.clone(), tileset("title.tls LS\0").into()].concat();
        let pixels = pixel(&with_tileset);
        assert_eq!((pixels[0], pixels[320 + 32]), (4, 8));

        // A TILEHEAD naming a file the mod lacks, like Fireblaze's.
        let [tilehead, _] = tileset("MISSING.TLS");
        assert_eq!(pixel(&[plain.clone(), vec![tilehead]].concat())[0], 1);

        let without_level: Vec<_> = plain.into_iter().filter(|f| f.0 != "LEVEL90.CK1").collect();
        assert_eq!(
            extract_from("keen1", &without_level).unwrap_err(),
            "LEVEL90.CK1 missing"
        );
    }

    #[test]
    fn draws_covers_in_the_palette_the_patch_sets() {
        let Title { image, colors, .. } = extract_from("keen1", &keen1_title()).unwrap();
        assert_eq!(colors, Colors::Palette(keen_graphics::EGA_PALETTE));

        let mut text = String::from("%ext ck1\n%patch $13054\n");
        for i in 0..16 {
            text += &format!("{} 0 0\n", i * 4);
        }
        let files = [keen1_title(), vec![("MOD.PAT", text.into_bytes())]].concat();
        let Title {
            image: patched_image,
            colors,
            ..
        } = extract_from("keen1", &files).unwrap();
        assert_eq!(patched_image, image);
        let Colors::Palette(palette) = colors else {
            panic!("{colors:?}")
        };
        assert_eq!(palette[1], [16, 0, 0]);
        assert_eq!(palette[8], [130, 0, 0]);

        // The PNG has the patch's colors: the blue tile, the grey title.
        let tmp = tempfile::tempdir().unwrap();
        let png_path = tmp.path().join("cover.png");
        write_png(&image, &Colors::Palette(palette), &png_path).unwrap();
        let decoder = png::Decoder::new(io::BufReader::new(fs::File::open(&png_path).unwrap()));
        let mut reader = decoder.read_info().unwrap();
        let mut rgb = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut rgb).unwrap();
        assert_eq!(&rgb[..3], &[16, 0, 0]);
        let title = (320 + 32) * 3;
        assert_eq!(&rgb[title..title + 3], &[130, 0, 0]);
    }

    /// A Softdisk library holding a 16x1 one-plane `TITLESCR.LBM` whose
    /// first `left` pixels are set.
    fn dreams_cmp(left: u8) -> Vec<u8> {
        let mut bmhd = [0u8; 20];
        bmhd[0..2].copy_from_slice(&16u16.to_be_bytes());
        bmhd[2..4].copy_from_slice(&1u16.to_be_bytes());
        bmhd[8] = 1; // one plane
        let row = (!(u16::MAX >> left)).to_be_bytes();
        let mut form = b"ILBM".to_vec();
        for (id, data) in [(b"BMHD", &bmhd[..]), (b"BODY", &row[..])] {
            form.extend(id);
            form.extend((data.len() as u32).to_be_bytes());
            form.extend(data);
        }
        let mut lbm = b"FORM".to_vec();
        lbm.extend((form.len() as u32).to_be_bytes());
        lbm.extend(form);

        let mut lib = b"SLIB\x02\x00\x01\x00".to_vec();
        lib.extend(b"TITLESCR.LBM\0\0\0\0");
        lib.extend(0u32.to_le_bytes());
        lib.extend(((lbm.len() + 10) as u32).to_le_bytes());
        lib.extend((lbm.len() as u32).to_le_bytes());
        lib.extend(0u16.to_le_bytes());
        lib.extend(b"CUNK");
        lib.extend((lbm.len() as u32).to_le_bytes());
        lib.extend(0u16.to_le_bytes());
        lib.extend(lbm);
        lib
    }

    #[test]
    fn prefers_a_renamed_keen_dreams_library_that_works() {
        let lit = |files: &[(&str, Vec<u8>)]| {
            let image = extract_from("kdreams", files).unwrap().image;
            image.pixels.iter().filter(|&&p| p != 0).count()
        };
        let patch = (
            "MOD.PAT",
            b"%ext kdr\n%patch $23DFD \"KDREAMS2.CMP\"\n".to_vec(),
        );
        let original = ("KDREAMS.CMP", dreams_cmp(1));

        assert_eq!(lit(std::slice::from_ref(&original)), 1);
        let renamed = ("KDREAMS2.CMP", dreams_cmp(3));
        assert_eq!(lit(&[patch.clone(), original.clone(), renamed]), 3);
        // A renamed file that's missing or no library leaves the original.
        assert_eq!(lit(&[patch.clone(), original.clone()]), 1);
        let broken = ("KDREAMS2.CMP", b"nonsense".to_vec());
        assert_eq!(lit(&[patch.clone(), original, broken.clone()]), 1);
        assert!(extract_from("kdreams", &[patch, broken]).is_err());
    }

    #[test]
    fn finds_the_graphics_a_source_mod_opens() {
        // As Foray in the Forest: two builds, each opening graphics files of
        // its own.
        let names = [
            "FITF.EXE",
            "FITF-X.EXE",
            "FITF-C.EXE",
            "HINTS.COM",
            "EGAGRAPH.CKS",
            "EGAHEAD.CKS",
            "EGAGRAPH.CKC",
            "EGAHEAD.CKC",
            "EGAGRAPH.CK4",
        ];
        let x = b"CHKPOINT.CKS\0EGAHEAD.CKS\0EGAGRAPH.CKS\0MAPHEAD.CKS";
        assert_eq!(
            own_graphics(x, &names, "CK4"),
            Some(OwnGraphics {
                graph: "EGAGRAPH.CKS",
                head: Some("EGAHEAD.CKS"),
                dict: None,
            })
        );
        // The game's own names are left to the usual search.
        assert_eq!(own_graphics(b"EGAGRAPH.CK4\0", &names, "CK4"), None);
        // A name it opens that the mod doesn't have doesn't count.
        assert_eq!(own_graphics(b"EGAGRAPH.CKX\0", &names, "CK4"), None);
        // Keen Dreams Gold Edition names its graphics after itself; its
        // header is built in.
        let names = ["KDGOLD.EXE", "KDGOLD.EGA", "KDGOLD.MAP", "KDGOLD.AUD"];
        let kdg = b"KDGOLD.EDT\0KDGOLD.EHD\0KDGOLD.EGA\0KDGOLD.MAP\0KDGOLD.AUD";
        assert_eq!(
            own_graphics(kdg, &names, "CK4"),
            Some(OwnGraphics {
                graph: "KDGOLD.EGA",
                head: None,
                dict: None,
            })
        );
    }

    #[test]
    fn extension_follows_the_game() {
        let ext = |id: &str| extension(catalog::game(id).unwrap());
        assert_eq!(
            [ext("keen1"), ext("keen6"), ext("kdreams")],
            ["CK1", "CK6", "KDR"]
        );
    }

    #[test]
    fn a_cover_from_a_folder_reads_that_folder_in_each_layer() {
        let tmp = tempfile::tempdir().unwrap();
        let (mod_dir, game_dir) = (tmp.path().join("mod"), tmp.path().join("game"));
        fs::create_dir_all(mod_dir.join("Craig")).unwrap();
        fs::create_dir_all(mod_dir.join("KEEN")).unwrap();
        fs::create_dir_all(&game_dir).unwrap();
        let c = CoverFrom {
            dir: "CRAIG".into(),
            patch: "abiathar.pat".into(),
        };
        let sources = [mod_dir.as_path(), game_dir.as_path()];
        assert_eq!(cover_sources(&sources, Some(&c)), [mod_dir.join("Craig")]);
        assert_eq!(cover_sources(&sources, None), [mod_dir, game_dir]);
    }

    /// Revival of Bliss's cover from its folder `CRAIG` with its patch, on
    /// the mod unpacked into `$KEEN_MODS`, as `pnpm test:all` does.
    ///
    /// `KEEN_MODS=… cargo test covers::tests::revival_of_bliss -- --ignored`
    #[test]
    #[ignore]
    fn revival_of_bliss() {
        let root = PathBuf::from(std::env::var("KEEN_MODS").expect("KEEN_MODS"))
            .join("m.dave216.revival_of_bliss_v.1.1.k4.2024-06-08");
        let c = CoverFrom {
            dir: "CRAIG".into(),
            patch: "abiathar.pat".into(),
        };
        let sources = cover_sources(&[root.as_path()], Some(&c));
        let files = Files::new(&sources.iter().map(PathBuf::as_path).collect::<Vec<_>>()).unwrap();
        let recipe = Recipe::Patch {
            patcher: String::new(),
            patch: c.patch.clone(),
            args: Vec::new(),
        };
        let title = extract(
            catalog::game("keen4").unwrap(),
            None,
            Some(&recipe),
            None,
            &files,
        )
        .unwrap();
        assert_eq!((title.image.width, title.image.height), (320, 200));
        // Without the folder, there's no game to read.
        let files = Files::new(&[root.as_path()]).unwrap();
        assert!(
            extract(
                catalog::game("keen4").unwrap(),
                None,
                Some(&recipe),
                None,
                &files
            )
            .is_err()
        );
    }

    /// The two Keen Dreams releases without a `KDREAMS.CMP` get their title
    /// from the map, on the files as they are in `$KEEN_GAMES/versions`.
    ///
    /// `KEEN_GAMES=… cargo test covers::tests::dreams_map_titles -- --ignored`
    #[test]
    #[ignore]
    fn dreams_map_titles() {
        let games = PathBuf::from(std::env::var("KEEN_GAMES").expect("KEEN_GAMES"));
        let game = catalog::game("kdreams").unwrap();
        for folder in ["Keen Dreams v1.0", "Keen Dreams v1.05 REV 1"] {
            let files = Files::new(&[&games.join("versions").join(folder)]).unwrap();
            let title = extract(game, None, None, None, &files).expect(folder);
            assert_eq!((title.image.width, title.image.height), (320, 200));
        }
    }

    /// Extracts the titles of the mods in `$KEEN_MODS/<folder>` on top of
    /// the games in `$KEEN_GAMES` (as in `.local/games`) into `$KEEN_OUT`.
    ///
    /// `KEEN_MODS=… KEEN_GAMES=… KEEN_OUT=… cargo test covers::tests::mods -- --ignored`
    #[test]
    #[ignore]
    fn mods() {
        let dir = |var: &str| PathBuf::from(std::env::var(var).expect(var));
        let (games, out) = (dir("KEEN_GAMES"), dir("KEEN_OUT"));
        let mut failed = Vec::new();
        for entry in fs::read_dir(dir("KEEN_MODS")).unwrap() {
            let root = entry.unwrap().path();
            let info = crate::mods::inspect(&root, None).unwrap();
            let game = catalog::game(&info.game_id).unwrap();
            let (recipe, versions) = (&info.recipes[0].recipe, &info.recipes[0].version_ids);
            // CGA mods only go on the CGA release, as Keen4c16.
            let cga = !versions.is_empty() && versions.iter().all(|v| v.ends_with("-cga"));
            let (versions_dir, test_dir) = (games.join("versions"), games.join("test"));
            let base = match game.id.as_str() {
                "keen4" if cga => versions_dir.join("Commander Keen 4 v1.4 CGA"),
                "keen5" if cga => versions_dir.join("Commander Keen 5 v1.4 CGA"),
                "keen4" => versions_dir.join("Commander Keen 4 v1.4"),
                "keen6" => test_dir.join("keen6-14"),
                "kdreams" => test_dir.join("kdreams113"),
                id => test_dir.join(id),
            };
            let files = Files::new(&[&root, &base]).unwrap();
            let name = root.file_name().unwrap().to_string_lossy().into_owned();
            match extract(game, None, Some(recipe), None, &files) {
                Ok(title) => write_png(
                    &title.image,
                    &title.colors,
                    &out.join(format!("{name}.png")),
                )
                .unwrap(),
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
