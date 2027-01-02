//! What the "What's inside" page of a game or mod shows
//! (`.local/plans/mod-insight.md`, phase 1): its levels, whether the world
//! map and title screen are its own, and what its patch file says. Read from
//! the installed files when the page opens; nothing is stored.

use serde::Serialize;
use specta::Type;

use super::files::{Changes, Contents};
use super::keens::Keens;
use super::maps::{
    LevelChange, LevelKind, change, entrances, is_blank, is_leftover, is_more_scenes, is_off_map,
    kind_of,
};
use super::opened::Opened;
use super::patches::KnownPatch;
use super::sounds::{self, Sounds};
use super::stored;
use crate::covers;
use crate::db::Db;
use crate::error::Result;
use crate::new_levels;
use crate::patchfile::Files;

/// What a game or mod holds, and for a mod what it changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Insight {
    /// By number, the world map and other special maps among them; empty
    /// where they can't be read.
    pub levels: Vec<LevelInfo>,
    /// Whether the title screen is another than the game's; `None` for a
    /// game and where one of the two can't be read.
    pub new_title: Option<bool>,
    /// How much a mod changes of each kind; `None` for a game.
    pub contents: Option<Contents>,
    /// `None` where they can't be read.
    pub sounds: Option<Sounds>,
    /// The files a mod brings or changes, by kind.
    pub files: Changes,
    /// Texts its patch file writes into the game.
    pub texts: Vec<String>,
    /// How many places in the program its patch file changes.
    pub patches: u32,
    /// Those among them BloogBase knows, and how many it doesn't; texts are
    /// in neither.
    pub known_patches: Vec<KnownPatch>,
    pub other_patches: u32,
    /// The tool that wrote the patch file, "Abiathar 2.11.3".
    pub tool: Option<String>,
    /// The folders of the whole games a mod's own menu starts, those that are
    /// there: this is the first one's, or the one asked for as a variant.
    /// Empty for all other mods.
    pub parts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LevelInfo {
    pub number: u8,
    pub kind: LevelKind,
    /// As the game shows it, else as the level editor has it. Keen 1-3
    /// have none.
    pub name: Option<String>,
    /// What a mod's patch file has the game say on entering it.
    pub entry: Option<String>,
    /// In tiles.
    pub width: u16,
    pub height: u16,
    /// Against the game copy and the mod it's played over; `None` for a
    /// game and where there is nothing to compare with.
    pub change: Option<LevelChange>,
    /// Whether no world map leads to it: a secret, or nothing the player
    /// gets to see. `false` where that can't be told.
    pub off_map: bool,
    /// Whether it can be started on its own (Keen 1-6).
    pub playable: bool,
    /// Who can play it then, where the mod's menu asks.
    pub characters: Vec<String>,
}

/// What the profile's game or mod holds, as `variant` of it, or the one
/// played.
pub fn insight(db: &Db, profile_id: &str, variant: Option<&str>) -> Result<Insight> {
    let opened = Opened::new(db, profile_id, variant)?;
    let mut insight = read(&opened)?;
    if let Some(id) = &opened.mod_id
        // A launcher's root holds no title screen of its own.
        && (!opened.parts.is_empty() || crate::mods::cover_from(db, id)?.is_none())
    {
        insight.new_title = covers::title_changed(
            opened.game,
            opened.version_id.as_deref(),
            opened.cover_program.as_deref(),
            &opened.layers,
        );
    }
    insight.parts = opened.parts.clone();
    let run = match opened.parts.is_empty() {
        // A mod's generator takes no level to start.
        true if opened.worlds => None,
        true => stored::any_level(opened.game, &opened.layers, opened.own_files),
        false => opened.start.clone(),
    };
    if let Some(run) = run {
        mark_playable(&mut insight.levels, &opened, &run);
    }
    Ok(insight)
}

/// Says which of the `levels` start on their own, as `run` starts them.
fn mark_playable(levels: &mut [LevelInfo], opened: &Opened, run: &new_levels::Run) {
    let keens = Keens::new(opened);
    for level in levels {
        level.playable = run.shown.levels.contains(&level.number)
            && match level.kind {
                // Also level 0 of a mod without a world map.
                LevelKind::Level => keens.may_be_in(level.number),
                LevelKind::Scene => keens.start_in(level.number),
                // The run would end on going into the first level.
                LevelKind::WorldMap => false,
            };
        if level.playable {
            level.characters = run.characters(level.number);
        }
    }
}

/// [`insight`] from the folders alone, without the title screen and what can
/// be played.
fn read(opened: &Opened) -> Result<Insight> {
    let game = opened.game;
    let run = opened.run();
    let (contents, changes) = opened.changes()?;
    let sounds = opened.sounds_in(&changes.sound).map(|found| {
        let list = sounds::list(game, &found, opened.below_sounds().as_ref());
        match run.tables(opened.recipe(), &Files(&opened.dirs())) {
            Some(tables) => list.identify(tables, &found),
            None => list,
        }
    });
    let (known_patches, other_patches) = run.known_patches();
    Ok(Insight {
        levels: levels(opened),
        new_title: None,
        contents: opened.layers.mod_layer.is_some().then_some(contents),
        sounds,
        files: changes,
        texts: run.texts(),
        patches: run.count("patch"),
        known_patches,
        other_patches,
        tool: run.tool(),
        parts: Vec::new(),
    })
}

/// The levels to list: neither empty rooms nor what is left over of the game.
fn levels(opened: &Opened) -> Vec<LevelInfo> {
    let game = opened.game;
    let run = opened.run();
    let maps = opened.maps();
    let below = Some(opened.below_maps()).filter(|b| !b.is_empty());
    let entrances = entrances(game, &maps);
    let world_map = run.has_world_map(&maps);
    let scores = run.high_scores();
    let own_scenes = match run.own_program {
        true => new_levels::own_scenes(game, opened.recipe(), &Files(&opened.dirs())),
        false => None,
    };
    let kind = |n: u8| match (kind_of(game, n), own_scenes) {
        (LevelKind::WorldMap, _) if !world_map => LevelKind::Level,
        (LevelKind::Level | LevelKind::Scene, Some(scenes)) => match scenes.contains(&n) {
            true => LevelKind::Scene,
            false => LevelKind::Level,
        },
        (LevelKind::Level, None) if Some(n) == scores => LevelKind::Scene,
        (LevelKind::Level, _) if is_more_scenes(game, &entrances, n) => LevelKind::Scene,
        (kind, _) => kind,
    };
    maps.into_iter()
        .filter(|(_, (name, map))| !is_blank(game, name.as_deref(), map))
        .map(|(n, (name, map))| LevelInfo {
            // No world map leads to the high scores, a source mod's own either.
            off_map: kind(n) == LevelKind::Level && is_off_map(game, &entrances, n),
            number: n,
            kind: kind(n),
            name: run.name_of(n, name, world_map),
            entry: run.entry(n),
            width: map.width,
            height: map.height,
            change: below.as_ref().map(|b| change(b, n, &map)),
            playable: false,
            characters: Vec::new(),
        })
        .filter(|l| {
            let left_over = |change| is_leftover(game, &entrances, l.number, change);
            Some(l.number) == scores || !l.change.is_some_and(left_over)
        })
        .collect()
}

#[cfg(test)]
pub(super) mod tests;
