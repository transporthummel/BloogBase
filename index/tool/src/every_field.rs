//! `tests/every-field.json` is an index with every field and every value
//! the tool writes. The app reads it in its own tests (`mod_index/mod.rs`), so a
//! field the app doesn't know fails there rather than being dropped in
//! silence. Here it is checked to be what `build` writes, and to set
//! everything: a new field or value stops this test from compiling, or
//! passing, until the file has it too.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::entry::{
    CoverFrom, Download, Entry, Fingerprint, Kind, Links, OptionKind, Part, Recipe, SaveDir,
    SaveDirTranslation, Seed, SeedRead, Status, Translation, Variant, VariantTranslation,
    WorldOption, Worlds,
};
use crate::publish;
use crate::series::{Series, SeriesPart, SeriesTranslation};

const FILE: &str = include_str!("../tests/every-field.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Index {
    #[allow(dead_code)]
    schema_version: u32,
    generated_at: u64,
    mods: Vec<Entry>,
    series: Vec<serde_json::Value>,
}

fn read() -> (Index, Vec<Series>) {
    let index: Index = serde_json::from_str(FILE).expect("every-field.json is an index");
    let series = index
        .series
        .iter()
        .map(|v| {
            // Written as the file's name, not in the file.
            let mut v = v.clone();
            let id = v.as_object_mut().unwrap().remove("id").unwrap();
            let mut s: Series = serde_json::from_value(v).unwrap();
            s.id = id.as_str().unwrap().to_string();
            s
        })
        .collect();
    (index, series)
}

/// Left out of the file when not set.
trait IsSet {
    fn is_set(&self) -> bool;
}

impl<T> IsSet for Option<T> {
    fn is_set(&self) -> bool {
        self.is_some()
    }
}

impl<T> IsSet for Vec<T> {
    fn is_set(&self) -> bool {
        !self.is_empty()
    }
}

impl<K, V> IsSet for BTreeMap<K, V> {
    fn is_set(&self) -> bool {
        !self.is_empty()
    }
}

impl IsSet for bool {
    fn is_set(&self) -> bool {
        *self
    }
}

macro_rules! all_set {
    ($what:literal: $($field:ident),+) => {
        $(assert!(
            $field.is_set(),
            "set {}.{} in tests/every-field.json",
            $what,
            stringify!($field)
        );)+
    };
}

/// Every variant of `$ty` among `$seen`; the match stops compiling when
/// one is added.
macro_rules! every {
    ($seen:expr, $ty:ident { $($v:ident),+ }) => {{
        let seen: Vec<&$ty> = $seen.collect();
        for s in &seen {
            match s {
                $($ty::$v { .. } => {})+
            }
        }
        $(assert!(
            seen.iter().any(|s| matches!(s, $ty::$v { .. })),
            "put a {}::{} in tests/every-field.json",
            stringify!($ty),
            stringify!($v)
        );)+
    }};
}

#[test]
fn is_what_build_writes() {
    let (index, series) = read();
    let written: serde_json::Value = serde_json::from_str(FILE).unwrap();
    let built: serde_json::Value = serde_json::from_str(&publish::index_json(
        &index.mods,
        &series,
        index.generated_at,
    ))
    .unwrap();
    assert_eq!(built, written);
}

