//! One mod of the index, as written in `index/mods/<id>.yaml` and published
//! in `index.json` (PLAN.md §10.1), and the checks every entry has to pass.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// Catalog game id, e.g. `keen4`.
    pub game: String,
    /// Catalog version ids the mod is known to work with; empty: any.
    #[serde(default)]
    pub requires: Vec<String>,
    pub authors: Vec<String>,
    /// Author name → their page, e.g. their KeenWiki user page.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub author_links: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// `YYYY-MM-DD`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated: Option<String>,
    /// When the entry joined the index, `YYYY-MM-DD`; drives "New" badges.
    pub added: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    /// How far along the mod is, as its KeenWiki page says; left out when
    /// it's complete.
    #[serde(default, skip_serializing_if = "Status::is_complete")]
    pub status: Status,
    /// In English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Language code (one of [`LANGUAGES`]) → the texts in that language.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub translations: BTreeMap<String, Translation>,
    #[serde(default)]
    pub links: Links,
    /// Newest first; the app installs the first one.
    pub downloads: Vec<Download>,
    pub recipe: Recipe,
    /// Catalog version id → recipe used instead of `recipe` on it, for mods
    /// that start differently per game version.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub version_recipes: BTreeMap<String, Recipe>,
    /// Folders in the mod's root whose files the readme says to copy into
    /// the root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copy_to_root: Vec<String>,
    /// The entry this mod is played over, e.g. a level pack for a mod: its
    /// files go below this one's, and the recipe may run them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    /// Files of this mod that mods copied over it lack, e.g. its start batch:
    /// the app finds the mod they need by them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provides: Vec<String>,
    /// The program whose title screen is the cover, where the recipe runs
    /// a menu starting several (Foray in the Forest's `FITF-X.EXE`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// Ships its whole game and plays from its own files alone, without a
    /// copy of `game`: a source mod, or a mod with an executable and all of
    /// the game's files (decided 2026-11-14). Apps before 1.2.0 ignore it
    /// and play it on that game.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub standalone: bool,
    /// With `standalone`: still plays from its own files alone, on any
    /// version, but only for players who own `game`. Never written by hand:
    /// the build sets it on standalone mods of games without free
    /// shareware ([`set_requires_game`]), for apps before 1.3.0, which
    /// read it; newer apps decide it themselves (decided 2026-11-14).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub requires_game: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub featured: bool,
    /// For mods that generate their levels at every start: how to keep
    /// such a set as a world and play it again. Older apps ignore it and
    /// play `recipe`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worlds: Option<Worlds>,
    /// The folder of the archive the mod is installed from, `""` for the
    /// archive's own root; left out, the app finds it. For mods whose start
    /// lies above the folders the game runs in (Revival of Bliss's
    /// launcher).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    /// Folders right in the mod's root the game keeps its saves and
    /// settings in, besides the root: a launcher starts each part of the
    /// mod inside its own folder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub save_dirs: Vec<SaveDir>,
    /// The cover is the title screen of a folder of the mod, with its
    /// patch, where the root only holds a launcher. Not a form of `cover`:
    /// apps before 1.4.0 read that as a string and would drop the entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_from: Option<CoverFrom>,
    /// Ways to play the mod the player chooses from, e.g. difficulty
    /// levels or a second part. Older apps ignore it and install what they
    /// find, with `recipe`, which stays the default variant's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Variant>,
    /// Oldest app version that can install this entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_app_version: Option<String>,
    /// For maintainers, e.g. why the entry links somewhere unusual.
    #[serde(default, skip_serializing)]
    pub license_note: Option<String>,
}

/// A folder the game keeps saves and settings in (`saveDirs`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SaveDir {
    /// Right in the mod's root, e.g. `KEEN`.
    pub dir: String,
    /// What the Saves tab calls it, in English.
    pub name: String,
    /// Installs from before the entry named its `root` kept this folder's
    /// files as their root: their saves move here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub old_root: bool,
    /// Language code → the name in that language.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub translations: BTreeMap<String, SaveDirTranslation>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SaveDirTranslation {
    pub name: String,
}

/// Where the cover comes from (`coverFrom`): the title screen of `dir`, a
/// folder right in the mod's root, played with `patch`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CoverFrom {
    pub dir: String,
    pub patch: String,
}

/// One way to play a mod (`variants`): a folder of its archive, or of a
/// further archive of the same version (`archive`), with what's started.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Variant {
    /// Stable: the app keeps saves and backups by it.
    pub id: String,
    /// Preselected and played until the player picks another; exactly one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub default: bool,
    /// In English.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Language code → the texts in that language; `de` is required.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub translations: BTreeMap<String, VariantTranslation>,
    /// A key of the newest download's `parts`; left out: the main archive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive: Option<String>,
    /// The folder of its archive, `""` for the archive's root; left out:
    /// the entry's `root` for the main archive, else the folder holding the
    /// recipe's files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    /// In place of the entry's `recipe` and `versionRecipes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<Recipe>,
    /// In place of the entry's `copyToRoot`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_to_root: Option<Vec<String>>,
    /// Name in the game → the file of the root it's a copy of, as a setup
    /// batch renames them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,
    /// In place of the entry's `cover`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// As a download's, over the variant's root as installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<Fingerprint>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VariantTranslation {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A further archive of a download's version (`parts`), downloaded with it.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub url: String,
    pub sha256: String,
    /// Bytes.
    pub size: u64,
}

/// The languages of the app besides English, which entries are written in.
pub const LANGUAGES: &[&str] = &["de"];

/// An entry's texts in another language.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Translation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// A new adventure: levels and usually graphics, sounds, story.
    Episode,
    /// New levels for the original game.
    Levelpack,
    /// Changes the game into something else entirely.
    Conversion,
}

/// The "Status" of a mod's KeenWiki page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    #[default]
    Complete,
    Alpha,
    Beta,
    /// Never finished, and no longer worked on.
    Abandoned,
}

impl Status {
    pub fn is_complete(&self) -> bool {
        *self == Status::Complete
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Links {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keenwiki: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pckf: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keenmodding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Download {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub url: String,
    pub sha256: String,
    /// Bytes.
    pub size: u64,
    /// How this download starts, when it's an older one that starts unlike
    /// the newest (`recipe`); only for standalone mods.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<Recipe>,
    /// File name → SHA-256 of the programs it runs (its recipe's files and
    /// the cover), by which the app knows the mod in a player's own folder;
    /// every download of a source mod lists them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub programs: BTreeMap<String, String>,
    /// The files right in the mod's root that make this version and one
    /// SHA-256 over them, by which the app knows the mod in a player's own
    /// folder or ZIP and among mods installed by hand. Every download has
    /// one; `pnpm index:add` fills it in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<Fingerprint>,
    /// Key → further archives of this version, which `variants` are
    /// installed from; only on the newest download.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, Part>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Fingerprint {
    pub sha256: String,
    pub files: Vec<String>,
}

/// How the app starts the mod; same shape as the app's `Recipe`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Recipe {
    Patch {
        patcher: String,
        patch: String,
        #[serde(default)]
        args: Vec<String>,
    },
    Program {
        program: String,
        #[serde(default)]
        args: Vec<String>,
    },
    Batch {
        file: String,
    },
    Episode,
}

/// How a mod that generates its levels keeps them (PLAN.md §9.6).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Worlds {
    /// Generates a new world and plays it; the seed and options are
    /// appended to its command.
    pub new: Recipe,
    /// Plays the world kept in the profile, without generating anew.
    pub play: Recipe,
    /// What a world is made of, as the generator writes it: DOS names or
    /// patterns with `*` and `?`.
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<Seed>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<WorldOption>,
}

/// The generator's seed.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Seed {
    /// The argument before the number, e.g. `/SEED`.
    pub arg: String,
    /// The largest seed a player may enter.
    pub max: u32,
    /// Where the generator notes the seed it used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<SeedRead>,
}

