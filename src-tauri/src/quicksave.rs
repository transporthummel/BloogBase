//! QuickSave and QuickLoad: F6 saves the running game in the last slot,
//! named QUICK, and F9 loads it again, with no menu and no questions. A
//! built-in patch of the games, like one-button firing: the keys call the
//! game's own save and load code, so the result is an ordinary save.
//!
//! For Keen 1-3 v1.31 and v1.32, Keen 1 v1.34, Keen 4-6 v1.4 EGA and CGA,
//! Keen 4/5 v1.4 GT, Keen 6 v1.5 EGA and CGA and Keen Dreams v1.93 and v1.13
//! so far, and for source mods whose addresses are known, as their source
//! rebuilds to the executable they ship or that has its symbols: Return to
//! the Shadowlands v1.8, Atroxian Realm v1.4, Keen Dreams Gold Edition of
//! 2026-05-31 and 2027-01-02, Operation Station Infiltration v1.4 and
//! DarkAle's New Keen 5 Levelpack v1.1. Foray in the Forest has QuickSave of its own and only gets
//! F6 as another key for it. Keen 1-3 save and load only on the world map, as
//! their own menus do. The code was written against the reconstructed sources
//! of the games and the mods' own (docs/patching.md).
//!
//! The patch goes only where the code is still as the episode shipped it,
//! read as DOS runs it: with the mod's patch file writes. Where it can't, the
//! status says why, for the profile's page and the notice F6 and F9 show
//! over the game.

use std::fs;
use std::path::{Path, PathBuf};

use keen_saves::SaveLayout;
use serde::Serialize;
use specta::Type;

use crate::catalog::Game;
use crate::error::Result;
use crate::patchfile::{Files, Target, patch_exe, target_image, targets, with_lines};
use crate::profiles::ModLayer;
use crate::recipe::{self, Recipe};
use crate::{ckpatch, detect};

mod patches;

use patches::PATCHES;

/// Where a game or mod stands with the patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum QuickSave {
    /// The code is as shipped; the patch fits.
    Patchable,
    /// The patch is already in.
    BuiltIn,
    /// The mod has QuickSave and QuickLoad of its own, with its own slots
    /// and rules, and the patch that puts F6 on its QuickSave is in.
    ModsOwn,
    /// The game's executable is a release there's no patch for.
    OtherVersion,
    /// What runs is an executable of the mod's own, or one it changed.
    OwnExe,
    /// The mod's patch files change the code where the patch goes.
    ModPatches,
    /// The patcher that runs the mod's patch files can't take `RW` values,
    /// which the patch needs.
    OldPatcher,
    /// What the mod runs can't be told.
    Unknown,
}

impl QuickSave {
    /// Whether F6 and F9 save and load.
    pub fn available(self) -> bool {
        matches!(
            self,
            QuickSave::Patchable | QuickSave::BuiltIn | QuickSave::ModsOwn
        )
    }
}

/// Bytes the patch changes, at an offset into the load image: as shipped,
/// and patched.
#[derive(Clone, Copy)]
struct Site {
    offset: usize,
    original: &'static [u8],
    patched: &'static [u8],
    /// Where in `patched` a segment word starts that has to be relocated:
    /// a far call into another segment.
    segments: &'static [usize],
}

/// The patch for one version of an episode.
struct Patch {
    game: &'static str,
    /// The version as patch files call it.
    version: &'static str,
    sites: &'static [Site],
    /// The mod has QuickSave of its own; the patch only puts F6 on it.
    mods_own: bool,
    /// How the executable's saves are laid out; `None` for a source mod,
    /// whose build may save more than the game's.
    saves: Option<SaveLayout>,
}

/// How the saves of the patched versions of a game are laid out.
const fn layout_of(game: &str) -> SaveLayout {
    match game.as_bytes() {
        b"keen4" => SaveLayout::Levels { at: 128 },
        b"keen5" => SaveLayout::Levels { at: 130 },
        b"keen6" => SaveLayout::Levels { at: 132 },
        b"kdreams" => SaveLayout::Levels { at: 100 },
        _ => SaveLayout::Vorticons,
    }
}

