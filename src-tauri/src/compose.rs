//! Composed lower layers: the install's base files with a mod's files copied
//! on top (PLAN.md §4.2), the episode unpacked for patchers that need it, a
//! DPMI host for DJGPP programs, CKPatch for mods without one, and
//! one-button firing patched in where it's on, the player's custom
//! patches, Keen 1's graphics unpacked, and Keen Dreams quitting without a
//! LOADSCN.EXE that's missing. Disposable; rebuilt whenever the inputs change.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use keen_graphics::{lzexe, vorticons};
use rusqlite::params;
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use crate::catalog::{Engine, Game, glob_match};
use crate::ckpatch;
use crate::covers;
use crate::custom_patches::{self, Custom};
use crate::db::Db;
use crate::detect::hex;
use crate::error::Result;
use crate::farewell;
use crate::firing;
use crate::new_levels;
use crate::paths::AppPaths;
use crate::profiles::ModLayer;
use crate::quicksave;
use crate::recipe::{self, Recipe, has_ext};

/// Archives inside a mod (extras, sources) are never needed by the game.
const SKIPPED: &[&str] = &["ZIP", "RAR", "7Z"];

/// CWSDPMI r7, unmodified, which DJGPP programs load for DPMI; DOSBox has
/// none built in. Its license and source: `assets/cwsdpmi/cwsdpmi.doc`.
const CWSDPMI: &[u8] = include_bytes!("../assets/cwsdpmi/CWSDPMI.EXE");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    Game,
    /// The mod a mod is played over.
    Below,
    Mod,
}

struct Input {
    path: PathBuf,
    /// As spelled on disk, `/`-separated.
    rel: String,
    size: u64,
    modified: u128,
}

/// A profile's composed lower layer.
pub struct Composed {
    pub dir: PathBuf,
    /// Whether it differs from the one the profile was last played with,
    /// or there was none (a new profile, or `state/` restored since).
    pub changed: bool,
}

/// Returns the composed directory of `profile_id`, a profile of `game`,
/// building it if it's missing or out of date. `base` is `None` for a
/// standalone mod, which has only its own files. With `firing`, one-button
/// firing with that key's scancode is patched in where it fits, then with
/// `quicksave` QuickSave and QuickLoad; `custom` patches go in after them,
/// then what `new_levels` writes for a run of only a level pack's new
/// levels.
#[allow(clippy::too_many_arguments)]
pub fn ensure(
    paths: &AppPaths,
    db: &Db,
    profile_id: &str,
    base: Option<&Path>,
    mod_layer: Option<&ModLayer>,
    game: &Game,
    firing: Option<u8>,
    quicksave: bool,
    custom: Option<&Custom>,
    new_levels: Option<&new_levels::Run>,
) -> Result<Composed> {
    let recipe = mod_layer.map_or(&Recipe::Episode, |m| &m.recipe);
    // Upper-cased path → file. DOS names are case-insensitive, so a mod's
    // `level01.ck1` replaces the base's `LEVEL01.CK1`.
    let mut inputs: BTreeMap<String, Input> = BTreeMap::new();
    // A mod played over another one goes over that one's files, but not its
    // saves: they are for the levels this one replaces.
    let below = mod_layer.and_then(|m| m.base.as_deref());
    let layers = [
        (base, Layer::Game),
        (below, Layer::Below),
        (mod_layer.map(|m| m.files.as_path()), Layer::Mod),
    ];
    let roots: Vec<&Path> = layers.iter().rev().filter_map(|(r, _)| *r).collect();
    let graphics = compressed_graphics(game, recipe, &roots)?;
    for (root, layer) in layers.into_iter().filter_map(|(r, l)| Some((r?, l))) {
        for input in scan(root)? {
            if layer != Layer::Game && SKIPPED.iter().any(|e| has_ext(&input.rel, e)) {
                continue;
            }
            if layer == Layer::Below && game.saves.iter().any(|p| glob_match(p, &input.rel)) {
                continue;
            }
            inputs.insert(input.rel.to_ascii_uppercase(), input);
        }
    }

    let no_farewell = farewell::supports(&game.id) && !inputs.contains_key(farewell::PROGRAM);
    let hash = composition_hash(
        &inputs,
        recipe,
        firing,
        quicksave,
        custom,
        new_levels,
        graphics.is_some(),
        no_farewell,
    );
    let dir = paths.composed(profile_id);
    let stored: Option<String> = db.conn().query_row(
        "SELECT composed_hash FROM profiles WHERE id = ?1",
        [profile_id],
        |r| r.get(0),
    )?;
    if stored.as_deref() == Some(hash.as_str()) && dir.is_dir() {
        return Ok(Composed {
            dir,
            changed: false,
        });
    }

    tracing::info!("composing {profile_id}: {} files", inputs.len());
    let tmp = dir.with_extension("tmp");
    let _ = fs::remove_dir_all(&tmp);
    for input in inputs.values() {
        let dest = tmp.join(&input.rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&input.path, &dest)?;
        trim_level(input, &dest)?;
        // Windows keeps the time when copying, Linux doesn't; saves show it.
        if let Ok(time) = fs::metadata(&input.path).and_then(|m| m.modified()) {
            File::options()
                .write(true)
                .open(&dest)?
                .set_modified(time)?;
        }
    }
    fs::create_dir_all(&tmp)?;
    if let Some(names) = &graphics {
        unpack_graphics(&inputs, names, &tmp)?;
    }
    if patcher_needs_unpacked(recipe, &inputs) {
        unpack_episode(game, &inputs, &tmp)?;
    }
    if needs_dpmi(&inputs) {
        fs::write(tmp.join("CWSDPMI.EXE"), CWSDPMI)?;
    }
    if let Some((name, exe)) = missing_patcher(game, &inputs) {
        fs::write(tmp.join(name), exe)?;
        adapt_patches(game, &inputs, &tmp)?;
    }
    if let Some(key) = firing {
        let status = firing::apply(game, recipe, &tmp, key)?;
        tracing::info!("one-button firing for {profile_id}: {status:?}");
    }
    if quicksave {
        let status = quicksave::apply_profile(game, mod_layer, &tmp)?;
        tracing::info!("QuickSave for {profile_id}: {status:?}");
    }
    // They're set for a game copy, so there is one.
    if let (Some(custom), Some(base)) = (custom, base) {
        let status = custom_patches::apply(game, recipe, &tmp, base, custom)?;
        tracing::info!("custom patches for {profile_id}: {status:?}");
    }
    if no_farewell && farewell::apply(game, recipe, &tmp)? {
        tracing::info!("{profile_id} quits without {}", farewell::PROGRAM);
    }
    if let Some(run) = new_levels {
        new_levels::apply(game, recipe, &tmp, run)?;
        tracing::info!("only the new levels for {profile_id}: {:?}", run.shown);
    }
    match fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    crate::fs_retry::rename(&tmp, &dir)?;
    db.conn().execute(
        "UPDATE profiles SET composed_hash = ?2 WHERE id = ?1",
        params![profile_id, hash],
    )?;
    let changed = stored.as_deref() != Some(hash.as_str());
    Ok(Composed { dir, changed })
}

