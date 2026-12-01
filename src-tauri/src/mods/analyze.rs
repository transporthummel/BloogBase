//! What a folder or archive holds: game, recipes, files to install, the
//! mod it belongs over, and what it would replace or miss.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Serialize;
use specta::Type;

use crate::catalog::{self, Game};
use crate::ckpatch;
use crate::detect::{detect, modified_data, sha256_hex};
use crate::error::{Error, Result};
use crate::readme;
use crate::recipe::{self, Recipe, has_ext, patcher_game};
use crate::source::{Source, split_dir};

use super::metadata::guess_metadata;
use super::{BaseCandidate, BaseMod, ModInfo, RecipeOption};

/// The mod inside a source.
pub(super) struct Analysis {
    /// Directory of the mod inside the source, `""` for the root.
    pub(super) root: String,
    /// Files to install, relative to the source.
    pub(super) files: Vec<String>,
    /// More places for some of them: source path → path in the mod.
    pub(super) copies: Vec<(String, String)>,
    pub(super) info: ModInfo,
}

/// `game_hint` is used when neither the files nor the archive name tell.
pub fn inspect(path: &Path, game_hint: Option<&str>) -> Result<ModInfo> {
    Ok(analyze(&Source::open(path)?, path, game_hint)?.info)
}

/// The mod a way to start a mod lacks `missing_files` of, among `candidates`:
/// an index entry that says it provides them all, with the installed mod
/// tied to it (see [`crate::mod_index::link_installed`]), else an installed
/// one that has them, which may just bring the files along.
pub fn needed_mod(missing_files: &[String], candidates: &[BaseCandidate]) -> Option<BaseMod> {
    if missing_files.is_empty() {
        return None;
    }
    let has_all = |names: &[String]| {
        missing_files
            .iter()
            .all(|m| names.iter().any(|n| n.eq_ignore_ascii_case(m)))
    };
    let installed = |dir: &Path| -> Vec<String> {
        fs::read_dir(dir)
            .map(|d| {
                d.filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().into_owned()))
                    .collect()
            })
            .unwrap_or_default()
    };
    candidates
        .iter()
        .find(|c| has_all(&c.provides))
        .or_else(|| {
            candidates
                .iter()
                .find(|c| c.files.as_deref().is_some_and(|d| has_all(&installed(d))))
        })
        .map(BaseCandidate::base)
}

/// The mod levels alone are for when nothing tells by its files: the one of
/// `candidates` named as `made_for` says, punctuation and case aside
/// (Community Smile Levelpack's `episode_smile` for Episode Smile).
pub fn named_mod(made_for: &str, candidates: &[BaseCandidate]) -> Option<BaseMod> {
    let key = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let wanted = key(made_for);
    candidates
        .iter()
        .find(|c| !wanted.is_empty() && key(&c.name) == wanted)
        .map(BaseCandidate::base)
}

impl BaseCandidate {
    fn base(&self) -> BaseMod {
        BaseMod {
            name: self.name.clone(),
            mod_id: self.mod_id.clone(),
            index_id: self.index_id.clone(),
            standalone: self.standalone,
        }
    }
}

/// What a folder or ZIP dropped on the window holds.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Dropped {
    Games,
    Mod {
        info: Box<ModInfo>,
    },
    /// A folder BloogBase exported a game or mod to.
    Export {
        summary: Box<crate::export::ExportSummary>,
    },
    Nothing,
}

/// Tells games from a mod. Game detection goes by file names, and many mods
/// ship the game's files, often with their own executable. So whatever starts
/// through a patch or a batch file is a mod, even where a game is detected,
/// and so is a game whose levels or graphics aren't those of any release:
/// players copy a mod's files into their game's folder.
pub fn classify(path: &Path) -> Result<Dropped> {
    let source = Source::open(path)?;
    let mut game = false;
    for d in detect(&source)? {
        if !modified_data(&source, &d)? {
            game = true;
            break;
        }
    }
    let analysis = match analyze(&source, path, None) {
        Ok(a) => Some(a.info),
        Err(Error::NoModFound) => None,
        Err(e) => return Err(e),
    };
    Ok(decide(game, analysis))
}