/// The most values the patcher takes in one `%patch` line; CKPatch stops at
/// longer ones with "Parameter is too long".
const MAX_VALUES: usize = 96;

impl Patch {
    const fn new(game: &'static str, version: &'static str, sites: &'static [Site]) -> Patch {
        Patch {
            game,
            version,
            sites,
            mods_own: false,
            saves: Some(layout_of(game)),
        }
    }

    /// The patch for a source mod's own build.
    const fn source_mod(
        game: &'static str,
        version: &'static str,
        sites: &'static [Site],
    ) -> Patch {
        Patch {
            saves: None,
            ..Patch::new(game, version, sites)
        }
    }

    /// The patch as patch file lines, relocated words as `RW` values.
    fn lines(&self) -> String {
        let mut out = String::from("\n# QuickSave (F6) and QuickLoad (F9), added by BloogBase\n");
        for site in self.sites {
            let mut at = 0;
            while at < site.patched.len() {
                out.push_str(&format!("%patch ${:04X}", site.offset + at));
                let mut values = 0;
                while at < site.patched.len() && values < MAX_VALUES {
                    if site.segments.contains(&at) {
                        let w = u16::from_le_bytes([site.patched[at], site.patched[at + 1]]);
                        out.push_str(&format!(" ${w:04X}RW"));
                        at += 2;
                    } else {
                        out.push_str(&format!(" ${:02X}", site.patched[at]));
                        at += 1;
                    }
                    values += 1;
                }
                out.push('\n');
            }
        }
        out
    }

    /// `Patchable`, or `BuiltIn` or `ModsOwn` once it's in; `None` where the code is neither.
    fn classify(&self, image: &[u8]) -> Option<QuickSave> {
        let at = |site: &Site| image.get(site.offset..site.offset + site.original.len());
        if self.sites.iter().all(|s| at(s) == Some(s.patched)) {
            Some(if self.mods_own {
                QuickSave::ModsOwn
            } else {
                QuickSave::BuiltIn
            })
        } else if self.sites.iter().all(|s| at(s) == Some(s.original)) {
            Some(QuickSave::Patchable)
        } else {
            None
        }
    }

    /// Whether the patch has far calls into other segments, whose segment
    /// words a patch file can only give as `RW` values.
    fn relocates(&self) -> bool {
        self.sites.iter().any(|s| !s.segments.is_empty())
    }
}

/// Patchers known to take `RW` values, by SHA-256: CKPatch has them from
/// 0.10 on, the ones BloogBase brings included. MultiMania's KDrPatch 0.9.0
/// and a few patchers mods ship stop at them with "Invalid numeric format",
/// and the mod wouldn't start.
const READS_RW: [&str; 13] = [
    // CK4PATCH: 0.10.0 (bundled), 0.11.3, 0.11.2, and two from mods
    "a853b0bbe44a6b6c33ba6a0e9109978f7fa164c267275a402fd527890cac9246",
    "c5f7fc76f28f57e85d3abda2ad57edb10f984c2df61ab0ada468f02b8904e037",
    "5936f0751951ed07fa28f679163b44263e090b6936ffce9a13764afb672dd79b",
    "7e15a29669005b7d5c15ab0954127cf6232d394463c4d1ad4cff1bd607918e87",
    "64825a06764f540538fd5d9d444c8ed439d15433328ead9721663c3854cccb2a",
    // CK5PATCH: 0.10.0 (bundled), 0.11.3, 0.11.2, one from a mod
    "16340cb3b17544d748cda46e5d747993bdda348256b8d584c0311cae1d14b79c",
    "8cf0a2ed3aa6c89eff9bf333512b68e0c2540a224a04e2c47e85be4335c68167",
    "8ba02c71c8c87cbc293ad17dba0212273a757f412e34bf48d0aacbc01136cbde",
    "8e05cdebd4ddda85c6c1f3e91951d2574c131419a2cd38751fcd0d57e2d43be7",
    // CK6PATCH: 0.10.0 (bundled), 0.11.3
    "86088f82245a56cf61596e79328a2cde0a68138e056033e2f5ff8f0b23a18b17",
    "d444ac57ad25a435595e6847e4479387199332296886390b5574d0ec20dfdc8e",
    // KDRPATCH: 0.11.3 (bundled), one from a mod
    "fa4a341c287eaa2fb3dc4ca50bf8e57303935b7951933f9c65df94df31f42cfd",
    "c78f13a5058c7f0f7ac440181ecb4f3d0043e6a9c03db7af88190b0e369beb4f",
];