/// The names of `EGAHEAD`, `EGALATCH` and `EGASPRIT` in the drive `roots`
/// make up (the first one's files over the others'), if the game opens
/// them compressed and unpacks them at every start, as Keen 1 does.
pub fn compressed_graphics(
    game: &Game,
    recipe: &Recipe,
    roots: &[&Path],
) -> Result<Option<[String; 3]>> {
    if game.engine != Engine::Vorticons {
        return Ok(None);
    }
    let files = covers::Files::new(roots)?;
    let names = covers::vorticons_graphics(game, recipe, &files);
    let compressed = files
        .read(&names[0])
        .is_some_and(|head| vorticons::is_compressed(&head));
    Ok(compressed.then_some(names))
}

/// Writes the graphics files `names` in `dir` uncompressed, so the game
/// starts without unpacking them: Keen 1's "Decompressing graphics" takes
/// seconds at the speed it runs. Ones that don't unpack stay as they are,
/// for the game to deal with.
fn unpack_graphics(
    inputs: &BTreeMap<String, Input>,
    names: &[String; 3],
    dir: &Path,
) -> Result<()> {
    let [Some(head), Some(latch), Some(sprites)] = names.each_ref().map(|n| {
        inputs
            .get(&n.to_ascii_uppercase())
            .map(|i| dir.join(&i.rel))
    }) else {
        return Ok(());
    };
    match vorticons::unpack(&fs::read(&head)?, &fs::read(&latch)?, &fs::read(&sprites)?) {
        Ok(Some(unpacked)) => {
            for (path, data) in [(&latch, unpacked.egalatch), (&sprites, unpacked.egasprit)] {
                if let Some(data) = data {
                    fs::write(path, data)?;
                }
            }
            fs::write(&head, unpacked.egahead)?;
        }
        Ok(None) => {}
        Err(e) => tracing::warn!("could not unpack the graphics {names:?}: {e}"),
    }
    Ok(())
}

/// Cuts a Keen 1-3 level of 64 KB or more at `dest` to its data. Level
/// editors may leave old data after a level's end; the games read the whole
/// file, and from 64 KB on past their memory into DOS's, which then can't
/// run another program (Keen 0's April Fools edition, quit to DOS).
fn trim_level(input: &Input, dest: &Path) -> Result<()> {
    if input.size < 0x10000 || !is_level(&input.rel) {
        return Ok(());
    }
    let data = fs::read(dest)?;
    if let Some(len) = level_len(&data).filter(|&len| len < data.len()) {
        tracing::info!("cut {} from {} to {len} bytes", input.rel, data.len());
        File::options()
            .write(true)
            .open(dest)?
            .set_len(len as u64)?;
    }
    Ok(())
}