pub(super) fn decide(game: bool, info: Option<ModInfo>) -> Dropped {
    let started_by_mod = info.as_ref().is_some_and(|i| {
        i.recipes
            .first()
            .is_some_and(|o| matches!(o.recipe, Recipe::Patch { .. } | Recipe::Batch { .. }))
    });
    match info {
        _ if game && !started_by_mod => Dropped::Games,
        Some(info) => Dropped::Mod {
            info: Box::new(info),
        },
        None => Dropped::Nothing,
    }
}

pub(super) fn analyze(source: &Source, path: &Path, game_hint: Option<&str>) -> Result<Analysis> {
    analyze_in(source, path, game_hint, None)
}

/// Like [`analyze`], from `root`, the folder of the source an index entry
/// names (`""` for its own root), instead of the one found.
pub(super) fn analyze_in(
    source: &Source,
    path: &Path,
    game_hint: Option<&str>,
    root: Option<&str>,
) -> Result<Analysis> {
    let fixed = root;
    let files: Vec<String> = source
        .files()?
        .into_iter()
        .filter(|f| !is_junk(split_dir(f).1))
        .collect();
    let patchers = find_patchers(source, &files);
    // A source mod has nothing of the game's (Foray in the Forest: its own
    // executables, its data as *.CKS); where the index or the KeenWiki page
    // says which game it's for, its programs mark the root.
    let root = match fixed {
        Some(r) => folder_of(&files, r)
            .ok_or_else(|| Error::UnexpectedContent(format!("folder {r} is missing")))?,
        None => find_root(&files, |f| patchers.contains_key(f))
            .or_else(|| game_hint.and_then(|_| program_root(&files)))
            .ok_or(Error::NoModFound)?,
    };
    let in_root = |f: &&String| root.is_empty() || f.starts_with(&format!("{root}/"));
    let mut files: Vec<String> = files.iter().filter(in_root).cloned().collect();
    // Bare names in the mod root, where recipes have to live.
    let names: Vec<String> = files
        .iter()
        .filter(|f| split_dir(f).0 == root)
        .map(|f| split_dir(f).1.to_string())
        .collect();
    let rel = |name: &str| {
        if root.is_empty() {
            name.to_string()
        } else {
            format!("{root}/{name}")
        }
    };
    let read = |name: &str| {
        source
            .read(&rel(name))
            .ok()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    };

    let meta = guess_metadata(path, &root);
    let is_patcher = |name: &str| patchers.contains_key(rel(name).as_str());
    let by_patcher = names
        .iter()
        .find_map(|n| patchers.get(rel(n).as_str()).copied());
    let game = find_game(&names, &read, by_patcher, meta.episode.or(game_hint))
        .ok_or(Error::NoModFound)?;

    // With all of the game's files, the mod reads nothing of the copy below
    // it, so any version will do, and none where the shareware is free.
    let complete = game.all_in(&names);
    // Pristine game executables would hide the install's own version; a
    // complete mod keeps them, as it's played from its own files alone.
    if !complete {
        let pristine = pristine_executables(source, game, &names, &rel)?;
        files.retain(|f| !pristine.contains(f));
    }
    files.retain(|f| !is_game_settings(f, &root, game));

    // Without a patcher of its own, a patch file runs with BloogBase's.
    let bundled = ckpatch::needed(
        &game.id,
        names.iter().map(|n| (n.as_str(), read(n))),
        is_patcher,
    )
    .then(|| ckpatch::bundled(&game.id))
    .flatten()
    .map(|(name, _)| name.to_string());
    let with_bundled: Vec<String> = names.iter().cloned().chain(bundled.clone()).collect();
    let is_patcher = |name: &str| {
        is_patcher(name)
            || bundled
                .as_deref()
                .is_some_and(|b| b.eq_ignore_ascii_case(name))
    };
    let guess = recipe::guess(
        &with_bundled,
        read,
        &game.executables,
        is_patcher,
        &meta.name,
    );
    let mut recipes: Vec<RecipeOption> = guess
        .candidates
        .into_iter()
        .map(|c| {
            let game_versions = c
                .recipe
                .patch_file()
                .and_then(read)
                .map(|t| recipe::patch_versions(&t))
                .unwrap_or_default();
            // What the patch is made for comes along in the mod.
            let game_versions = if complete { Vec::new() } else { game_versions };
            RecipeOption {
                version_ids: version_ids(game, &game_versions),
                game_versions,
                missing_files: missing_files(
                    &c.recipe,
                    &files,
                    &root,
                    &with_bundled,
                    read,
                    is_patcher,
                ),
                base_mod: None,
                made_for: None,
                recipe: c.recipe,
                origin: c.origin,
            }
        })
        .collect();
    // Levels alone have nothing that loads the files they lack, but their
    // readme may say how the mod they go over starts: xky1rooms' "Then run
    // XkyKeen1.bat".
    if let [only] = recipes.as_mut_slice()
        && only.recipe == Recipe::Episode
        && only.origin.is_empty()
    {
        only.missing_files = readme_starts(source, &files, game);
    }

    Ok(Analysis {
        info: ModInfo {
            name: meta.name,
            authors: meta.authors,
            version: meta.version,
            released: meta.released,
            game_id: game.id.clone(),
            recipes,
            confident: guess.confident,
            file_count: files.len() as u32,
            save_count: files
                .iter()
                .filter(|f| {
                    let (dir, name) = split_dir(f);
                    dir == root && crate::saves::is_save(game, name)
                })
                .count() as u32,
            index_id: None,
            index_version: None,
            index_files: false,
            made_for: meta.made_for,
            bundled_game: None,
            complete,
            standalone: complete && crate::free_games::has_shareware(&game.id),
        },
        root,
        files,
        copies: Vec::new(),
    })
}