/// Patchers that can't take `RW` values, by SHA-256, whose mods start the
/// same with the one BloogBase brings (each mod shipping one checked in
/// DOSBox, docs/patching.md): QuickSave puts that one in their place.
const STANDS_IN_FOR: [&str; 8] = [
    // CK4PATCH: 0.9.0, 0.5.1, one of unknown version
    "9663e367b07f61bd64165fb3f30150636181b9e64eb224695071efbdabc1b2ed",
    "b4d43f9b93eb8feccc4ff7a4e326c723f5e1e5888fd0d138ece04c0fc587d3ae",
    "143de017665c365db2a1f4a41762f4e96199296c474d473ada855093ddcf5505",
    // CK5PATCH: 0.5.1, 0.9.0
    "04c237229342756a99e561a0fe44fb1e728b5caffc344a942e40c00a1d8070c0",
    "357bab3b279710dc482e8a4c161de15818f863b6c6199c31558fe0b9a85b7ab6",
    // CK6PATCH: 0.5.1, 0.9.0
    "4d0b202efb4423c07c013fc892b6c6939b61fd34574ac003a3e7a2e58cd6cb19",
    "95bb1bf33765d04af6724c08a573ebf232c8b4da34cea73b7994cde5181bb897",
    // KDRPATCH: MultiMania's 0.9.0
    "286d680e167810653fec050509e32d82fc32db7b54921fedbddf4cf675c0b894",
];

/// The patcher that runs a profile's patch files, as QuickSave sees it.
#[derive(Debug, PartialEq, Eq)]
enum Patcher {
    /// It takes `RW` values.
    ReadsRw,
    /// It doesn't, but the one BloogBase brings can take its place, here.
    StandIn(PathBuf),
    /// It doesn't, and stays.
    Old,
}

/// The patcher that runs a profile's patch files: the recipe's patcher,
/// else the game's patcher among its files, else the one BloogBase brings.
fn patcher(game: &Game, recipe: &Recipe, files: &Files) -> Patcher {
    let name = match recipe {
        Recipe::Patch { patcher, .. } => Some(patcher.clone()),
        _ => files
            .names()
            .into_iter()
            .find(|n| recipe::patcher_game(n) == Some(game.id.as_str())),
    };
    let (path, exe) = match name.and_then(|n| files.find(&n)) {
        Some(path) => {
            let exe = fs::read(&path).ok();
            (Some(path), exe)
        }
        None => (
            None,
            ckpatch::bundled(&game.id).map(|(_, exe)| exe.to_vec()),
        ),
    };
    let hash = exe.map(|e| detect::sha256_hex(&e));
    match (hash.as_deref(), path) {
        (Some(h), _) if READS_RW.contains(&h) => Patcher::ReadsRw,
        (Some(h), Some(path)) if stands_in_for(h) => Patcher::StandIn(path),
        _ => Patcher::Old,
    }
}

/// Whether the one BloogBase brings takes the place of the patcher with
/// SHA-256 `hash`; in tests, also of `tests::OLD_PATCHER`.
fn stands_in_for(hash: &str) -> bool {
    #[cfg(test)]
    if hash == detect::sha256_hex(tests::OLD_PATCHER) {
        return true;
    }
    STANDS_IN_FOR.contains(&hash)
}

/// Whether the patcher that runs a profile's patch files takes `RW` values,
/// or the one BloogBase brings takes its place.
fn patcher_reads_rw(game: &Game, recipe: &Recipe, files: &Files) -> bool {
    patcher(game, recipe, files) != Patcher::Old
}

/// The patches for a game, one per version.
fn patches(game_id: &str) -> impl Iterator<Item = &'static Patch> + '_ {
    PATCHES.iter().filter(move |p| p.game == game_id)
}