/// Whether `rel` names a Keen 1-3 level, `LEVELnn.CK1` to `.CK3`.
fn is_level(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel).as_bytes();
    name.len() == 11
        && name[..5].eq_ignore_ascii_case(b"LEVEL")
        && name[5..7].iter().all(u8::is_ascii_digit)
        && name[7..10].eq_ignore_ascii_case(b".CK")
        && matches!(name[10], b'1'..=b'3')
}

/// How many bytes of a Keen 1-3 level the game unpacks: its unpacked size,
/// then words, `FEFE` starting a run of a count and a word. `None` if it
/// ends before that size.
fn level_len(data: &[u8]) -> Option<usize> {
    let size = u32::from_le_bytes(data.get(..4)?.try_into().ok()?) as usize;
    let word = |at: usize| Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?));
    let (mut at, mut out) = (4, 0);
    while out < size {
        if word(at)? == 0xFEFE {
            out += 2 * usize::from(word(at + 2)?);
            word(at + 4)?;
            at += 6;
        } else {
            out += 2;
            at += 2;
        }
    }
    Some(at)
}

/// The file at the root that DOS runs for `name`, trying `exts` if it has
/// none.
fn find<'a>(inputs: &'a BTreeMap<String, Input>, name: &str, exts: &[&str]) -> Option<&'a Input> {
    let name = name
        .trim_start_matches(".\\")
        .trim_start_matches("C:\\")
        .to_ascii_uppercase();
    inputs
        .get(&name)
        .or_else(|| exts.iter().find_map(|e| inputs.get(&format!("{name}.{e}"))))
}

/// Whether `recipe` runs a patcher that only takes executables unpacked with
/// UNLZEXE, as CKPatch before 0.9 does. Its error says so: "Did you remember
/// to UNLZEXE the executable?"; mods using it may leave that to the player.
fn patcher_needs_unpacked(recipe: &Recipe, inputs: &BTreeMap<String, Input>) -> bool {
    let patchers: Vec<&Input> = match recipe {
        Recipe::Patch { patcher, .. } => find(inputs, patcher, &[]).into_iter().collect(),
        Recipe::Batch { file } => find(inputs, file, &[])
            .and_then(|b| fs::read(&b.path).ok())
            .map(|text| recipe::batch_commands(&String::from_utf8_lossy(&text)))
            .unwrap_or_default()
            .iter()
            .filter_map(|cmd| find(inputs, &cmd[0], &["EXE", "COM"]))
            .filter(|p| recipe::is_patcher_at(&p.path))
            .collect(),
        Recipe::Program { .. } | Recipe::Episode => Vec::new(),
    };
    patchers.iter().any(|p| {
        fs::read(&p.path)
            .ok()
            .and_then(|exe| lzexe::load_image(&exe).ok())
            .is_some_and(|image| image.windows(7).any(|w| w == b"UNLZEXE"))
    })
}

/// Writes the episode's executables in `dir` unpacked, as UNLZEXE does.
fn unpack_episode(game: &Game, inputs: &BTreeMap<String, Input>, dir: &Path) -> Result<()> {
    for input in game.executables.iter().filter_map(|e| find(inputs, e, &[])) {
        let exe = fs::read(&input.path)?;
        if !lzexe::is_lzexe91(&exe) {
            continue;
        }
        match lzexe::unpack_exe(&exe) {
            Ok(unpacked) => fs::write(dir.join(&input.rel), unpacked)?,
            Err(e) => tracing::warn!("could not unpack {}: {e}", input.rel),
        }
    }
    Ok(())
}

/// Whether a program at the root was built with DJGPP and has no
/// CWSDPMI.EXE next to it, as Simulator Keen's level generator. Without it,
/// it stops with "no DPMI - Get csdpmi*b.zip".
fn needs_dpmi(inputs: &BTreeMap<String, Input>) -> bool {
    !inputs.contains_key("CWSDPMI.EXE")
        && inputs
            .values()
            .any(|i| !i.rel.contains('/') && has_ext(&i.rel, "EXE") && is_djgpp(&i.path))
}

/// The bundled CKPatch, where a patch file at the root has no patcher next
/// to it.
fn missing_patcher(
    game: &Game,
    inputs: &BTreeMap<String, Input>,
) -> Option<(&'static str, &'static [u8])> {
    let root: Vec<&Input> = inputs.values().filter(|i| !i.rel.contains('/')).collect();
    let is_patcher = |name: &str| {
        recipe::is_patcher(name)
            || root
                .iter()
                .any(|i| i.rel == name && recipe::is_patcher_at(&i.path))
    };
    ckpatch::needed(
        &game.id,
        root.iter().map(|i| (i.rel.as_str(), text(i))),
        is_patcher,
    )
    .then(|| ckpatch::bundled(&game.id))
    .flatten()
}