/// The patchers among `files`, by name or by the usage line of renamed
/// ones: path → the game they patch.
fn find_patchers<'a>(source: &Source, files: &'a [String]) -> BTreeMap<&'a str, &'static str> {
    files
        .iter()
        .filter_map(|f| {
            let name = split_dir(f).1;
            if !(has_ext(name, "EXE") || has_ext(name, "COM")) {
                return None;
            }
            let game = patcher_game(name).or_else(|| {
                let exe = source.read(f).ok()?;
                recipe::patcher_game_of(&exe)
            })?;
            Some((f.as_str(), game))
        })
        .collect()
}

/// The game's own executables among `names` in the mod root, unchanged
/// from a version the catalog knows, as paths (`rel`).
fn pristine_executables(
    source: &Source,
    game: &Game,
    names: &[String],
    rel: &impl Fn(&str) -> String,
) -> Result<Vec<String>> {
    let mut pristine = Vec::new();
    for name in names {
        if game
            .executables
            .iter()
            .any(|e| e.eq_ignore_ascii_case(name))
        {
            let hash = sha256_hex(&source.read(&rel(name))?);
            if game
                .versions
                .iter()
                .any(|v| v.files.values().any(|h| *h == hash))
            {
                pristine.push(rel(name));
            }
        }
    }
    Ok(pristine)
}

/// Keen 1-3's settings in the mod root: a mod's are its author's keys and
/// sound, which the game's own menus change, so the game starts with its
/// defaults instead.
fn is_game_settings(f: &str, root: &str, game: &Game) -> bool {
    let (dir, name) = split_dir(f);
    let settings = name
        .rsplit_once('.')
        .is_some_and(|(stem, _)| stem.eq_ignore_ascii_case("CTLPANEL"));
    dir == root && settings && episode_of_ext(name) == Some(game.id.as_str())
}

/// What the readmes of levels alone say starts the mod they go over, as
/// files they lack.
fn readme_starts(source: &Source, files: &[String], game: &Game) -> Vec<String> {
    let docs = readme::find(source).unwrap_or_default();
    named_starts(docs.iter().map(|d| d.text.as_str()), files, |name| {
        recipe::is_patcher(name)
            || game
                .executables
                .iter()
                .any(|e| e.eq_ignore_ascii_case(name))
    })
}