/// The patch that fits what `target` runs, and how it stands with it; else
/// why none fits. `rw`: whether the patcher that runs the profile's patch
/// files takes `RW` values.
fn judge(
    game: &Game,
    target: &Target,
    files: &Files,
    rw: bool,
) -> (Option<&'static Patch>, QuickSave) {
    // Several patches may share a version; its image is read once.
    let mut images: Vec<(&str, Option<Vec<u8>>)> = Vec::new();
    for p in patches(&game.id) {
        let at = images.iter().position(|(v, _)| *v == p.version);
        let at = at.unwrap_or_else(|| {
            images.push((p.version, target_image(game, target, files, p.version)));
            images.len() - 1
        });
        let Some(q) = images[at].1.as_ref().and_then(|i| p.classify(i)) else {
            continue;
        };
        if q == QuickSave::Patchable && matches!(target, Target::Patch(_)) && p.relocates() && !rw {
            return (None, QuickSave::OldPatcher);
        }
        return (Some(p), q);
    }
    (None, why_not(game, target, files))
}

/// Why no patch fits what `target` runs: the executable below a patch file
/// fits one, so the patch file is in the way; else it's a release without a
/// patch, or no release at all.
fn why_not(game: &Game, target: &Target, files: &Files) -> QuickSave {
    let exe = match target {
        Target::Exe(path) => Some(path.clone()),
        Target::Patch(_) => files.episode_exe(game),
    };
    let Some(exe) = exe.and_then(|p| fs::read(p).ok()) else {
        return QuickSave::Unknown;
    };
    let shipped_fits = || {
        keen_graphics::load_image(&exe)
            .is_ok_and(|image| patches(&game.id).any(|p| p.classify(&image).is_some()))
    };
    if matches!(target, Target::Patch(_)) && shipped_fits() {
        QuickSave::ModPatches
    } else if detect::is_original_executable(&game.id, &exe) {
        QuickSave::OtherVersion
    } else {
        QuickSave::OwnExe
    }
}

/// What `recipe` runs, as [`targets`], through a source mod's own starter:
/// Foray in the Forest's `FITF.EXE` is a menu that starts one of two game
/// programs it names. Only where they fit a patch for such a mod: a starter
/// may also run the game's patcher, which needs the executable as shipped.
fn runs(game: &Game, recipe: &Recipe, files: &Files) -> Vec<Target> {
    let targets = targets(game, recipe, files);
    if targets.is_empty()
        && let Some(exe) = below_generated_patch(game, recipe, files)
    {
        return vec![Target::Exe(exe)];
    }
    let [Target::Exe(starter)] = targets.as_slice() else {
        return targets;
    };
    if !matches!(recipe, Recipe::Program { .. }) {
        return targets;
    }
    let Ok(program) = fs::read(starter) else {
        return targets;
    };
    let names = files.names();
    let started: Vec<Target> = recipe::files_named_in(&program, names.iter().map(String::as_str))
        .into_iter()
        .filter_map(|n| files.find(n))
        .filter(|path| path != starter)
        .filter(|path| {
            crate::patchfile::image(path).is_some_and(|image| {
                patches(&game.id).any(|p| p.mods_own && p.classify(&image).is_some())
            })
        })
        .map(Target::Exe)
        .collect();
    if started.is_empty() { targets } else { started }
}

/// The executable below a patch file that a batch file has a program of the
/// mod's write before it runs the patcher, as Keen 1 Randomiser's
/// `RANDKEEN.EXE` writes `RNDKEEN1.PAT`: there is nothing to add the patch to
/// yet, so it goes into the executable the patcher loads. What the program
/// will write can't be told; the Randomiser's stays clear of the patch. Only
/// patches without segment words, which leave the relocation table alone:
/// CKPatch takes the executable with those.
fn below_generated_patch(game: &Game, recipe: &Recipe, files: &Files) -> Option<PathBuf> {
    let Recipe::Batch { file } = recipe else {
        return None;
    };
    let text = fs::read(files.find(file)?).ok()?;
    let mut generator = false;
    for cmd in recipe::batch_commands(&String::from_utf8_lossy(&text)) {
        let Some(program) = files.find_with(&cmd[0], &["EXE", "COM"]) else {
            continue;
        };
        if !recipe::is_patcher_at(&program) {
            generator = true;
        } else if generator && cmd.len() > 1 {
            let exe = files.episode_exe(game)?;
            let image = crate::patchfile::image(&exe)?;
            return patches(&game.id)
                .any(|p| !p.relocates() && p.classify(&image).is_some())
                .then_some(exe);
        }
    }
    None
}

