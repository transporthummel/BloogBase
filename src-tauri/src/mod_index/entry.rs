//! The index's format, as this app reads it: entries, their downloads and
//! variants, and series.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::detect::sha256_hex;
use crate::recipe::{Recipe, VersionRecipes};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    pub id: String,
    pub name: String,
    /// Catalog game id.
    pub game: String,
    /// Catalog versions the mod works with; empty: any.
    pub requires: Vec<String>,
    pub authors: Vec<String>,
    /// Author name → their page, for the authors that have one.
    #[serde(default)]
    pub author_links: BTreeMap<String, String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub released: Option<String>,
    #[serde(default)]
    pub updated: Option<String>,
    /// When it joined the index, `YYYY-MM-DD`.
    pub added: String,
    #[serde(rename = "type")]
    pub kind: ModKind,
    /// How far along the mod is, from its KeenWiki page.
    #[serde(default)]
    pub status: ModStatus,
    /// In English.
    #[serde(default)]
    pub description: Option<String>,
    /// Language code → the texts in that language.
    #[serde(default)]
    pub translations: BTreeMap<String, Translation>,
    pub links: Links,
    /// Newest first.
    pub downloads: Vec<Download>,
    pub recipe: Recipe,
    /// Instead of `recipe` on these catalog versions.
    #[serde(default)]
    pub version_recipes: VersionRecipes,
    /// Folders in the mod's root whose files also go into the root.
    #[serde(default)]
    pub copy_to_root: Vec<String>,
    /// The index mod this one is played over, e.g. a level pack for a mod.
    #[serde(default)]
    pub extends: Option<String>,
    /// Files of its own that mods copied over it lack, e.g. a start batch.
    #[serde(default)]
    pub provides: Vec<String>,
    /// The program whose title screen is the cover, where the recipe runs a
    /// menu starting several.
    #[serde(default)]
    pub cover: Option<String>,
    /// Ships its whole game (a source mod) and plays without a copy of
    /// `game`, the game it's built on. Older apps ignore it and play it on
    /// that game.
    #[serde(default)]
    pub standalone: bool,
    /// With `standalone`: still plays from its own files alone, but needs
    /// a copy of `game` like any other mod. The app decides it, not the
    /// index: every standalone mod of a game without free shareware (see
    /// [`IndexEntry::needs_no_game`]); the index carries it for apps before
    /// 1.3.0, and [`parse`] overwrites it. Apps before 1.2.0 ignore it.
    #[serde(default)]
    pub requires_game: bool,
    /// Extends a standalone entry, so plays as that one does: without a
    /// copy of `game`, or on any copy (`requires_game`), with its files
    /// over the other mod's. The app sets it in [`parse`], not the index.
    #[serde(default)]
    pub over_standalone: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub featured: bool,
    /// For mods that generate their levels at every start: how to keep
    /// them as worlds.
    #[serde(default)]
    pub worlds: Option<crate::worlds::Worlds>,
    /// The folder of the archive the mod is installed from, `""` for its
    /// root; `None`: the app finds it.
    #[serde(default)]
    pub root: Option<String>,
    /// Folders right in the mod's root the game keeps saves and settings
    /// in, besides the root.
    #[serde(default)]
    pub save_dirs: Vec<SaveDir>,
    /// The cover is the title screen of a folder of the mod, with its patch.
    #[serde(default)]
    pub cover_from: Option<CoverFrom>,
    /// Ways to play the mod, the player chooses one; empty for most.
    #[serde(default)]
    pub variants: Vec<Variant>,
    #[serde(default)]
    pub min_app_version: Option<String>,
}

/// One way to play an index mod (PLAN.md §9.7): a folder of its archive or
/// of one of the download's `parts`, with what's started.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Variant {
    /// Stable: saves, backups and the profile keep it.
    pub id: String,
    /// Preselected and played until the player picks another.
    #[serde(default)]
    pub default: bool,
    /// In English.
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// Language code → the texts in that language.
    #[serde(default)]
    pub translations: BTreeMap<String, VariantTranslation>,
    /// A key of the newest download's `parts`; `None`: the main archive.
    #[serde(default)]
    pub archive: Option<String>,
    /// The folder of its archive, `""` for its root; `None`: the entry's
    /// `root` for the main archive, else the one holding the recipe's files.
    #[serde(default)]
    pub root: Option<String>,
    /// In place of the entry's recipe and version recipes.
    #[serde(default)]
    pub recipe: Option<Recipe>,
    /// In place of the entry's `copyToRoot`.
    #[serde(default)]
    pub copy_to_root: Option<Vec<String>>,
    /// Name in the game → the file below the root it's a copy of.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// In place of the entry's cover program.
    #[serde(default)]
    pub cover: Option<String>,
    /// The files of its root as installed, as a download's.
    #[serde(default)]
    pub fingerprint: Option<Fingerprint>,
}