/// The folder `path` among `files`, as they spell it; `""` is the root.
fn folder_of(files: &[String], path: &str) -> Option<String> {
    if path.is_empty() {
        return Some(String::new());
    }
    files.iter().find_map(|f| {
        let dir = f.get(..path.len())?;
        (dir.eq_ignore_ascii_case(path) && f[path.len()..].starts_with('/'))
            .then(|| dir.to_string())
    })
}

/// Files the patch file `start` starts the mod with loads (`%patchfile`)
/// that the mod doesn't have, anywhere in its root (`files`, relative to the
/// source): a patch recipe's, or what its batch file passes to the patcher.
/// Only that one counts: others lying around may be leftovers (The
/// Electromagnet's `tileinfo.pat`).
fn missing_files(
    start: &Recipe,
    files: &[String],
    root: &str,
    names: &[String],
    read: impl Fn(&str) -> Option<String>,
    is_patcher: impl Fn(&str) -> bool,
) -> Vec<String> {
    let in_mod: Vec<String> = files
        .iter()
        .map(|f| {
            let inner = if root.is_empty() {
                f.as_str()
            } else {
                &f[root.len() + 1..]
            };
            inner.to_ascii_lowercase()
        })
        .collect();
    // A batch file's `ck1patch lego.pat` names the patcher without `.EXE`.
    let runs_patcher = |cmd: &str| {
        names.iter().any(|n| {
            let stem = n.rsplit_once('.').map_or(n.as_str(), |(s, _)| s);
            (n.eq_ignore_ascii_case(cmd) || stem.eq_ignore_ascii_case(cmd)) && is_patcher(n)
        })
    };
    let patches: Vec<String> = match start {
        Recipe::Patch { patch, .. } => vec![patch.clone()],
        Recipe::Batch { file } => read(file)
            .map(|t| recipe::batch_commands(&t))
            .unwrap_or_default()
            .into_iter()
            .filter(|cmd| cmd.len() > 1 && runs_patcher(&cmd[0]))
            .map(|cmd| cmd[1].clone())
            .collect(),
        Recipe::Program { .. } | Recipe::Episode => Vec::new(),
    };
    let mut missing: Vec<String> = Vec::new();
    for patch in &patches {
        for file in read(patch)
            .map(|t| recipe::patch_files(&t))
            .unwrap_or_default()
        {
            let path = file.replace('\\', "/").to_ascii_lowercase();
            if !in_mod.contains(&path) && !missing.iter().any(|m| m.eq_ignore_ascii_case(&file)) {
                missing.push(file);
            }
        }
    }
    missing
}

/// Batch files and programs the documents `docs` name that the mod (`files`)
/// lacks, other than the `common` ones every copy of the game brings.
fn named_starts<'a>(
    docs: impl Iterator<Item = &'a str>,
    files: &[String],
    common: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut named: Vec<String> = Vec::new();
    for word in
        docs.flat_map(|t| t.split(|c: char| !(c.is_ascii_alphanumeric() || "_-.".contains(c))))
    {
        let word = word.trim_end_matches('.');
        // DOS names; `.COM` would also catch web addresses.
        let start = word
            .rsplit_once('.')
            .is_some_and(|(stem, _)| (1..=8).contains(&stem.len()) && !stem.contains('.'))
            && (has_ext(word, "BAT") || has_ext(word, "EXE"));
        if start
            && !common(word)
            && !files
                .iter()
                .any(|f| split_dir(f).1.eq_ignore_ascii_case(word))
            && !named.iter().any(|n| n.eq_ignore_ascii_case(word))
        {
            named.push(word.to_string());
        }
    }
    named
}

fn is_junk(name: &str) -> bool {
    name.starts_with("._")
        || ["THUMBS.DB", ".DS_STORE", "DESKTOP.INI"]
            .iter()
            .any(|j| j.eq_ignore_ascii_case(name))
}

/// Whether a file name says "Commander Keen data": episode data, patches,
/// patchers, episode executables.
pub(super) fn is_keen_file(name: &str) -> bool {
    episode_of_ext(name).is_some()
        || has_ext(name, "PAT")
        || patcher_game(name).is_some()
        || catalog::games()
            .iter()
            .any(|g| g.executables.iter().any(|e| e.eq_ignore_ascii_case(name)))
}