/// Whether the patch exists for the game at all.
pub fn supports(game_id: &str) -> bool {
    patches(game_id).next().is_some()
}

/// The parts of a mod whose own menu starts whole games in folders of their
/// own, the index entry's `saveDirs`: each folder with the batch files in it
/// that run the game or its patcher, as Revival of Bliss's `KEEN\file.bat`.
/// Empty for a mod whose recipe tells what it runs. A folder without such a
/// batch file is left out: Revival of Bliss's epilogue is only written by its
/// menu, once the password is entered.
fn parts(game: &Game, layer: &ModLayer, dirs: &[&Path]) -> Vec<(String, Recipe)> {
    if layer.save_dirs.is_empty() || !targets(game, &layer.recipe, &Files(dirs)).is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for part in &layer.save_dirs {
        let inside: Vec<PathBuf> = dirs.iter().map(|d| d.join(&part.dir)).collect();
        let inside: Vec<&Path> = inside.iter().map(PathBuf::as_path).collect();
        let files = Files(&inside);
        let mut names = files.names();
        names.sort();
        names.dedup();
        for file in names {
            if !file.to_ascii_lowercase().ends_with(".bat") {
                continue;
            }
            let recipe = Recipe::Batch { file };
            if !targets(game, &recipe, &files).is_empty() {
                out.push((part.dir.clone(), recipe));
            }
        }
    }
    out
}

/// Where a profile stands with the patch, as [`status`], also for a mod
/// with whole games in folders ([`parts`]): one that can't take it speaks
/// for all. `layer` is `None` for a game alone.
pub fn profile_status(game: &Game, layer: Option<&ModLayer>, dirs: &[&Path]) -> Option<QuickSave> {
    let Some(layer) = layer else {
        return status(game, &Recipe::Episode, dirs);
    };
    let parts = parts(game, layer, dirs);
    if parts.is_empty() {
        return status(game, &layer.recipe, dirs);
    }
    let judged: Vec<QuickSave> = parts
        .iter()
        .map(|(part, recipe)| {
            let inside: Vec<PathBuf> = dirs.iter().map(|d| d.join(part)).collect();
            let inside: Vec<&Path> = inside.iter().map(PathBuf::as_path).collect();
            status(game, recipe, &inside)
        })
        .collect::<Option<_>>()?;
    Some(together(&judged))
}

/// How the saves of what a profile runs are laid out, `dirs` as for
/// [`profile_status`]: only where all of it matches a patch, so its code is
/// known. `None` where that can't be told; nothing may judge the saves then.
pub fn save_layout(game: &Game, layer: Option<&ModLayer>, dirs: &[&Path]) -> Option<SaveLayout> {
    let layout = |recipe: &Recipe, dirs: &[&Path]| {
        let files = Files(dirs);
        let rw = patcher_reads_rw(game, recipe, &files);
        let layouts = runs(game, recipe, &files)
            .iter()
            .map(|t| judge(game, t, &files, rw).0?.saves)
            .collect::<Option<Vec<_>>>()?;
        same(&layouts)
    };
    let Some(layer) = layer else {
        return layout(&Recipe::Episode, dirs);
    };
    let parts = parts(game, layer, dirs);
    if parts.is_empty() {
        return layout(&layer.recipe, dirs);
    }
    let layouts = parts
        .iter()
        .map(|(part, recipe)| {
            let inside: Vec<PathBuf> = dirs.iter().map(|d| d.join(part)).collect();
            let inside: Vec<&Path> = inside.iter().map(PathBuf::as_path).collect();
            layout(recipe, &inside)
        })
        .collect::<Option<Vec<_>>>()?;
    same(&layouts)
}

/// The layout all of `layouts` share, if they do.
fn same(layouts: &[SaveLayout]) -> Option<SaveLayout> {
    let first = *layouts.first()?;
    layouts.iter().all(|l| *l == first).then_some(first)
}