/// Rewrites the patch files at the root of `dir` for the bundled CKPatch,
/// where it reads them differently from the versions they were made for.
fn adapt_patches(game: &Game, inputs: &BTreeMap<String, Input>, dir: &Path) -> Result<()> {
    for input in inputs.values().filter(|i| !i.rel.contains('/')) {
        let Some(text) = text(input) else { continue };
        if !ckpatch::is_patch_for(&game.id, &input.rel, &text) {
            continue;
        }
        // Byte for byte: comments may be in any code page.
        let bytes = fs::read(&input.path)?;
        let latin1: String = bytes.iter().map(|&b| char::from(b)).collect();
        if let Some(adapted) = ckpatch::as_older_versions(&latin1) {
            let bytes: Vec<u8> = adapted.chars().map(|c| c as u8).collect();
            fs::write(dir.join(&input.rel), bytes)?;
        }
    }
    Ok(())
}

/// A file's text, if it's small enough to be a script.
fn text(input: &Input) -> Option<String> {
    (input.size <= 1 << 20)
        .then(|| fs::read(&input.path).ok())
        .flatten()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// DJGPP's stub loader fills the first 2 KB of its programs.
fn is_djgpp(path: &Path) -> bool {
    let mut stub = Vec::new();
    File::open(path)
        .and_then(|f| f.take(2048).read_to_end(&mut stub))
        .is_ok()
        && stub.windows(8).any(|w| w == b"go32stub")
}

fn scan(root: &Path) -> Result<Vec<Input>> {
    let mut out = Vec::new();
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.map_err(io::Error::from)?;
        if !entry.file_type().is_file() {
            continue;
        }
        let meta = entry.metadata().map_err(io::Error::from)?;
        let rel = entry
            .path()
            .strip_prefix(root)
            .expect("walkdir yields children")
            .to_string_lossy()
            .replace('\\', "/");
        out.push(Input {
            path: entry.path().to_path_buf(),
            rel,
            size: meta.len(),
            modified: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos()),
        });
    }
    Ok(out)
}