impl Variant {
    /// Its name in `language` (`de`, `de-DE`, …) where translated, else in
    /// English.
    pub fn name_in(&self, language: Option<&str>) -> &str {
        language
            .and_then(|l| self.translations.get(l.split('-').next().unwrap_or(l)))
            .map_or(&self.name, |t| &t.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct VariantTranslation {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// A further archive of a download's version, which variants are
/// installed from; downloaded with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Part {
    pub url: String,
    pub sha256: String,
    /// Bytes.
    pub size: u32,
}

/// A folder right in a mod's root the game keeps saves and settings in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SaveDir {
    pub dir: String,
    /// In English.
    pub name: String,
    /// Installs from before the entry named its root kept this folder's
    /// files as their root.
    #[serde(default)]
    pub old_root: bool,
    /// Language code → the name in that language.
    #[serde(default)]
    pub translations: BTreeMap<String, SaveDirTranslation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct SaveDirTranslation {
    pub name: String,
}

/// The cover of a mod whose root only holds a launcher: the title screen
/// of `dir`, played with `patch`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
pub struct CoverFrom {
    pub dir: String,
    pub patch: String,
}

impl IndexEntry {
    /// Plays without a copy of its game: standalone, for a game whose
    /// shareware is free (decided 2026-11-14: a licence question, so the
    /// app's call, not the index's).
    pub fn needs_no_game(&self) -> bool {
        (self.standalone || self.over_standalone) && crate::free_games::has_shareware(&self.game)
    }

    /// A standalone mod that shares nothing with its game but the engine,
    /// known by the programs its downloads list (`isSourceMod` in
    /// `src/discover/fit.ts`). One with all of Keen 4's files is a Keen 4
    /// mod that needs no copy of it.
    pub fn is_source_mod(&self) -> bool {
        self.needs_no_game() && self.downloads.iter().any(|d| !d.programs.is_empty())
    }
}

/// An entry's texts in another language.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
pub struct Translation {
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ModKind {
    Episode,
    Levelpack,
    Conversion,
}

/// The "Status" of a mod's KeenWiki page; the index leaves out `complete`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ModStatus {
    #[default]
    Complete,
    Alpha,
    Beta,
    Abandoned,
    /// One a newer index knows: shown like `complete` rather than hiding
    /// the entry.
    #[serde(other)]
    Other,
}

impl ModStatus {
    /// The status a KeenWiki page's "Status" (`Complete`, `Beta`) names.
    pub fn from_page(status: &str) -> Self {
        match status.trim().to_ascii_lowercase().as_str() {
            "complete" => Self::Complete,
            "alpha" => Self::Alpha,
            "beta" => Self::Beta,
            "abandoned" => Self::Abandoned,
            _ => Self::Other,
        }
    }

    /// As stored and in the index; `None` for [`ModStatus::Other`].
    pub fn as_str(self) -> Option<&'static str> {
        match self {
            Self::Complete => Some("complete"),
            Self::Alpha => Some("alpha"),
            Self::Beta => Some("beta"),
            Self::Abandoned => Some("abandoned"),
            Self::Other => None,
        }
    }

    /// A page's status as stored, unless the app doesn't know it.
    pub fn stored(page: Option<&str>) -> Option<Self> {
        page.map(Self::from_page).filter(|s| *s != Self::Other)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
pub struct Links {
    #[serde(default)]
    pub keenwiki: Option<String>,
    #[serde(default)]
    pub pckf: Option<String>,
    /// The thread on the Keen: Modding forum.
    #[serde(default)]
    pub keenmodding: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Download {
    #[serde(default)]
    pub version: Option<String>,
    pub url: String,
    pub sha256: String,
    /// Bytes.
    pub size: u32,
    /// How an older download starts, when unlike the newest (`recipe`).
    #[serde(default)]
    pub recipe: Option<Recipe>,
    /// File name → SHA-256 of the programs it runs, by which a standalone
    /// mod is known in the player's own folder ([`download_for_files`]).
    #[serde(default)]
    pub programs: BTreeMap<String, String>,
    /// The files that make this version, by which the mod is known in a
    /// player's own folder or ZIP and among the mods installed by hand.
    #[serde(default)]
    pub fingerprint: Option<Fingerprint>,
    /// Key → further archives of this version (the newest download's).
    #[serde(default)]
    pub parts: BTreeMap<String, Part>,
}

/// The files of a download's mod root that make its version (levels,
/// graphics, sounds, patches, programs; no documents, saves or settings),
/// and one SHA-256 over them ([`fingerprint_sha256`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Fingerprint {
    pub files: Vec<String>,
    pub sha256: String,
}

/// The SHA-256 of a [`Fingerprint`]: over a line `NAME sha256` for each of
/// its files (name upper case, SHA-256 lower case), sorted by name. The
/// index tool computes it the same way.
pub fn fingerprint_sha256(files: &[(String, String)]) -> String {
    let mut lines: Vec<String> = files
        .iter()
        .map(|(name, sha)| {
            format!(
                "{} {}\n",
                name.to_ascii_uppercase(),
                sha.to_ascii_lowercase()
            )
        })
        .collect();
    lines.sort();
    sha256_hex(lines.concat().as_bytes())
}

/// Mods (and games) that belong together, as the index lists them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IndexSeries {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// Language code → the series' texts in that language.
    #[serde(default)]
    pub translations: BTreeMap<String, SeriesTranslation>,
    /// The series' own KeenWiki page, if it has one.
    #[serde(default)]
    pub keenwiki: Option<String>,
    /// The main parts, in order, each with its number.
    pub episodes: Vec<SeriesPart>,
    /// Level packs and extras, without a number.
    #[serde(default)]
    pub bonus: Vec<SeriesPart>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SeriesTranslation {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// One part of a series: an index entry (`mod`) or a catalog game (`game`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SeriesPart {
    /// Id of the index entry.
    #[serde(rename = "mod", default)]
    pub mod_id: Option<String>,
    /// Id of the catalog game.
    #[serde(default)]
    pub game: Option<String>,
    /// The episode's title without the series' name; else the entry's or
    /// game's name is shown.
    #[serde(default)]
    pub title: Option<String>,
    /// Episodes only, e.g. `"2"` or `"3.5"`.
    #[serde(default)]
    pub number: Option<String>,
}

impl Download {
    /// Whether a player's own copy of it can be told by its files.
    pub(super) fn known_by_files(&self) -> bool {
        self.fingerprint.is_some() || !self.programs.is_empty()
    }
}