/// Applies the patch to a profile's files in `dir`, as [`apply`], in each of
/// a mod's [`parts`] if it has them.
pub fn apply_profile(game: &Game, layer: Option<&ModLayer>, dir: &Path) -> Result<QuickSave> {
    let Some(layer) = layer else {
        return apply(game, &Recipe::Episode, dir);
    };
    let parts = parts(game, layer, &[dir]);
    if parts.is_empty() {
        return apply(game, &layer.recipe, dir);
    }
    let status = profile_status(game, Some(layer), &[dir]).unwrap_or(QuickSave::Unknown);
    if status == QuickSave::Patchable {
        for (part, recipe) in &parts {
            apply(game, recipe, &dir.join(part))?;
        }
    }
    Ok(status)
}

/// How all of `judged` stand together: one that can't take the patch speaks
/// for all, then one that still can.
fn together(judged: &[QuickSave]) -> QuickSave {
    if judged.is_empty() {
        QuickSave::Unknown
    } else if let Some(q) = judged.iter().find(|q| !q.available()) {
        *q
    } else if judged.iter().all(|q| *q != QuickSave::Patchable) {
        judged[0]
    } else {
        QuickSave::Patchable
    }
}

/// Where a profile stands with the patch; `None` for games without it.
/// `dirs` are its files, topmost first, e.g. the mod's over the install's.
pub fn status(game: &Game, recipe: &Recipe, dirs: &[&Path]) -> Option<QuickSave> {
    if !supports(&game.id) {
        return None;
    }
    let files = Files(dirs);
    let rw = patcher_reads_rw(game, recipe, &files);
    let judged: Vec<QuickSave> = runs(game, recipe, &files)
        .iter()
        .map(|t| judge(game, t, &files, rw).1)
        .collect();
    Some(together(&judged))
}

/// Applies the patch to the files in `dir`, a disposable copy, wherever what
/// the profile runs fits it. Patch files get the patch's lines; an
/// executable run directly is rewritten unpacked and patched.
pub fn apply(game: &Game, recipe: &Recipe, dir: &Path) -> Result<QuickSave> {
    let dirs = [dir];
    let Some(status) = status(game, recipe, &dirs) else {
        return Ok(QuickSave::Unknown);
    };
    if status != QuickSave::Patchable {
        return Ok(status);
    }
    let files = Files(&dirs);
    let patcher = patcher(game, recipe, &files);
    let rw = patcher != Patcher::Old;
    let mut stood_in = false;
    for target in runs(game, recipe, &files) {
        let (Some(patch), QuickSave::Patchable) = judge(game, &target, &files, rw) else {
            continue;
        };
        match target {
            Target::Patch(path) => {
                let mut text = fs::read(&path)?;
                // For the patcher that takes the old one's place, as it
                // reads what the old one read (`adapt_patches` in compose.rs).
                if matches!(patcher, Patcher::StandIn(_)) && patch.relocates() {
                    let latin1: String = text.iter().map(|&b| char::from(b)).collect();
                    if let Some(adapted) = ckpatch::as_older_versions(&latin1) {
                        text = adapted.chars().map(|c| c as u8).collect();
                    }
                    stood_in = true;
                }
                fs::write(
                    &path,
                    with_lines(&text, &patch.lines(), patch.version, false),
                )?;
            }
            Target::Exe(path) => {
                let Ok(exe) = keen_graphics::unpack_exe(&fs::read(&path)?) else {
                    continue;
                };
                let writes: Vec<(usize, &[u8])> =
                    patch.sites.iter().map(|s| (s.offset, s.patched)).collect();
                let segments: Vec<usize> = patch
                    .sites
                    .iter()
                    .flat_map(|s| s.segments.iter().map(|at| s.offset + at))
                    .collect();
                if let Some(exe) = patch_exe(&exe, &writes, &segments) {
                    fs::write(&path, exe)?;
                }
            }
        }
    }
    if let (true, Patcher::StandIn(path)) = (stood_in, &patcher)
        && let Some((_, exe)) = ckpatch::bundled(&game.id)
    {
        fs::write(path, exe)?;
    }
    Ok(status)
}

#[cfg(test)]
pub mod tests;