/// The seed as the number right after `after` in `file`, one of the
/// world's files.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeedRead {
    pub file: String,
    pub after: String,
}

/// An option of the generator offered in "Start new world".
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorldOption {
    pub id: String,
    pub arg: String,
    #[serde(rename = "type")]
    pub kind: OptionKind,
    /// For numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<u32>,
    /// Language code (`en` and [`LANGUAGES`]) → label.
    pub label: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OptionKind {
    /// Passed as `arg` when on.
    Flag,
    /// Passed as `arg n`.
    Number,
}

impl Worlds {
    /// Whether `name` is one of the world's files.
    pub fn holds(&self, name: &str) -> bool {
        self.files.iter().any(|p| glob_match(p, name))
    }
}

/// DOS-style match, ignoring case: `*` any run, `?` one character.
pub fn glob_match(pattern: &str, name: &str) -> bool {
    fn go(p: &[u8], n: &[u8]) -> bool {
        match (p.first(), n.first()) {
            (None, None) => true,
            (Some(b'*'), _) => go(&p[1..], n) || (!n.is_empty() && go(p, &n[1..])),
            (Some(b'?'), Some(_)) => go(&p[1..], &n[1..]),
            (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => go(&p[1..], &n[1..]),
            _ => false,
        }
    }
    go(pattern.as_bytes(), name.as_bytes())
}

impl Entry {
    /// `recipe` and the ones for particular game versions.
    pub fn recipes(&self) -> impl Iterator<Item = &Recipe> {
        std::iter::once(&self.recipe).chain(self.version_recipes.values())
    }

    /// The recipes `download` starts with: its own, else the entry's.
    pub fn recipes_of<'a>(&'a self, download: &'a Download) -> Vec<&'a Recipe> {
        match &download.recipe {
            Some(r) => vec![r],
            None => self.recipes().collect(),
        }
    }

    /// The programs `download` lists in `programs`: its recipe's files and
    /// the cover.
    pub fn programs_of<'a>(&'a self, download: &'a Download) -> Vec<&'a str> {
        let mut out: Vec<&str> = Vec::new();
        let files = self
            .recipes_of(download)
            .into_iter()
            .flat_map(Recipe::files)
            .chain(self.cover.as_deref());
        for f in files {
            if !out.iter().any(|o| o.eq_ignore_ascii_case(f)) {
                out.push(f);
            }
        }
        out
    }
}

impl Recipe {
    /// Files the recipe runs, which have to be in the mod's folder.
    pub fn files(&self) -> Vec<&str> {
        match self {
            Recipe::Patch { patcher, patch, .. } => vec![patcher, patch],
            Recipe::Program { program, .. } => vec![program],
            Recipe::Batch { file } => vec![file],
            Recipe::Episode => vec![],
        }
    }
}

/// Game id → its catalog version ids, from the app's `games.json`.
pub type Catalog = BTreeMap<String, BTreeSet<String>>;

pub fn load_catalog(path: &Path) -> Result<Catalog, String> {
    #[derive(Deserialize)]
    struct File {
        games: Vec<Game>,
    }
    #[derive(Deserialize)]
    struct Game {
        id: String,
        versions: Vec<Version>,
    }
    #[derive(Deserialize)]
    struct Version {
        id: String,
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file: File = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(file
        .games
        .into_iter()
        .map(|g| (g.id, g.versions.into_iter().map(|v| v.id).collect()))
        .collect())
}

/// The games whose shareware the app offers for free (`setup` in the app's
/// `free-games.json`), so standalone mods of them need no copy.
pub fn load_shareware(path: &Path) -> Result<BTreeSet<String>, String> {
    #[derive(Deserialize)]
    struct File {
        games: Vec<Free>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Free {
        game_id: String,
        #[serde(default)]
        setup: bool,
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file: File = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(file
        .games
        .into_iter()
        .filter(|g| g.setup)
        .map(|g| g.game_id)
        .collect())
}

/// `requiresGame` for apps before 1.3.0: on standalone mods of games
/// without free shareware, as the app since decides it.
pub fn set_requires_game(entries: &mut [Entry], shareware: &BTreeSet<String>) {
    for e in entries {
        e.requires_game = e.standalone && !shareware.contains(&e.game);
    }
}

pub fn parse(yaml: &str) -> Result<Entry, String> {
    serde_yaml_ng::from_str(yaml).map_err(|e| e.to_string())
}

/// Everything wrong with an entry that can be told without downloading.
pub fn problems(entry: &Entry, file_stem: &str, catalog: &Catalog) -> Vec<String> {
    let mut out = Vec::new();
    let mut fail = |msg: String| out.push(msg);
    id_problems(entry, file_stem, &mut fail);
    game_problems(entry, catalog, &mut fail);
    text_problems(entry, &mut fail);
    link_problems(entry, &mut fail);
    downloads_problems(entry, &mut fail);
    file_problems(entry, &mut fail);
    extension_problems(entry, &mut fail);
    standalone_problems(entry, &mut fail);
    if let Some(w) = &entry.worlds {
        worlds_problems(w, &mut fail);
    }
    folder_problems(entry, &mut fail);
    variants_problems(entry, &mut fail);
    if entry.requires_game {
        fail(
            "requiresGame: the app decides it, by whether the game's shareware is free; take it out"
                .into(),
        );
    }
    for t in &entry.tags {
        if !is_slug(t) {
            fail(format!("tag `{t}` must be lower-case with dashes"));
        }
    }
    out
}

/// What's wrong with the entry's id and name.
fn id_problems(entry: &Entry, file_stem: &str, fail: &mut impl FnMut(String)) {
    if entry.id != file_stem {
        fail(format!("id `{}` must match the file name", entry.id));
    }
    if !is_slug(&entry.id) {
        fail("id must be lower-case letters, digits and single dashes".into());
    }
    if entry.name.trim().is_empty() {
        fail("name is empty".into());
    }
}

/// What's wrong with its game and the versions it names.
fn game_problems(entry: &Entry, catalog: &Catalog, fail: &mut impl FnMut(String)) {
    match catalog.get(&entry.game) {
        None => fail(format!("unknown game `{}`", entry.game)),
        Some(versions) => {
            for v in &entry.requires {
                if !versions.contains(v) {
                    fail(format!("`{v}` is not a version of {}", entry.game));
                }
            }
            for v in entry.version_recipes.keys() {
                if !versions.contains(v) {
                    fail(format!(
                        "versionRecipes: `{v}` is not a version of {}",
                        entry.game
                    ));
                } else if !entry.requires.is_empty() && !entry.requires.contains(v) {
                    fail(format!("versionRecipes: `{v}` is not in requires"));
                }
            }
        }
    }
}

/// What's wrong with its translations, authors, dates and `minAppVersion`.
fn text_problems(entry: &Entry, fail: &mut impl FnMut(String)) {
    for (lang, t) in &entry.translations {
        if !LANGUAGES.contains(&lang.as_str()) {
            fail(format!(
                "translations: `{lang}` is not one of {}",
                LANGUAGES.join(", ")
            ));
        }
        match &t.description {
            Some(d) if d.trim().is_empty() => {
                fail(format!("translations.{lang}.description is empty"))
            }
            Some(_) if entry.description.is_none() => fail(format!(
                "translations.{lang}.description translates a missing description"
            )),
            _ => {}
        }
    }
    if entry.authors.is_empty() || entry.authors.iter().any(|a| a.trim().is_empty()) {
        fail("authors must list at least one name".into());
    }
    for (name, url) in &entry.author_links {
        if !entry.authors.contains(name) {
            fail(format!("authorLinks: `{name}` is not one of the authors"));
        }
        if !url.starts_with("https://") {
            fail(format!("authorLinks: {url} must use https"));
        }
    }
    for (field, date) in [
        ("released", entry.released.as_deref()),
        ("updated", entry.updated.as_deref()),
        ("added", Some(entry.added.as_str())),
    ] {
        if let Some(d) = date
            && !is_date(d)
        {
            fail(format!("{field} `{d}` is not a YYYY-MM-DD date"));
        }
    }
    if let Some(v) = &entry.min_app_version
        && !is_version(v)
    {
        fail(format!("minAppVersion `{v}` is not like 1.2.3"));
    }
}

/// What the addresses of KeenWiki's pages start with.
pub const KEENWIKI_PAGES: &str = "https://keenwiki.shikadi.net/wiki/";

pub fn is_keenwiki_page(url: &str) -> bool {
    url.starts_with(KEENWIKI_PAGES)
}

/// What's wrong with its links.
fn link_problems(entry: &Entry, fail: &mut impl FnMut(String)) {
    if let Some(url) = &entry.links.keenwiki
        && !is_keenwiki_page(url)
    {
        fail(format!("links.keenwiki must be a {KEENWIKI_PAGES} page"));
    }
    for url in [
        &entry.links.pckf,
        &entry.links.keenmodding,
        &entry.links.homepage,
    ]
    .into_iter()
    .flatten()
    {
        if !url.starts_with("https://") {
            fail(format!("link {url} must use https"));
        }
    }
}

/// What's wrong with its downloads.
fn downloads_problems(entry: &Entry, fail: &mut impl FnMut(String)) {
    if entry.downloads.is_empty() {
        fail("downloads must list at least one file".into());
    }
    for d in &entry.downloads {
        if !(d.url.starts_with("https://") || d.url.starts_with("http://")) {
            fail(format!("download {} is not a web address", d.url));
        }
        if d.sha256.len() != 64 || !d.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            fail(format!("sha256 of {} must be 64 hex digits", d.url));
        }
        if d.size == 0 {
            fail(format!("size of {} is missing", d.url));
        }
        download_problems(entry, d, std::ptr::eq(d, &entry.downloads[0]), fail);
    }
}

/// What's wrong with the files and folders it names: the recipes', `provides`, `cover` and `copyToRoot`.
fn file_problems(entry: &Entry, fail: &mut impl FnMut(String)) {
    for file in entry.recipes().flat_map(Recipe::files) {
        if !is_plain_name(file) {
            fail(format!(
                "recipe file `{file}` must be a plain DOS file name"
            ));
        }
    }
    for file in &entry.provides {
        if !is_plain_name(file) {
            fail(format!("provides: `{file}` must be a plain DOS file name"));
        }
    }
    if let Some(file) = &entry.cover
        && !(is_plain_name(file) && is_program(file))
    {
        fail(format!("cover: `{file}` must be a plain name of a program"));
    }
    for folder in &entry.copy_to_root {
        if !is_plain_name(folder) || folder == "." || folder == ".." {
            fail(format!(
                "copyToRoot: `{folder}` must be a folder right in the mod's root"
            ));
        }
    }
}

/// What's wrong with the fields older apps can't do without (`versionRecipes`, `copyToRoot`, `extends`) and with `extends`.
fn extension_problems(entry: &Entry, fail: &mut impl FnMut(String)) {
    if (!entry.version_recipes.is_empty()
        || !entry.copy_to_root.is_empty()
        || entry.extends.is_some())
        && entry.min_app_version.is_none()
    {
        fail("versionRecipes, copyToRoot and extends need a minAppVersion".into());
    }
    if entry.extends.as_deref() == Some(entry.id.as_str()) {
        fail("extends names the entry itself".into());
    }
}

/// What's wrong with a standalone entry.
fn standalone_problems(entry: &Entry, fail: &mut impl FnMut(String)) {
    if !entry.standalone {
        return;
    }
    // A source mod runs a program of its own, known by `programs`; one
    // with all of Keen's files is known by its download.
    let listed = entry
        .downloads
        .iter()
        .filter(|d| !d.programs.is_empty())
        .count();
    if listed > 0 && listed < entry.downloads.len() {
        fail("standalone: every download lists its programs, or none does".into());
    }
    if listed > 0 && !matches!(entry.recipe, Recipe::Program { .. } | Recipe::Batch { .. }) {
        fail("standalone: a source mod's recipe runs a program or batch file of it".into());
    }
    if !entry.requires.is_empty() || !entry.version_recipes.is_empty() {
        fail("standalone: plays on no game version, so no requires or versionRecipes".into());
    }
    if entry.extends.is_some() {
        fail("standalone: can't extend another mod".into());
    }
}

/// What's wrong with an entry's `root`, `saveDirs` and `coverFrom`.
fn folder_problems(entry: &Entry, fail: &mut impl FnMut(String)) {
    let folder = |s: &str| is_plain_name(s) && s != "." && s != "..";
    if let Some(root) = &entry.root
        && !(root.is_empty() || root.split('/').all(folder))
    {
        fail(format!(
            "root: `{root}` must be \"\" or a folder of the archive, with `/`"
        ));
    }
    let mut dirs = BTreeSet::new();
    let mut names = BTreeSet::new();
    for d in &entry.save_dirs {
        if !folder(&d.dir) {
            fail(format!(
                "saveDirs: `{}` must be a folder right in the mod's root",
                d.dir
            ));
        }
        if !dirs.insert(d.dir.to_ascii_uppercase()) {
            fail(format!("saveDirs: `{}` comes twice", d.dir));
        }
        if d.name.trim().is_empty() {
            fail(format!("saveDirs.{}: name is empty", d.dir));
        } else if !names.insert(d.name.clone()) {
            fail(format!("saveDirs.{}: name `{}` comes twice", d.dir, d.name));
        }
        for (lang, t) in &d.translations {
            if !LANGUAGES.contains(&lang.as_str()) {
                fail(format!(
                    "saveDirs.{}: translations.{lang} is no language of the app",
                    d.dir
                ));
            }
            if t.name.trim().is_empty() {
                fail(format!(
                    "saveDirs.{}: translations.{lang}.name is empty",
                    d.dir
                ));
            }
        }
    }
    if entry.save_dirs.iter().filter(|d| d.old_root).count() > 1 {
        fail("saveDirs: only one folder can be the oldRoot".into());
    }
    if !entry.save_dirs.is_empty() && entry.worlds.is_some() {
        fail("saveDirs: a mod with worlds keeps its saves in its root".into());
    }
    if let Some(c) = &entry.cover_from {
        if !folder(&c.dir) {
            fail(format!(
                "coverFrom.dir: `{}` must be a folder right in the mod's root",
                c.dir
            ));
        }
        if !is_plain_name(&c.patch) {
            fail(format!(
                "coverFrom.patch: `{}` must be a plain DOS file name",
                c.patch
            ));
        }
        if entry.cover.is_some() {
            fail("coverFrom: the entry names its cover with `cover` already".into());
        }
    }
    if (entry.root.is_some() || !entry.save_dirs.is_empty() || entry.cover_from.is_some())
        && entry.min_app_version.is_none()
    {
        fail("root, saveDirs and coverFrom need a minAppVersion".into());
    }
}

/// What's wrong with an entry's `variants` and its downloads' `parts`.
fn variants_problems(entry: &Entry, fail: &mut impl FnMut(String)) {
    parts_problems(entry, fail);
    if entry.variants.is_empty() {
        return;
    }
    let parts = entry.downloads.first().map(|d| &d.parts);
    if entry.variants.len() < 2 {
        fail("variants: lists fewer than two".into());
    }
    if entry.variants.iter().filter(|v| v.default).count() != 1 {
        fail("variants: exactly one is the default".into());
    }
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for v in &entry.variants {
        let at = format!("variants.{}", v.id);
        if !is_slug(&v.id) {
            fail(format!(
                "{at}: id must be lower-case letters, digits and single dashes"
            ));
        }
        if !ids.insert(&v.id) {
            fail(format!("{at}: id comes twice"));
        }
        if v.name.trim().is_empty() {
            fail(format!("{at}: name is empty"));
        } else if !names.insert(&v.name) {
            fail(format!("{at}: name `{}` comes twice", v.name));
        }
        variant_text_problems(v, &at, fail);
        variant_file_problems(v, &at, parts, fail);
    }
    if entry.worlds.is_some() || entry.extends.is_some() {
        fail("variants: not together with worlds or extends".into());
    }
    if !entry.save_dirs.is_empty() || entry.cover_from.is_some() {
        fail("variants: not together with saveDirs or coverFrom".into());
    }
    if entry.downloads.iter().any(|d| d.recipe.is_some()) {
        fail("variants: downloads can't have recipes of their own".into());
    }
    // Older apps install with `recipe`: it has to be the default's.
    if let Some(d) = entry.variants.iter().find(|v| v.default)
        && d.recipe.is_some()
    {
        fail("variants: the default starts with the entry's `recipe`; leave its own out".into());
    }
}

/// What's wrong with the downloads' `parts`: only the newest download has
/// them, and a variant is installed from each.
fn parts_problems(entry: &Entry, fail: &mut impl FnMut(String)) {
    for (i, d) in entry.downloads.iter().enumerate() {
        if i > 0 && !d.parts.is_empty() {
            fail(format!("{}: only the newest download has parts", d.url));
        }
        for (key, p) in &d.parts {
            if !is_slug(key) {
                fail(format!("parts: key `{key}` must be a slug"));
            }
            if !p.url.starts_with("https://") && !p.url.starts_with("http://") {
                fail(format!("parts.{key}: {} is not a web address", p.url));
            }
            if !is_sha256(&p.sha256) {
                fail(format!("parts.{key}: sha256 must be 64 hex digits"));
            }
            if p.size == 0 {
                fail(format!("parts.{key}: size is missing"));
            }
            if i == 0
                && !entry
                    .variants
                    .iter()
                    .any(|v| v.archive.as_ref() == Some(key))
            {
                fail(format!("parts.{key}: no variant is installed from it"));
            }
        }
    }
}

/// What's wrong with a variant's description and translations; `at` names
/// it in the messages.
fn variant_text_problems(v: &Variant, at: &str, fail: &mut impl FnMut(String)) {
    if v.description.as_ref().is_some_and(|d| d.trim().is_empty()) {
        fail(format!("{at}: description is empty"));
    }
    for lang in LANGUAGES {
        if !v.translations.contains_key(*lang) {
            fail(format!("{at}: translations.{lang}.name is missing"));
        }
    }
    for (lang, t) in &v.translations {
        if !LANGUAGES.contains(&lang.as_str()) {
            fail(format!(
                "{at}: translations.{lang} is no language of the app"
            ));
        }
        if t.name.trim().is_empty() {
            fail(format!("{at}: translations.{lang}.name is empty"));
        }
        match &t.description {
            Some(d) if d.trim().is_empty() => {
                fail(format!("{at}: translations.{lang}.description is empty"))
            }
            Some(_) if v.description.is_none() => fail(format!(
                "{at}: translations.{lang}.description translates a missing description"
            )),
            _ => {}
        }
    }
}

/// What's wrong with the archive, folders and files a variant names, and
/// its fingerprint. `parts` are the newest download's.
fn variant_file_problems(
    v: &Variant,
    at: &str,
    parts: Option<&BTreeMap<String, Part>>,
    fail: &mut impl FnMut(String),
) {
    if let Some(key) = &v.archive
        && !parts.is_some_and(|p| p.contains_key(key))
    {
        fail(format!(
            "{at}: archive `{key}` is none of the newest download's parts"
        ));
    }
    // Unlike the entry's root, which saveDirs name on DOS command lines,
    // a variant's root is staged as the mod's root and never reaches DOS,
    // so it may have spaces (Crash on Gobo III's `keen crash on gobo III`).
    if let Some(root) = &v.root
        && !(root.is_empty()
            || root.split('/').all(|s| {
                !s.is_empty() && !s.contains('\\') && s.trim() == s && s != "." && s != ".."
            }))
    {
        fail(format!(
            "{at}: root `{root}` must be \"\" or a folder of the archive, with `/`"
        ));
    }
    if let Some(r) = &v.recipe {
        for file in r.files() {
            if !is_plain_name(file) {
                fail(format!(
                    "{at}: recipe file `{file}` must be a plain DOS file name"
                ));
            }
        }
    }
    for folder in v.copy_to_root.iter().flatten() {
        if !is_plain_name(folder) || folder == "." || folder == ".." {
            fail(format!(
                "{at}: copyToRoot `{folder}` must be a folder right in the root"
            ));
        }
    }
    for (name, from) in &v.files {
        if !is_plain_name(name) {
            fail(format!(
                "{at}: files: `{name}` must be a plain DOS file name"
            ));
        }
        if from.is_empty() || from.contains('\\') || from.split('/').any(|s| s == "..") {
            fail(format!(
                "{at}: files.{name}: `{from}` must be a file below the root"
            ));
        }
    }
    if let Some(file) = &v.cover
        && !(is_plain_name(file) && is_program(file))
    {
        fail(format!(
            "{at}: cover `{file}` must be a plain name of a program"
        ));
    }
    match &v.fingerprint {
        None => fail(format!(
            "{at}: lacks its fingerprint (BLOOGBASE_WRITE_FINGERPRINTS; index/README.md)"
        )),
        Some(f) if !is_sha256(&f.sha256) || f.files.is_empty() => {
            fail(format!("{at}: fingerprint needs a sha256 and files"))
        }
        Some(_) => {}
    }
}

/// What's wrong with an entry's `worlds`.
fn worlds_problems(w: &Worlds, fail: &mut impl FnMut(String)) {
    for (name, r) in [("new", &w.new), ("play", &w.play)] {
        if matches!(r, Recipe::Episode) {
            fail(format!("worlds.{name}: has to run something of the mod"));
        }
        for file in r.files() {
            if !is_plain_name(file) || file.contains(['*', '?']) {
                fail(format!(
                    "worlds.{name}: `{file}` must be a plain DOS file name"
                ));
            }
        }
    }
    if w.files.is_empty() {
        fail("worlds.files: lists nothing".into());
    }
    for f in &w.files {
        if !is_plain_name(f) {
            fail(format!("worlds.files: `{f}` must be a DOS name or pattern"));
        }
    }
    if let Some(seed) = &w.seed {
        if !is_word(&seed.arg) {
            fail(format!("worlds.seed.arg: `{}` must be one word", seed.arg));
        }
        if seed.max == 0 || seed.max > i32::MAX as u32 {
            fail(format!("worlds.seed.max: must be 1 to {}", i32::MAX));
        }
        if let Some(read) = &seed.read {
            if !w.holds(&read.file) {
                fail(format!(
                    "worlds.seed.read.file: `{}` is not one of the world's files",
                    read.file
                ));
            }
            if read.after.is_empty() {
                fail("worlds.seed.read.after: is empty".into());
            }
        }
    }
    let mut ids = BTreeSet::new();
    for o in &w.options {
        if !is_slug(&o.id) {
            fail(format!("worlds.options: id `{}` must be a slug", o.id));
        }
        if !ids.insert(&o.id) {
            fail(format!("worlds.options: id `{}` comes twice", o.id));
        }
        if !is_word(&o.arg) {
            fail(format!("worlds.options.{}: arg must be one word", o.id));
        }
        for lang in std::iter::once(&"en").chain(LANGUAGES) {
            if o.label.get(*lang).is_none_or(|l| l.trim().is_empty()) {
                fail(format!("worlds.options.{}: label.{lang} is missing", o.id));
            }
        }
        for lang in o.label.keys() {
            if lang != "en" && !LANGUAGES.contains(&lang.as_str()) {
                fail(format!(
                    "worlds.options.{}: label.{lang} is no language of the app",
                    o.id
                ));
            }
        }
        match o.kind {
            OptionKind::Flag => {
                if o.min.is_some() || o.max.is_some() || o.default.is_some() {
                    fail(format!(
                        "worlds.options.{}: a flag has no min, max or default",
                        o.id
                    ));
                }
            }
            OptionKind::Number => match (o.min, o.default, o.max) {
                (Some(min), Some(default), Some(max)) if min <= default && default <= max => {}
                (Some(_), Some(_), Some(_)) => fail(format!(
                    "worlds.options.{}: needs min <= default <= max",
                    o.id
                )),
                _ => fail(format!(
                    "worlds.options.{}: a number needs min, max and default",
                    o.id
                )),
            },
        }
    }
}

/// What's wrong with a download's own `recipe` and its `programs`.
fn download_problems(entry: &Entry, d: &Download, newest: bool, fail: &mut impl FnMut(String)) {
    match &d.fingerprint {
        None => fail(format!(
            "{}: lacks its fingerprint (pnpm index:add drafts it; docs: index/README.md)",
            d.url
        )),
        Some(f) => {
            if !is_sha256(&f.sha256) {
                fail(format!(
                    "{}: fingerprint sha256 must be 64 hex digits",
                    d.url
                ));
            }
            if f.files.is_empty() {
                fail(format!("{}: fingerprint lists no files", d.url));
            }
            let mut seen = BTreeSet::new();
            for file in &f.files {
                let plain = !file.is_empty() && !file.contains(['/', '\\']);
                if !plain || !seen.insert(file.to_ascii_uppercase()) {
                    fail(format!(
                        "{}: fingerprint file `{file}` must be a file name without folder, once",
                        d.url
                    ));
                }
            }
        }
    }
    if let Some(r) = &d.recipe {
        if newest {
            fail(format!(
                "{}: the newest download starts with `recipe`",
                d.url
            ));
        }
        // A standalone mod's files hold its game: levels alone don't run.
        if entry.standalone && matches!(r, Recipe::Episode) {
            fail(format!(
                "{}: a standalone mod's recipe has to run a patch, program or batch file",
                d.url
            ));
        }
        for file in r.files() {
            if !is_plain_name(file) {
                fail(format!(
                    "recipe file `{file}` must be a plain DOS file name"
                ));
            }
        }
    }
    if !entry.standalone {
        if !d.programs.is_empty() {
            fail(format!(
                "{}: only standalone mods' downloads list programs",
                d.url
            ));
        }
        return;
    }
    if d.programs.is_empty() {
        return;
    }
    let wanted = entry.programs_of(d);
    let listed: Vec<&str> = d.programs.keys().map(String::as_str).collect();
    let same = wanted.len() == listed.len()
        && wanted
            .iter()
            .all(|w| listed.iter().any(|l| l.eq_ignore_ascii_case(w)));
    if !same {
        fail(format!(
            "{}: programs must list exactly {}",
            d.url,
            wanted.join(", ")
        ));
    }
    for (file, hash) in &d.programs {
        if !is_sha256(hash) {
            fail(format!(
                "{}: sha256 of `{file}` must be 64 hex digits",
                d.url
            ));
        }
    }
}

/// The first app that plays a mod over a standalone one without the game
/// too when both come from the index.
const OVER_STANDALONE: &str = "1.5.0";

/// Whether `version` is `min` or later, as numbers ("1.10.0" after "1.9.2").
fn version_at_least(version: &str, min: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> {
        v.split(['-', '+'])
            .next()
            .unwrap_or("")
            .split('.')
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    let (mut a, mut b) = (parts(version), parts(min));
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    a >= b
}

/// What's wrong with the `extends` of `entries` among each other: the entry
/// it names has to exist, be for the same game, not extend another one and
/// be no source mod.
pub fn extends_problems(entries: &[Entry]) -> Vec<String> {
    let mut out = Vec::new();
    for e in entries {
        let Some(base_id) = &e.extends else { continue };
        match entries.iter().find(|b| b.id == *base_id) {
            None => out.push(format!("{}: extends unknown entry `{base_id}`", e.id)),
            Some(b) if b.game != e.game => out.push(format!(
                "{}: extends `{base_id}`, a mod for {}",
                e.id, b.game
            )),
            Some(b) if b.extends.is_some() => out.push(format!(
                "{}: extends `{base_id}`, which extends another mod itself",
                e.id
            )),
            Some(b) if b.standalone && b.downloads.iter().any(|d| !d.programs.is_empty()) => {
                out.push(format!("{}: extends `{base_id}`, a source mod", e.id))
            }
            // A pack over a mod that plays without its game does too, from
            // 1.5.0 on; older apps put it on a copy (decided 2026-12-02).
            Some(b)
                if b.standalone
                    && !e
                        .min_app_version
                        .as_deref()
                        .is_some_and(|v| version_at_least(v, OVER_STANDALONE)) =>
            {
                out.push(format!(
                    "{}: extends `{base_id}`, a standalone mod, so it needs minAppVersion {OVER_STANDALONE}",
                    e.id
                ))
            }
            Some(b) if !b.variants.is_empty() => out.push(format!(
                "{}: extends `{base_id}`, a mod with variants",
                e.id
            )),
            Some(_) => {}
        }
    }
    out
}

/// Files more than one entry of a game `provides`: the app couldn't tell
/// which mod lacks them.
pub fn provides_problems(entries: &[Entry]) -> Vec<String> {
    let mut out = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        for file in &e.provides {
            let other = entries[..i].iter().find(|o| {
                o.game == e.game && o.provides.iter().any(|f| f.eq_ignore_ascii_case(file))
            });
            if let Some(o) = other {
                out.push(format!("{}: `{file}` is provided by `{}` too", e.id, o.id));
            }
        }
    }
    out
}

fn is_program(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("EXE") || ext.eq_ignore_ascii_case("COM"))
}

fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_plain_name(s: &str) -> bool {
    !s.is_empty() && !s.contains(['/', '\\', ' '])
}

/// One argument on a DOS command line, e.g. `/SEED`.
fn is_word(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_graphic() && !b"%|<>&\"".contains(&b))
}

pub(crate) fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
}

fn is_version(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AURORA: &str = r#"
id: aurora-bliss
name: Aurora Bliss
game: keen4
requires: [keen4-1.4-ega]
authors: [Dave216]
authorLinks:
  Dave216: https://keenwiki.shikadi.net/wiki/User:Dave216
version: "1.2"
released: 2023-08-23
added: 2026-10-17
type: episode
links:
  keenwiki: https://keenwiki.shikadi.net/wiki/Aurora_Bliss
downloads:
  - url: https://files.shikadi.net/keenwiki/x.zip
    sha256: 0000000000000000000000000000000000000000000000000000000000000000
    size: 10
    fingerprint:
      sha256: 1111111111111111111111111111111111111111111111111111111111111111
      files: [abiathar.pat, CK4PATCH.EXE]
recipe:
  type: patch
  patcher: CK4PATCH.EXE
  patch: abiathar.pat
"#;

    fn catalog() -> Catalog {
        let mut c = Catalog::new();
        c.insert("keen4".into(), ["keen4-1.4-ega".to_string()].into());
        c
    }

    #[test]
    fn parses_a_valid_entry() {
        let e = parse(AURORA).unwrap();
        assert_eq!(e.released.as_deref(), Some("2023-08-23"));
        assert_eq!(
            e.recipe,
            Recipe::Patch {
                patcher: "CK4PATCH.EXE".into(),
                patch: "abiathar.pat".into(),
                args: vec![]
            }
        );
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_status_is_complete_unless_it_says_otherwise() {
        let e = parse(AURORA).unwrap();
        assert_eq!(e.status, Status::Complete);
        let json = serde_json::to_value(&e).unwrap();
        assert!(json.get("status").is_none());
        let e =
            parse(&AURORA.replace("type: episode", "type: episode\nstatus: abandoned")).unwrap();
        assert_eq!(e.status, Status::Abandoned);
        assert_eq!(serde_json::to_value(&e).unwrap()["status"], "abandoned");
        assert!(parse(&AURORA.replace("type: episode", "type: episode\nstatus: gamma")).is_err());
    }

    #[test]
    fn rejects_typos_and_unknown_recipes() {
        assert!(parse(&AURORA.replace("authors:", "author:")).is_err());
        assert!(parse(&AURORA.replace("type: patch", "type: magic")).is_err());
        assert!(
            parse(&AURORA.replace("patch: abiathar.pat", "patch: a.pat\n  pacher: x")).is_err()
        );
        // Unquoted versions keep their spelling.
        let e = parse(&AURORA.replace("\"1.2\"", "1.10")).unwrap();
        assert_eq!(e.version.as_deref(), Some("1.10"));
    }

    #[test]
    fn reports_problems() {
        let mut e = parse(AURORA).unwrap();
        e.game = "keen9".into();
        e.added = "17.10.2026".into();
        e.downloads[0].sha256 = "abc".into();
        e.links.keenwiki = Some("https://example.com/wiki/x".into());
        e.author_links
            .insert("Nobody".into(), "http://example.com".into());
        let p = problems(&e, "other-name", &catalog());
        assert_eq!(p.len(), 7, "{p:#?}");

        let mut e = parse(AURORA).unwrap();
        e.requires = vec!["keen4-1.0".into()];
        assert_eq!(problems(&e, "aurora-bliss", &catalog()).len(), 1);
    }

    #[test]
    fn translations_are_for_known_languages_and_texts() {
        let yaml = format!(
            "{AURORA}description: Blissful.\ntranslations:\n  de:\n    description: Glückselig.\n"
        );
        let e = parse(&yaml).unwrap();
        assert_eq!(
            e.translations["de"].description.as_deref(),
            Some("Glückselig.")
        );
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
        assert!(parse(&format!("{AURORA}translations:\n  de:\n    name: X\n")).is_err());

        let mut bad = e.clone();
        bad.description = None;
        bad.translations.insert(
            "fr".into(),
            Translation {
                description: Some(" ".into()),
            },
        );
        let p = problems(&bad, "aurora-bliss", &catalog());
        assert_eq!(p.len(), 3, "{p:#?}");
    }

    #[test]
    fn version_recipes_and_copies() {
        let yaml = format!(
            "{AURORA}versionRecipes:\n  keen4-1.4-ega: {{type: patch, patcher: X.EXE, patch: Y.PT}}\n\
             copyToRoot: [\"1\"]\nminAppVersion: 0.2.0\n"
        );
        let e = parse(&yaml).unwrap();
        assert_eq!(e.recipes().count(), 2);
        assert_eq!(e.copy_to_root, ["1"]);
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );

        let mut bad = e.clone();
        bad.min_app_version = None;
        bad.copy_to_root = vec!["a/b".into()];
        bad.version_recipes
            .insert("keen4-1.0".into(), Recipe::Episode);
        let p = problems(&bad, "aurora-bliss", &catalog());
        assert_eq!(p.len(), 3, "{p:#?}");
    }

    const WORLDS: &str = r#"worlds:
  new: { type: batch, file: RNDKEEN1.BAT }
  play: { type: patch, patcher: CK1PATCH.EXE, patch: RNDKEEN1.PAT }
  files: [RNDLV*.CK1, RNDKEEN1.PAT]
  seed:
    arg: /SEED
    max: 2147483647
    read: { file: RNDKEEN1.PAT, after: "Seed: " }
  options:
    - id: startpogo
      arg: /STARTPOGO
      type: flag
      label: { en: "Start with the pogo stick", de: "Mit Pogo-Stick starten" }
    - id: startammo
      arg: /STARTAMMO
      type: number
      min: 0
      max: 99
      default: 0
      label: { en: "Starting ammo", de: "Munition zu Beginn" }
"#;

    #[test]
    fn worlds() {
        let e = parse(&format!("{AURORA}{WORLDS}")).unwrap();
        let w = e.worlds.as_ref().unwrap();
        assert_eq!(w.options.len(), 2);
        assert!(w.holds("rndlv01.ck1") && w.holds("RNDKEEN1.PAT") && !w.holds("LEVEL01.CK1"));
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );

        let mut bad = e.clone();
        let w = bad.worlds.as_mut().unwrap();
        w.files.push("a/b".into());
        let seed = w.seed.as_mut().unwrap();
        seed.max = 0;
        seed.read.as_mut().unwrap().file = "OTHER.TXT".into();
        w.options[1].default = Some(100);
        w.options[0].label.remove("de");
        w.options.push(w.options[0].clone());
        let p = problems(&bad, "aurora-bliss", &catalog());
        // a/b, max, read.file, default, label.de twice, id twice.
        assert_eq!(p.len(), 7, "{p:#?}");
    }

    const FOLDERS: &str = r#"root: ""
saveDirs:
  - dir: KEEN
    name: Keen
  - dir: CRAIG
    name: Craig
    oldRoot: true
  - dir: FUTURE
    name: Epilogue
    translations: { de: { name: Epilog } }
coverFrom: { dir: CRAIG, patch: abiathar.pat }
minAppVersion: 1.4.0
"#;

    #[test]
    fn a_root_saves_in_folders_and_a_cover_from_one() {
        let e = parse(&format!("{AURORA}{FOLDERS}")).unwrap();
        assert_eq!(e.root.as_deref(), Some(""));
        assert_eq!(e.save_dirs.len(), 3);
        assert!(e.save_dirs[1].old_root);
        assert_eq!(e.save_dirs[2].translations["de"].name, "Epilog");
        assert_eq!(e.cover_from.as_ref().unwrap().dir, "CRAIG");
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
        let mut nested = e.clone();
        nested.root = Some("Revival/Game".into());
        assert_eq!(
            problems(&nested, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );

        let mut bad = e.clone();
        bad.root = Some("../x".into());
        bad.save_dirs[0].dir = "a/b".into();
        bad.save_dirs[1].name = "Epilogue".into();
        bad.save_dirs[2].old_root = true;
        bad.save_dirs[2]
            .translations
            .insert("fr".into(), SaveDirTranslation { name: " ".into() });
        bad.save_dirs.push(bad.save_dirs[2].clone());
        bad.cover_from.as_mut().unwrap().patch = "sub/x.pat".into();
        bad.cover = Some("KEEN4E.EXE".into());
        let p = problems(&bad, "aurora-bliss", &catalog());
        // root, a/b, FUTURE twice, Epilogue twice and fr twice for each
        // FUTURE, oldRoot, patch, cover.
        assert_eq!(p.len(), 12, "{p:#?}");

        let mut old = e.clone();
        old.min_app_version = None;
        old.worlds = parse(&format!("{AURORA}{WORLDS}")).unwrap().worlds;
        let p = problems(&old, "aurora-bliss", &catalog());
        assert_eq!(p.len(), 2, "{p:#?}");
    }

    const VARIANTS: &str = r#"variants:
  - id: hard
    default: true
    name: Hard
    description: The full challenge.
    translations: { de: { name: Schwer, description: Die volle Herausforderung. } }
    root: HARD
    fingerprint: { sha256: 2222222222222222222222222222222222222222222222222222222222222222, files: [LEVEL01.CK4] }
  - id: green
    name: Green
    translations: { de: { name: Grün } }
    archive: green
    recipe: { type: patch, patcher: CK4PATCH.EXE, patch: green.pat }
    copyToRoot: [shared]
    files: { LEVEL80.CK4: sub/LEVEL80.GRN }
    cover: TITLE.EXE
    fingerprint: { sha256: 3333333333333333333333333333333333333333333333333333333333333333, files: [LEVEL01.CK4] }
"#;

    fn with_variants() -> Entry {
        let mut e = parse(&format!("{AURORA}{VARIANTS}")).unwrap();
        e.downloads[0].parts.insert(
            "green".into(),
            Part {
                url: "https://files.shikadi.net/keenwiki/green.zip".into(),
                sha256: "4".repeat(64),
                size: 5,
            },
        );
        e
    }

    #[test]
    fn variants_name_their_archive_root_and_recipe() {
        let e = with_variants();
        assert_eq!(e.variants.len(), 2);
        assert!(e.variants[0].default);
        assert_eq!(e.variants[1].files["LEVEL80.CK4"], "sub/LEVEL80.GRN");
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
        // A variant's root may have spaces; it never reaches DOS.
        let mut spaced = e.clone();
        spaced.variants[1].root = Some("keen crash on gobo III".into());
        assert_eq!(
            problems(&spaced, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
        // Older apps ignore them; no minAppVersion needed.
        assert!(e.min_app_version.is_none());
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["variants"][1]["archive"], "green");
        assert_eq!(json["downloads"][0]["parts"]["green"]["size"], 5);
        assert!(json["variants"][1].get("default").is_none());

        // A part no variant uses, one missing, a part on an older download.
        let mut bad = e.clone();
        let green = bad.downloads[0].parts["green"].clone();
        bad.downloads[0].parts.insert("blue".into(), green);
        bad.variants[1].archive = Some("red".into());
        let mut older = bad.downloads[0].clone();
        older.parts.clear();
        older
            .parts
            .insert("x".into(), bad.downloads[0].parts["blue"].clone());
        bad.downloads.push(older);
        let p = problems(&bad, "aurora-bliss", &catalog());
        // blue and green unused, red unknown, x on an older download.
        assert_eq!(p.len(), 4, "{p:#?}");

        let mut bad = e.clone();
        bad.variants[1].id = "Hard".into();
        bad.variants[1].name = "Hard".into();
        bad.variants[1].default = true;
        bad.variants[1].translations.clear();
        bad.variants[1].root = Some("../x".into());
        bad.variants[1].files.insert("a/b".into(), "..\\x".into());
        bad.variants[1].cover = Some("TITLE.TXT".into());
        bad.variants[1].fingerprint = None;
        bad.variants[0].recipe = Some(bad.recipe.clone());
        let p = problems(&bad, "aurora-bliss", &catalog());
        // Two defaults, id, name twice, de missing, root, a/b, ..\x, cover,
        // fingerprint, the default's recipe.
        assert_eq!(p.len(), 10, "{p:#?}");

        let mut bad = e.clone();
        bad.variants.truncate(1);
        bad.variants[0].default = false;
        bad.worlds = parse(&format!("{AURORA}{WORLDS}")).unwrap().worlds;
        bad.cover_from = Some(CoverFrom {
            dir: "HARD".into(),
            patch: "x.pat".into(),
        });
        bad.min_app_version = Some("1.4.0".into());
        bad.downloads[0].parts.clear();
        let p = problems(&bad, "aurora-bliss", &catalog());
        // Fewer than two, no default, worlds, coverFrom.
        assert_eq!(p.len(), 4, "{p:#?}");
    }

    #[test]
    fn nothing_extends_a_mod_with_variants() {
        let base = with_variants();
        let mut pack = parse(AURORA).unwrap();
        pack.id = "pack".into();
        pack.extends = Some(base.id.clone());
        let p = extends_problems(&[base, pack]);
        assert_eq!(p.len(), 1, "{p:#?}");
    }

    #[test]
    fn the_cover_is_a_program_in_the_mod_root() {
        let mut e = parse(AURORA).unwrap();
        e.cover = Some("AURORA.EXE".into());
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
        for bad in ["sub/AURORA.EXE", "AURORA.PAT"] {
            e.cover = Some(bad.into());
            assert_eq!(problems(&e, "aurora-bliss", &catalog()).len(), 1, "{bad}");
        }
    }

    #[test]
    fn provided_files_are_plain_and_of_one_entry_per_game() {
        let mut base = parse(AURORA).unwrap();
        base.provides = vec!["AURORA.BAT".into()];
        assert_eq!(
            problems(&base, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
        let mut bad = base.clone();
        bad.provides = vec!["sub/aurora.bat".into()];
        assert_eq!(problems(&bad, "aurora-bliss", &catalog()).len(), 1);

        let mut other = base.clone();
        other.id = "aurora-2".into();
        other.provides = vec!["aurora.bat".into()];
        assert_eq!(provides_problems(&[base.clone(), other.clone()]).len(), 1);
        other.game = "keen5".into();
        assert_eq!(provides_problems(&[base, other]), Vec::<String>::new());
    }

    #[test]
    fn extends_another_entry_of_the_same_game() {
        let base = parse(AURORA).unwrap();
        let mut pack = base.clone();
        pack.id = "aurora-pack".into();
        pack.extends = Some("aurora-bliss".into());
        assert_eq!(problems(&pack, "aurora-pack", &catalog()).len(), 1);
        pack.min_app_version = Some("0.1.0".into());
        assert_eq!(
            problems(&pack, "aurora-pack", &catalog()),
            Vec::<String>::new()
        );
        assert_eq!(
            extends_problems(&[base.clone(), pack.clone()]),
            Vec::<String>::new()
        );

        assert_eq!(extends_problems(std::slice::from_ref(&pack)).len(), 1);
        let mut other_game = base.clone();
        other_game.game = "keen5".into();
        assert_eq!(extends_problems(&[other_game, pack.clone()]).len(), 1);
        let mut chained = base.clone();
        chained.extends = Some("x".into());
        assert_eq!(extends_problems(&[chained, pack]).len(), 2);
    }

    #[test]
    fn standalone_mods_run_their_own_program_on_no_version() {
        let mut e = parse(AURORA).unwrap();
        e.standalone = true;
        e.requires.clear();
        e.recipe = Recipe::Program {
            program: "FITF.EXE".into(),
            args: vec![],
        };
        e.downloads[0]
            .programs
            .insert("FITF.EXE".into(), "ab".repeat(32));
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
        let mut pack = e.clone();
        pack.id = "pack".into();
        pack.standalone = false;
        pack.extends = Some("aurora-bliss".into());
        assert_eq!(extends_problems(&[e.clone(), pack]).len(), 1);

        e.recipe = Recipe::Episode;
        e.requires = vec!["keen4-1.4-ega".into()];
        e.extends = Some("x".into());
        // The programs no longer fit the recipe either.
        assert_eq!(problems(&e, "aurora-bliss", &catalog()).len(), 5);
    }

    #[test]
    fn levels_go_over_a_standalone_mod_that_is_no_source_mod() {
        // Aurora Bliss with all of Keen 4's files: plays without the game.
        let mut base = parse(AURORA).unwrap();
        base.standalone = true;
        base.requires.clear();
        let mut pack = base.clone();
        pack.id = "pack".into();
        pack.standalone = false;
        pack.extends = Some("aurora-bliss".into());
        pack.min_app_version = Some(OVER_STANDALONE.into());
        assert_eq!(
            extends_problems(&[base.clone(), pack.clone()]),
            Vec::<String>::new()
        );
        // Older apps would put the pack on a copy of the game.
        pack.min_app_version = Some("1.4.0".into());
        let p = extends_problems(&[base, pack]);
        assert_eq!(p.len(), 1, "{p:#?}");
        assert!(p[0].contains(OVER_STANDALONE), "{p:#?}");
    }

    #[test]
    fn every_download_has_a_fingerprint_of_plain_names() {
        let mut e = parse(AURORA).unwrap();
        let problems = |e: &Entry| problems(e, "aurora-bliss", &catalog());
        assert!(problems(&e).is_empty());
        let f = e.downloads[0].fingerprint.as_mut().unwrap();
        f.sha256 = "abc".into();
        f.files.push("ABIATHAR.PAT".into());
        f.files.push("a/b.ck4".into());
        assert_eq!(problems(&e).len(), 3, "{:?}", problems(&e));
        e.downloads[0].fingerprint = None;
        assert!(problems(&e)[0].contains("lacks its fingerprint"));
    }

    #[test]
    fn standalone_downloads_name_their_programs_and_may_start_otherwise() {
        let mut e = parse(AURORA).unwrap();
        e.standalone = true;
        e.requires.clear();
        e.recipe = Recipe::Program {
            program: "OSI.EXE".into(),
            args: vec![],
        };
        e.cover = Some("TITLE.EXE".into());
        let mut old = e.downloads[0].clone();
        old.url = "https://files.shikadi.net/keenwiki/old.zip".into();
        old.recipe = Some(Recipe::Program {
            program: "osidos32.exe".into(),
            args: vec![],
        });
        let hash = "ab".repeat(32);
        e.downloads[0].programs = [("OSI.EXE", &hash), ("title.exe", &hash)]
            .map(|(n, h)| (n.to_string(), h.clone()))
            .into();
        old.programs = [("OSIDOS32.EXE", &hash), ("TITLE.EXE", &hash)]
            .map(|(n, h)| (n.to_string(), h.clone()))
            .into();
        e.downloads.push(old);
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );

        // Missing and extra programs, a bad hash.
        let mut bad = e.clone();
        bad.downloads[0].programs.remove("title.exe");
        bad.downloads[1]
            .programs
            .insert("OSI.EXE".into(), "x".into());
        assert_eq!(problems(&bad, "aurora-bliss", &catalog()).len(), 3);

        // The newest download starts with `recipe`; levels alone don't run.
        let mut bad = e.clone();
        bad.downloads[0].recipe = Some(Recipe::Episode);
        assert_eq!(problems(&bad, "aurora-bliss", &catalog()).len(), 3);

        // Programs only for standalone mods.
        let mut bad = e.clone();
        bad.standalone = false;
        bad.requires = vec!["keen4-1.4-ega".into()];
        assert_eq!(problems(&bad, "aurora-bliss", &catalog()).len(), 2);

        // A standalone mod's files hold its game: levels alone don't run.
        let mut bad = e.clone();
        bad.downloads[1].recipe = Some(Recipe::Episode);
        bad.downloads[1].programs.remove("OSIDOS32.EXE");
        let found = problems(&bad, "aurora-bliss", &catalog());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("patch, program or batch"));
    }

    #[test]
    fn a_patch_mods_older_download_may_start_otherwise() {
        let mut e = parse(AURORA).unwrap();
        let mut old = e.downloads[0].clone();
        old.url = "https://files.shikadi.net/keenwiki/old.zip".into();
        old.recipe = Some(Recipe::Patch {
            patcher: "CK4PATCH.EXE".into(),
            patch: "OLD.PAT".into(),
            args: vec![],
        });
        e.downloads.push(old.clone());
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
        // Or as levels alone, on the game's own executable.
        e.downloads[1].recipe = Some(Recipe::Episode);
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn mods_with_all_of_keens_files_are_standalone_on_their_patch() {
        let mut e = parse(AURORA).unwrap();
        e.standalone = true;
        e.requires.clear();
        assert_eq!(
            problems(&e, "aurora-bliss", &catalog()),
            Vec::<String>::new()
        );
        // Programs are for source mods.
        e.downloads[0]
            .programs
            .insert("CK4PATCH.EXE".into(), "ab".repeat(32));
        assert_eq!(problems(&e, "aurora-bliss", &catalog()).len(), 2);
    }

    #[test]
    fn the_build_says_which_standalone_mods_need_their_game() {
        let mut e = parse(AURORA).unwrap();
        e.requires_game = true;
        assert_eq!(problems(&e, "aurora-bliss", &catalog()).len(), 1);

        let shareware: BTreeSet<String> = ["keen4".to_string()].into();
        let mut k6 = e.clone();
        k6.game = "keen6".into();
        let mut entries = [e.clone(), k6.clone(), k6];
        entries[0].standalone = true;
        entries[1].standalone = true;
        set_requires_game(&mut entries, &shareware);
        let got: Vec<bool> = entries.iter().map(|e| e.requires_game).collect();
        assert_eq!(got, [false, true, false]);
    }

    #[test]
    fn slugs_and_versions() {
        assert!(is_slug("the-alphamatic-2"));
        assert!(!is_slug("The-Alphamatic") && !is_slug("a--b") && !is_slug("-a"));
        assert!(is_version("0.1.0") && !is_version("1.2") && !is_version("1.x.0"));
    }
}