/// Base and mod files are never modified in place, so names, sizes and
/// modification times identify them well enough without reading them.
#[allow(clippy::too_many_arguments)]
fn composition_hash(
    inputs: &BTreeMap<String, Input>,
    recipe: &Recipe,
    firing: Option<u8>,
    quicksave: bool,
    custom: Option<&Custom>,
    new_levels: Option<&new_levels::Run>,
    unpacked_graphics: bool,
    no_farewell: bool,
) -> String {
    let mut h = Sha256::new();
    // v2: the episode unpacked for old patchers; v3: CWSDPMI; v4: CKPatch;
    // v5: patch files adapted to it; v6: unchanged, but rebuilt once so
    // `launcher_copies` clears what older profiles hold; v7: levels of 64 KB
    // and more cut to their data; v8: KDRPATCH 0.11.3; v9: no section after
    // `%version all`. Firing v2: patch files launchers run; v3: later
    // releases.
    h.update(b"composed v9\n");
    h.update(serde_json::to_string(recipe).expect("recipes serialize"));
    if let Some(key) = firing {
        h.update(b"\none-button firing v3");
        // Space adds nothing, so copies made before the key could be chosen stay.
        if key != firing::SPACE {
            h.update(format!("\nfire key {key:02X}"));
        }
    }
    if quicksave {
        h.update(b"\nquicksave v24");
    }
    if let Some(custom) = custom {
        h.update(format!(
            "\ncustom patches v2\n{}\n{}",
            custom.version, custom.text
        ));
    }
    if let Some(run) = new_levels {
        h.update(format!("\nonly the new levels v2\n{}", run.fingerprint()));
    }
    if unpacked_graphics {
        h.update(b"\ngraphics unpacked v1");
    }
    if no_farewell {
        h.update(b"\nno farewell v1");
    }
    for input in inputs.values() {
        h.update(format!(
            "\n{}\t{}\t{}\t{}",
            input.rel,
            input.size,
            input.modified,
            input.path.display()
        ));
    }
    hex(&h.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;
    use crate::source::testutil::*;

    fn keen1() -> &'static Game {
        catalog::game("keen1").unwrap()
    }

    fn setup(tmp: &Path) -> (AppPaths, Db) {
        let paths = AppPaths::new(tmp.join("data"));
        paths.ensure().unwrap();
        let db = Db::open_in_memory().unwrap();
        db.conn()
            .execute_batch(
                "INSERT INTO installs (id, game_id, label, source, path, added_at)
                 VALUES ('keen1-1', 'keen1', 'x', 'folder', '/x', 0);
                 INSERT INTO profiles (id, install_id, state_path, created_at)
                 VALUES ('p', 'keen1-1', '/s', 0);",
            )
            .unwrap();
        (paths, db)
    }

    /// An executable packed with LZEXE 0.91 whose program is `ABC`.
    fn packed_exe() -> Vec<u8> {
        let mut exe = vec![0u8; 0x20];
        let mut set = |at: usize, w: u16| exe[at..at + 2].copy_from_slice(&w.to_le_bytes());
        set(0, 0x5A4D);
        set(8, 2); // header paragraphs
        set(0x16, 1); // the unpacker's segment
        exe[0x1C..0x20].copy_from_slice(b"LZ91");
        // Three literals, then the end: bits 1 1 1 0 1, a zero word and byte.
        exe.extend([0x17, 0x00, b'A', b'B', b'C', 0, 0, 0]);
        exe.resize(0x30, 0);
        // Registers and sizes, then no relocations.
        exe.resize(0x30 + 0x158, 0);
        exe.extend([0, 1, 0]);
        exe
    }

    #[test]
    fn old_patchers_get_the_episode_unpacked() {
        let tmp = tempfile::tempdir().unwrap();
        let (paths, db) = setup(tmp.path());
        let base = tmp.path().join("base");
        let modf = tmp.path().join("mod");
        write_folder(&base, &[("KEEN1.EXE", &packed_exe())]);
        let old = [b"MZ".as_slice(), &[0; 0x1E], b"Did you remember to UNLZEXE"].concat();
        let new = [b"MZ".as_slice(), &[0; 0x1E], b"Commander Keen Patch"].concat();
        let unpacked = |patcher: &[u8], recipe: Recipe| {
            write_folder(
                &modf,
                &[("ck1patch.exe", patcher), ("GO.BAT", b"ck1patch m.pat")],
            );
            let layer = ModLayer {
                save_dirs: Vec::new(),
                files: modf.clone(),
                base: None,
                recipe,
            };
            let dir = ensure(
                &paths,
                &db,
                "p",
                Some(base.as_path()),
                Some(&layer),
                keen1(),
                None,
                false,
                None,
                None,
            )
            .unwrap()
            .dir;
            let exe = fs::read(dir.join("KEEN1.EXE")).unwrap();
            assert_eq!(lzexe::load_image(&exe).unwrap(), b"ABC");
            !lzexe::is_lzexe91(&exe)
        };
        let patch = Recipe::Patch {
            patcher: "CK1PATCH.EXE".into(),
            patch: "m.pat".into(),
            args: Vec::new(),
        };
        let batch = Recipe::Batch {
            file: "GO.BAT".into(),
        };
        assert!(unpacked(&old, patch.clone()));
        assert!(unpacked(&old, batch.clone()));
        assert!(!unpacked(&new, patch));
        assert!(!unpacked(&new, batch));
        assert!(!unpacked(&old, Recipe::Episode));

        // A renamed one, run by a batch file, as Norp the Yorp 3 ships.
        let renamed = [old.as_slice(), b"\0Usage: CK1PATCH {patchfile|patchdir}"].concat();
        write_folder(
            &modf,
            &[("norper.exe", &renamed), ("RUN.BAT", b"norper m.pat")],
        );
        let layer = ModLayer {
            save_dirs: Vec::new(),
            files: modf.clone(),
            base: None,
            recipe: Recipe::Batch {
                file: "RUN.BAT".into(),
            },
        };
        let dir = ensure(
            &paths,
            &db,
            "p",
            Some(base.as_path()),
            Some(&layer),
            keen1(),
            None,
            false,
            None,
            None,
        )
        .unwrap()
        .dir;
        assert!(!lzexe::is_lzexe91(
            &fs::read(dir.join("KEEN1.EXE")).unwrap()
        ));
    }

    #[test]
    fn djgpp_programs_get_a_dpmi_host() {
        let tmp = tempfile::tempdir().unwrap();
        let (paths, db) = setup(tmp.path());
        let base = tmp.path().join("base");
        let modf = tmp.path().join("mod");
        write_folder(&base, &[("KEEN1.EXE", b"MZ")]);
        let djgpp = [b"MZ".as_slice(), &[0; 0x200], b"go32stub, v 2.05T"].concat();
        let compose = |files: &[(&str, &[u8])]| {
            let _ = fs::remove_dir_all(&modf);
            write_folder(&modf, files);
            let layer = ModLayer {
                save_dirs: Vec::new(),
                files: modf.clone(),
                base: None,
                recipe: Recipe::Episode,
            };
            let dir = ensure(
                &paths,
                &db,
                "p",
                Some(base.as_path()),
                Some(&layer),
                keen1(),
                None,
                false,
                None,
                None,
            )
            .unwrap()
            .dir;
            fs::read(dir.join("CWSDPMI.EXE")).ok()
        };
        assert_eq!(compose(&[("random.exe", &djgpp)]).as_deref(), Some(CWSDPMI));
        // The mod's own copy stays; deeper programs and others don't count.
        assert_eq!(
            compose(&[("random.exe", &djgpp), ("CWSDPMI.EXE", b"own")]).as_deref(),
            Some(b"own".as_slice())
        );
        assert_eq!(compose(&[("tools/random.exe", &djgpp)]), None);
        assert_eq!(compose(&[("MENU.EXE", b"MZ go32")]), None);
    }

    #[test]
    fn patch_files_without_a_patcher_get_ckpatch() {
        let tmp = tempfile::tempdir().unwrap();
        let (paths, db) = setup(tmp.path());
        let base = tmp.path().join("base");
        let modf = tmp.path().join("mod");
        write_folder(&base, &[("KEEN1.EXE", b"MZ")]);
        let pat: &[u8] = b"%ext ck1\n%patch $10 $01\n%end\n";
        let compose = |files: &[(&str, &[u8])]| {
            let _ = fs::remove_dir_all(&modf);
            write_folder(&modf, files);
            let layer = ModLayer {
                save_dirs: Vec::new(),
                files: modf.clone(),
                base: None,
                recipe: Recipe::Program {
                    program: "ROBOKEEN.EXE".into(),
                    args: Vec::new(),
                },
            };
            let dir = ensure(
                &paths,
                &db,
                "p",
                Some(base.as_path()),
                Some(&layer),
                keen1(),
                None,
                false,
                None,
                None,
            )
            .unwrap()
            .dir;
            fs::read(dir.join("CK1PATCH.EXE")).ok()
        };
        // As Robot Rebellion, whose ROBOKEEN.EXE runs `ck1patch ckrr.pat`.
        let bundled = ckpatch::bundled("keen1").unwrap().1;
        assert_eq!(
            compose(&[("ROBOKEEN.EXE", b"MZ"), ("ckrr.pat", pat)]).as_deref(),
            Some(bundled)
        );
        // The mod's own patcher stays, renamed ones count; no patch, no patcher.
        assert_eq!(
            compose(&[("ckrr.pat", pat), ("CK1PATCH.EXE", b"own")]).as_deref(),
            Some(b"own".as_slice())
        );
        let renamed = [b"MZ".as_slice(), &[0; 0x1E], b"Usage: CK1PATCH {patchfile}"].concat();
        assert_eq!(
            compose(&[("ckrr.pat", pat), ("NORPER.EXE", &renamed)]),
            None
        );
        assert_eq!(compose(&[("ROBOKEEN.EXE", b"MZ")]), None);

        // Its values over a byte, as CKPatch 0.9 wrote them; other bytes,
        // like a CP437 comment, stay. The mod's own patcher reads them as is.
        let old: &[u8] = b"%ext ck1\n%patch $81D6 $1000 # \xB0\xB1\n%end\n";
        let adapted = |files: &[(&str, &[u8])]| {
            compose(files);
            fs::read(paths.composed("p").join("ckrr.pat")).unwrap()
        };
        assert_eq!(
            adapted(&[("ckrr.pat", old)]),
            b"%ext ck1\n%patch $81D6 $00 # \xB0\xB1\n%end\n"
        );
        assert_eq!(adapted(&[("ckrr.pat", old), ("CK1PATCH.EXE", b"own")]), old);
    }

    #[test]
    fn composes_mod_over_base_case_insensitively_and_reuses_result() {
        let tmp = tempfile::tempdir().unwrap();
        let (paths, db) = setup(tmp.path());
        let base = tmp.path().join("base");
        let modf = tmp.path().join("mod");
        write_folder(&base, &[("KEEN1.EXE", b"exe"), ("LEVEL01.CK1", b"old")]);
        write_folder(
            &modf,
            &[
                ("level01.ck1", b"new"),
                ("sub/X.TXT", b"x"),
                ("EXTRAS.rar", b"big"),
            ],
        );

        let episode = ModLayer {
            save_dirs: Vec::new(),
            files: modf.clone(),
            base: None,
            recipe: Recipe::Episode,
        };
        let dir = ensure(
            &paths,
            &db,
            "p",
            Some(base.as_path()),
            Some(&episode),
            keen1(),
            None,
            false,
            None,
            None,
        )
        .unwrap()
        .dir;
        assert_eq!(dir, paths.composed("p"));
        let mut names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["KEEN1.EXE", "level01.ck1", "sub"]);
        assert_eq!(fs::read(dir.join("level01.ck1")).unwrap(), b"new");
        assert!(dir.join("sub/X.TXT").is_file());

        // Unchanged inputs: the directory is reused as is.
        fs::write(dir.join("MARK"), b"").unwrap();
        let again = ensure(
            &paths,
            &db,
            "p",
            Some(base.as_path()),
            Some(&episode),
            keen1(),
            None,
            false,
            None,
            None,
        )
        .unwrap();
        assert!(dir.join("MARK").exists());
        assert!(!again.changed);

        // A different recipe or changed file rebuilds it.
        let batch = ModLayer {
            save_dirs: Vec::new(),
            files: modf.clone(),
            base: None,
            recipe: Recipe::Batch {
                file: "GO.BAT".into(),
            },
        };
        let rebuilt = ensure(
            &paths,
            &db,
            "p",
            Some(base.as_path()),
            Some(&batch),
            keen1(),
            None,
            false,
            None,
            None,
        )
        .unwrap();
        assert!(!dir.join("MARK").exists());
        assert!(rebuilt.changed);
        fs::write(modf.join("NEW.CK1"), b"n").unwrap();
        ensure(
            &paths,
            &db,
            "p",
            Some(base.as_path()),
            Some(&batch),
            keen1(),
            None,
            false,
            None,
            None,
        )
        .unwrap();
        assert!(dir.join("NEW.CK1").exists());
        assert!(!paths.cache.join("composed/p.tmp").exists());
    }

    /// A Keen 1-3 level: its unpacked size, a run of 4 words, a word, then
    /// `junk` bytes after the end.
    fn level(junk: usize) -> Vec<u8> {
        let mut out = 10u32.to_le_bytes().to_vec();
        out.extend([0xFE, 0xFE, 4, 0, 7, 0, 9, 0]);
        out.resize(out.len() + junk, 0x90);
        out
    }

    #[test]
    fn levels_of_64_kb_and_more_lose_what_follows_their_data() {
        let tmp = tempfile::tempdir().unwrap();
        let (paths, db) = setup(tmp.path());
        let base = tmp.path().join("base");
        let modf = tmp.path().join("mod");
        write_folder(&base, &[("KEEN1.EXE", b"exe")]);
        // As Keen 0's April Fools edition: the game reads levels of 64 KB
        // and more past their memory and damages DOS's.
        let big = level(0x10000 - 12);
        let small = level(0xFFFF - 12);
        // Ends before its unpacked size: left as it is.
        let short = [&0x30000u32.to_le_bytes()[..], &[1; 0x10000]].concat();
        write_folder(
            &modf,
            &[
                ("level80.ck1", &big),
                ("LEVEL16.CK1", &small),
                ("LEVEL02.CK1", &short),
                ("sub/LEVEL01.CK3", &big),
                ("BIG.DAT", &big),
            ],
        );
        let layer = ModLayer {
            save_dirs: Vec::new(),
            files: modf.clone(),
            base: None,
            recipe: Recipe::Episode,
        };
        let dir = ensure(
            &paths,
            &db,
            "p",
            Some(base.as_path()),
            Some(&layer),
            keen1(),
            None,
            false,
            None,
            None,
        )
        .unwrap()
        .dir;

        assert_eq!(fs::read(dir.join("level80.ck1")).unwrap(), level(0));
        assert_eq!(fs::read(dir.join("sub/LEVEL01.CK3")).unwrap(), level(0));
        assert_eq!(fs::read(dir.join("LEVEL16.CK1")).unwrap(), small);
        assert_eq!(fs::read(dir.join("LEVEL02.CK1")).unwrap(), short);
        assert_eq!(fs::read(dir.join("BIG.DAT")).unwrap(), big);
        // The mod's own files stay as they came.
        assert_eq!(fs::read(modf.join("level80.ck1")).unwrap(), big);
    }

    #[test]
    fn composes_a_mod_over_the_mod_it_extends() {
        let tmp = tempfile::tempdir().unwrap();
        let (paths, db) = setup(tmp.path());
        let base = tmp.path().join("base");
        let lego = tmp.path().join("lego");
        let levels = tmp.path().join("levels");
        write_folder(&base, &[("KEEN1.EXE", b"exe"), ("LEVEL04.CK1", b"game")]);
        // As Lego Keen and Lego Levels spell them.
        write_folder(
            &lego,
            &[
                ("Level04.ck1", b"lego"),
                ("lego.pat", b"keen"),
                ("LEVEL05.CK1", b"5"),
                ("SAVED6.CK1", b"for other levels"),
            ],
        );
        write_folder(&levels, &[("LEVEL04.CK1", b"pack"), ("lego.pat", b"pack")]);
        let layer = ModLayer {
            save_dirs: Vec::new(),
            files: levels.clone(),
            base: Some(lego.clone()),
            recipe: Recipe::Episode,
        };
        let dir = ensure(
            &paths,
            &db,
            "p",
            Some(base.as_path()),
            Some(&layer),
            keen1(),
            None,
            false,
            None,
            None,
        )
        .unwrap()
        .dir;
        let mut names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["KEEN1.EXE", "LEVEL04.CK1", "LEVEL05.CK1", "lego.pat"]
        );
        assert_eq!(fs::read(dir.join("LEVEL04.CK1")).unwrap(), b"pack");
        assert_eq!(fs::read(dir.join("lego.pat")).unwrap(), b"pack");

        // A changed file of the mod below rebuilds it.
        fs::write(dir.join("MARK"), b"").unwrap();
        fs::write(lego.join("LEVEL06.CK1"), b"6").unwrap();
        ensure(
            &paths,
            &db,
            "p",
            Some(base.as_path()),
            Some(&layer),
            keen1(),
            None,
            false,
            None,
            None,
        )
        .unwrap();
        assert!(!dir.join("MARK").exists());
        assert!(dir.join("LEVEL06.CK1").exists());
    }

    #[test]
    fn space_keeps_the_hash() {
        let inputs = BTreeMap::new();
        let recipe = Recipe::Episode;
        // As it was before the key could be chosen.
        let mut before = Sha256::new();
        before.update(b"composed v9\n");
        before.update(serde_json::to_string(&recipe).unwrap());
        before.update(b"\none-button firing v3");
        assert_eq!(
            composition_hash(
                &inputs,
                &recipe,
                Some(firing::SPACE),
                false,
                None,
                None,
                false,
                false
            ),
            hex(&before.finalize())
        );
    }

    #[test]
    fn other_key_changes_the_hash() {
        let inputs = BTreeMap::new();
        let hash = |firing| {
            composition_hash(
                &inputs,
                &Recipe::Episode,
                firing,
                false,
                None,
                None,
                false,
                false,
            )
        };
        assert_ne!(hash(Some(0x1E)), hash(Some(firing::SPACE)));
        assert_ne!(hash(Some(0x1E)), hash(Some(0x1F)));
        assert_ne!(hash(None), hash(Some(firing::SPACE)));
    }

    /// Keen 1's graphics files, both compressed as in every release: "ABABABA".
    fn compressed_graphics_files() -> [(&'static str, Vec<u8>); 3] {
        let mut head = vec![0u8; 48];
        head[8..12].copy_from_slice(&48u32.to_le_bytes());
        head[46] = 3;
        let lzw = [
            &7u32.to_le_bytes()[..],
            &[12, 0, 0x20, 0x90, 0xA0, 0x50, 0x48, 0x08],
        ]
        .concat();
        [
            ("EGAHEAD.CK1", head),
            ("EGALATCH.CK1", lzw.clone()),
            ("EGASPRIT.CK1", lzw),
        ]
    }

    #[test]
    fn keen1_gets_its_graphics_unpacked() {
        let tmp = tempfile::tempdir().unwrap();
        let (paths, db) = setup(tmp.path());
        let base = tmp.path().join("base");
        let graphics = compressed_graphics_files();
        let files: Vec<(&str, &[u8])> = graphics.iter().map(|(n, d)| (*n, d.as_slice())).collect();
        write_folder(&base, &[files.as_slice(), &[("KEEN1.EXE", b"MZ")]].concat());
        assert!(
            compressed_graphics(keen1(), &Recipe::Episode, &[&base])
                .unwrap()
                .is_some()
        );
        let compose = |mod_layer: Option<&ModLayer>| {
            ensure(
                &paths,
                &db,
                "p",
                Some(base.as_path()),
                mod_layer,
                keen1(),
                None,
                false,
                None,
                None,
            )
            .unwrap()
            .dir
        };
        let dir = compose(None);
        assert_eq!(fs::read(dir.join("EGALATCH.CK1")).unwrap(), b"ABABABA");
        assert_eq!(fs::read(dir.join("EGASPRIT.CK1")).unwrap(), b"ABABABA");
        assert!(!vorticons::is_compressed(
            &fs::read(dir.join("EGAHEAD.CK1")).unwrap()
        ));
        // The game's own files stay as they are.
        assert_eq!(fs::read(base.join("EGALATCH.CK1")).unwrap(), graphics[1].1);

        // A mod's own uncompressed graphics are left alone, and so is what
        // doesn't unpack.
        let modf = tmp.path().join("mod");
        let layer = ModLayer {
            save_dirs: Vec::new(),
            files: modf.clone(),
            base: None,
            recipe: Recipe::Episode,
        };
        let mut head = graphics[0].1.clone();
        head[46] = 0;
        write_folder(&modf, &[("EGAHEAD.CK1", &head), ("EGALATCH.CK1", b"raw")]);
        let dir = compose(Some(&layer));
        assert_eq!(fs::read(dir.join("EGALATCH.CK1")).unwrap(), b"raw");
        assert_eq!(fs::read(dir.join("EGASPRIT.CK1")).unwrap(), graphics[2].1);
        fs::remove_dir_all(&modf).unwrap();
        write_folder(&modf, &[("EGALATCH.CK1", b"not LZW")]);
        let dir = compose(Some(&layer));
        assert_eq!(fs::read(dir.join("EGALATCH.CK1")).unwrap(), b"not LZW");
        assert_eq!(fs::read(dir.join("EGAHEAD.CK1")).unwrap(), graphics[0].1);
    }
}