#[test]
fn sets_every_field() {
    let (index, series) = read();
    let entry = index
        .mods
        .iter()
        .find(|m| m.id == "every-field")
        .expect("the entry every-field");

    let Entry {
        id: _,
        name: _,
        game: _,
        requires,
        authors: _,
        author_links,
        version,
        released,
        updated,
        added: _,
        kind: _,
        status: _,
        description,
        translations,
        links,
        downloads,
        recipe: _,
        version_recipes,
        copy_to_root,
        extends,
        provides,
        cover,
        standalone,
        requires_game,
        tags,
        featured,
        worlds,
        root,
        save_dirs,
        cover_from,
        variants,
        min_app_version,
        // Not published.
        license_note: _,
    } = entry;
    all_set!("entry": requires, author_links, version, released, updated, description,
        translations, downloads, version_recipes, copy_to_root, extends, provides, cover,
        standalone, requires_game, tags, featured, worlds, root, save_dirs, cover_from, variants,
        min_app_version);

    let Translation { description } = &translations["de"];
    all_set!("translation": description);

    let Links {
        keenwiki,
        pckf,
        keenmodding,
        homepage,
    } = links;
    all_set!("links": keenwiki, pckf, keenmodding, homepage);

    let Download {
        version,
        url: _,
        sha256: _,
        size: _,
        recipe,
        programs,
        fingerprint,
        parts,
    } = &downloads[0];
    all_set!("download": version, recipe, programs, fingerprint, parts);
    // Their fields are all required; a new one may not be.
    let Fingerprint {
        sha256: _,
        files: _,
    } = fingerprint.as_ref().unwrap();
    let Part {
        url: _,
        sha256: _,
        size: _,
    } = &parts["hard"];

    let Worlds {
        new: _,
        play: _,
        files: _,
        seed,
        options,
    } = worlds.as_ref().unwrap();
    all_set!("worlds": seed, options);
    let Seed {
        arg: _,
        max: _,
        read,
    } = seed.as_ref().unwrap();
    all_set!("seed": read);
    let SeedRead { file: _, after: _ } = read.as_ref().unwrap();
    let WorldOption {
        id: _,
        arg: _,
        kind: _,
        min,
        max,
        default,
        label: _,
    } = options
        .iter()
        .find(|o| o.kind == OptionKind::Number)
        .unwrap();
    all_set!("option": min, max, default);

    let SaveDir {
        dir: _,
        name: _,
        old_root,
        translations,
    } = &save_dirs[0];
    all_set!("saveDir": old_root, translations);
    let SaveDirTranslation { name: _ } = &translations["de"];
    let CoverFrom { dir: _, patch: _ } = cover_from.as_ref().unwrap();

    let Variant {
        id: _,
        default,
        name: _,
        description,
        translations,
        archive,
        root,
        recipe,
        copy_to_root,
        files,
        cover,
        fingerprint,
    } = &variants[0];
    all_set!("variant": default, description, translations, archive, root, recipe,
        copy_to_root, files, cover, fingerprint);
    let VariantTranslation {
        name: _,
        description,
    } = &translations["de"];
    all_set!("variant translation": description);

    let Series {
        id: _,
        name: _,
        description,
        translations,
        keenwiki,
        episodes,
        bonus,
    } = &series[0];
    all_set!("series": description, translations, keenwiki, episodes, bonus);
    let SeriesTranslation {
        name: _,
        description,
    } = &translations["de"];
    all_set!("series translation": description);
    let (mut mod_id, mut game, mut title, mut number) = (false, false, false, false);
    for SeriesPart {
        mod_id: m,
        game: g,
        title: t,
        number: n,
    } in episodes.iter().chain(bonus)
    {
        mod_id |= m.is_some();
        game |= g.is_some();
        title |= t.is_some();
        number |= n.is_some();
    }
    all_set!("series part": mod_id, game, title, number);
}

#[test]
fn has_every_value() {
    let (index, _) = read();
    let mods = &index.mods;
    every!(
        mods.iter().map(|m| &m.kind),
        Kind {
            Episode,
            Levelpack,
            Conversion
        }
    );
    every!(
        mods.iter().map(|m| &m.status),
        Status {
            Complete,
            Alpha,
            Beta,
            Abandoned
        }
    );
    let recipes = mods.iter().flat_map(|m| {
        let worlds = m.worlds.iter().flat_map(|w| [&w.new, &w.play]);
        m.recipes()
            .chain(m.downloads.iter().filter_map(|d| d.recipe.as_ref()))
            .chain(m.variants.iter().filter_map(|v| v.recipe.as_ref()))
            .chain(worlds)
    });
    every!(
        recipes,
        Recipe {
            Patch,
            Program,
            Batch,
            Episode
        }
    );
    let options = mods
        .iter()
        .flat_map(|m| m.worlds.iter().flat_map(|w| &w.options))
        .map(|o| &o.kind);
    every!(options, OptionKind { Flag, Number });
}