fn episode_of_ext(name: &str) -> Option<&'static str> {
    let (_, ext) = name.rsplit_once('.')?;
    Some(match ext.to_ascii_uppercase().as_str() {
        "CK1" => "keen1",
        "CK2" => "keen2",
        "CK3" => "keen3",
        "CK4" => "keen4",
        "CK5" => "keen5",
        "CK6" => "keen6",
        "KDR" => "kdreams",
        _ => return None,
    })
}

/// The directory with the most Keen files directly inside it; the shallowest
/// one on a tie. Mods are often zipped with a folder around them. Folders the
/// mod can start from (a patcher, a patch or a game executable) come first:
/// Keen Rescue keeps more levels in `levels/` than files next to its patcher.
/// `is_patcher` takes a path and also knows renamed patchers.
pub(super) fn find_root(files: &[String], is_patcher: impl Fn(&str) -> bool) -> Option<String> {
    let mut score: BTreeMap<&str, (bool, usize)> = BTreeMap::new();
    for f in files {
        let (dir, name) = split_dir(f);
        if is_keen_file(name) || is_patcher(f) {
            let s = score.entry(dir).or_default();
            s.0 |= episode_of_ext(name).is_none();
            s.1 += 1;
        }
    }
    score
        .into_iter()
        .max_by(|a, b| {
            a.1.cmp(&b.1)
                .then_with(|| depth(b.0).cmp(&depth(a.0)))
                .then_with(|| b.0.cmp(a.0))
        })
        .map(|(dir, _)| dir.to_string())
}

/// The shallowest directory with a DOS program in it, for mods without any
/// file `find_root` knows.
fn program_root(files: &[String]) -> Option<String> {
    files
        .iter()
        .map(|f| split_dir(f))
        .filter(|(_, name)| has_ext(name, "EXE") || has_ext(name, "COM"))
        .map(|(dir, _)| dir)
        .min_by(|a, b| depth(a).cmp(&depth(b)).then_with(|| a.cmp(b)))
        .map(str::to_string)
}

fn depth(dir: &str) -> usize {
    if dir.is_empty() {
        0
    } else {
        dir.matches('/').count() + 1
    }
}

/// The target episode: the patcher says it best, then a patch file's `%ext`,
/// then the data files, then the archive name.
fn find_game(
    names: &[String],
    read: &impl Fn(&str) -> Option<String>,
    by_patcher: Option<&'static str>,
    hint: Option<&str>,
) -> Option<&'static Game> {
    let by_ext = || {
        names
            .iter()
            .filter_map(|n| {
                let text = read(n)?;
                (has_ext(n, "PAT") || recipe::is_patch_text(n, &text)).then_some(text)
            })
            .filter_map(|t| recipe::patch_ext(&t))
            .find_map(|ext| episode_of_ext(&format!("x.{ext}")))
    };
    let by_data = || {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for n in names {
            if let Some(g) = episode_of_ext(n) {
                *counts.entry(g).or_default() += 1;
            }
        }
        counts.into_iter().max_by_key(|(_, c)| *c).map(|(g, _)| g)
    };
    let by_exe = || {
        catalog::games()
            .iter()
            .find(|g| {
                g.executables
                    .iter()
                    .any(|e| names.iter().any(|n| n.eq_ignore_ascii_case(e)))
            })
            .map(|g| g.id.as_str())
    };
    let id = by_patcher
        .or_else(by_ext)
        .or_else(by_data)
        .or_else(by_exe)
        .or(hint)?;
    catalog::game(id)
}

/// Catalog versions of `game` matching patch file versions like `1.4`,
/// plus third-party builds of those.
pub(super) fn version_ids(game: &Game, versions: &[String]) -> Vec<String> {
    let originals: Vec<&str> = game
        .versions
        .iter()
        .filter(|v| {
            v.patch_version
                .as_ref()
                .is_some_and(|p| versions.contains(p))
        })
        .map(|v| v.id.as_str())
        .collect();
    game.versions
        .iter()
        .filter(|v| originals.contains(&v.original.as_deref().unwrap_or(&v.id)))
        .map(|v| v.id.clone())
        .collect()
}
