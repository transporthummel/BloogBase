//! Tests of [`super`], among them those of everything installed.

use std::path::{Path, PathBuf};

use super::*;
use crate::catalog::{self, Engine, Game};
use crate::insight::maps::has_world_map;
use crate::insight::save_names::{level_names, names_in};
use crate::new_levels::galaxy::tests::{TestMap, map_files};
use crate::new_levels::map::tests::map_file;
use crate::profiles::{Layers, ModLayer};
use crate::recipe::Recipe;
use crate::source::testutil::write_folder;

/// [`super::read`] from the folders alone.
fn read(
    game: &'static Game,
    layers: &Layers,
    own_files: bool,
    world: Option<&Recipe>,
    version: Option<&'static str>,
) -> Result<Insight> {
    super::read(&Opened::from_folders(
        game,
        layers.clone(),
        own_files,
        world.cloned(),
        version,
    ))
}

/// A mod's files over a game copy's.
pub(in crate::insight) fn layers(
    root: &Path,
    own: &[(&str, &[u8])],
    game: &[(&str, &[u8])],
    patch: &str,
) -> Layers {
    write_folder(&root.join("own"), own);
    write_folder(&root.join("game"), game);
    Layers {
        lower: Some(root.join("game")),
        upper: PathBuf::new(),
        mod_layer: Some(ModLayer {
            files: root.join("own"),
            base: None,
            recipe: Recipe::Patch {
                patcher: "PATCH.EXE".into(),
                patch: patch.into(),
                args: Vec::new(),
            },
            save_dirs: Vec::new(),
        }),
    }
}

pub(in crate::insight) fn map(n: u16, tile: u16, name: &'static str) -> TestMap {
    TestMap {
        n,
        width: 2,
        height: 1,
        planes: [vec![tile, 2], vec![0, 0], vec![0, 0]],
        name,
    }
}

/// Number, kind, name and change of each level.
type Row<'a> = (u8, LevelKind, Option<&'a str>, Option<LevelChange>);
fn rows(insight: &Insight) -> Vec<Row<'_>> {
    let row = |l: &'_ LevelInfo| (l.number, l.kind, l.change);
    insight
        .levels
        .iter()
        .map(|l| (row(l).0, row(l).1, l.name.as_deref(), row(l).2))
        .collect()
}

#[test]
fn galaxy_levels_by_name_and_what_changed() {
    let tmp = tempfile::tempdir().unwrap();
    let world = || TestMap {
        planes: [vec![1, 2], vec![0, 0], vec![0xC001, 0xC002]],
        ..map(0, 1, "ShadowLands")
    };
    let (old_head, old) = map_files(&[world(), map(1, 1, "Border Village")]);
    let (head, new) = map_files(&[
        world(),
        map(1, 9, "Border Village"),
        map(2, 1, "Slug Village"),
        map(19, 1, "HighScores"),
    ]);
    let pat = "%ext ck4\n%version 1.4\n%maphead MAPHEAD.CK4\n\
               # Created with Abiathar v2.11.3 by Fleexy\n\
               %level.name 1\nThe Attic\n\n%level.entry 1\nKeen climbs\\n\nup the ladder\n\n\
               %patch $10 \"Press a key\" $00\n%patch $20 \"STORY.CK4\"\n%patch $30 $90\n%end\n";
    let layers = layers(
        tmp.path(),
        &[
            ("MAPHEAD.CK4", &head),
            ("GAMEMAPS.CK4", &new),
            ("MOD.PAT", pat.as_bytes()),
        ],
        &[("MAPHEAD.CK4", &old_head), ("GAMEMAPS.CK4", &old)],
        "MOD.PAT",
    );
    let insight = read(catalog::game("keen4").unwrap(), &layers, false, None, None).unwrap();
    use {LevelChange::*, LevelKind::*};
    assert_eq!(
        rows(&insight),
        [
            (0, WorldMap, Some("ShadowLands"), Some(Same)),
            (1, Level, Some("The Attic"), Some(New)),
            (2, Level, Some("Slug Village"), Some(New)),
            (19, Scene, Some("HighScores"), Some(New)),
        ]
    );
    assert_eq!(
        insight.levels[1].entry.as_deref(),
        Some("Keen climbs up the ladder")
    );
    assert_eq!(insight.texts, ["Press a key"]);
    assert_eq!(insight.patches, 3);
    assert_eq!((insight.known_patches.len(), insight.other_patches), (0, 1));
    assert_eq!(insight.tool.as_deref(), Some("Abiathar 2.11.3"));
}

/// As Skater Squirrel, whose levels follow each other.
#[test]
fn level_0_without_a_world_map_is_a_level() {
    let tmp = tempfile::tempdir().unwrap();
    let (head, maps) = map_files(&[map(0, 1, "Meadow"), map(1, 1, "Garden")]);
    let layers = layers(
        tmp.path(),
        &[("MAPHEAD.CK4", &head), ("GAMEMAPS.CK4", &maps)],
        &[],
        "MISSING.PAT",
    );
    let game = catalog::game("keen4").unwrap();
    let insight = read(game, &layers, false, None, None).unwrap();
    let kinds: Vec<_> = insight.levels.iter().map(|l| (l.number, l.kind)).collect();
    assert_eq!(kinds, [(0, LevelKind::Level), (1, LevelKind::Level)]);

    let own = tmp.path().join("own");
    let names = |id: &str| {
        let game = catalog::game(id).unwrap();
        names_in(game, &Recipe::Episode, &[&own], None, None)
            .into_iter()
            .map(|l| (l.number, l.name, l.world_map))
            .collect::<Vec<_>>()
    };
    let row = |n, name: &str| (n, Some(name.to_string()), false);
    assert_eq!(names("keen4"), [row(0, "Meadow"), row(1, "Garden")]);
    // Nothing to read: a world map, as in the game.
    assert_eq!(names("keen5"), []);
}

/// The mods of the development build whose level 0 is no world map.
///
/// `cargo test --lib insight::report::tests::installed_without -- --ignored --nocapture`
#[test]
#[ignore = "needs installed mods"]
fn installed_without_a_world_map() {
    let (_tmp, db) = stored::tests::dev_data();
    let ids = stored::tests::profile_ids(&db);
    for id in &ids {
        let opened = Opened::new(&db, id, None).unwrap();
        if opened.game.engine != Engine::Galaxy {
            continue;
        }
        let maps = opened.maps();
        let Some((_, zero)) = maps.get(&0) else {
            eprintln!("{id}: no level 0 among {} levels", maps.len());
            continue;
        };
        let info = zero.planes.get(2).map(Vec::as_slice).unwrap_or_default();
        let keen: Vec<_> = (1..=3).filter(|v| info.contains(v)).collect();
        let names: Vec<_> = level_names(&db, id)
            .unwrap()
            .into_iter()
            .filter(|l| l.number == 0 && !l.world_map)
            .map(|l| (l.dir, l.name))
            .collect();
        let world_map = has_world_map(opened.game, &maps);
        if !world_map || !names.is_empty() {
            let starts = insight(&db, id, None)
                .unwrap()
                .levels
                .iter()
                .any(|l| l.number == 0 && l.playable);
            eprintln!(
                "{id}: entrances {world_map}, Keen {keen:?}, starts {starts}, \
                 level 0 in saves {names:?}"
            );
            assert!(!(world_map && starts), "{id}: starts the world map");
        }
    }
    eprintln!("{} profiles", ids.len());
}

/// The level each save of the development build's profiles is in.
///
/// `cargo test --lib insight::report::tests::installed_saves -- --ignored --nocapture`
#[test]
#[ignore = "needs installed mods"]
fn installed_saves() {
    let (_tmp, db) = stored::tests::dev_data();
    let ids = stored::tests::profile_ids(&db);
    for id in ids {
        let saves = crate::saves::list(&db, &id).unwrap();
        if saves.is_empty() {
            continue;
        }
        let at = std::time::Instant::now();
        let names = level_names(&db, &id).unwrap();
        eprintln!("{id}: {} names in {:?}", names.len(), at.elapsed());
        for s in saves {
            let level = s.details.and_then(|d| d.level);
            let dir = s.file.rsplit_once('/').map(|(d, _)| d);
            let name = names
                .iter()
                .find(|l| Some(u16::from(l.number)) == level && l.dir.as_deref() == dir);
            eprintln!(
                "  {} {level:?} {:?}",
                s.file,
                name.map(|l| (&l.name, l.world_map))
            );
        }
    }
}

#[test]
fn vorticons_levels_have_numbers_only() {
    let tmp = tempfile::tempdir().unwrap();
    let a = map_file(2, 1, &[1, 2], &[0, 0]);
    let b = map_file(2, 1, &[3, 2], &[0, 0]);
    let layers = layers(
        tmp.path(),
        &[
            ("LEVEL01.CK1", &b),
            ("LEVEL17.CK1", &a),
            ("LEVEL80.CK1", &a),
        ],
        &[
            ("LEVEL01.CK1", &a),
            ("LEVEL02.CK1", &a),
            ("LEVEL80.CK1", &a),
        ],
        "MISSING.PAT",
    );
    let insight = read(catalog::game("keen1").unwrap(), &layers, false, None, None).unwrap();
    use {LevelChange::*, LevelKind::*};
    assert_eq!(
        rows(&insight),
        [
            (1, Level, None, Some(New)),
            (2, Level, None, Some(Same)),
            (17, Level, None, Some(New)),
            (80, WorldMap, None, Some(Same)),
        ]
    );
}

#[test]
fn levels_left_over_of_the_game_are_not_the_mods() {
    let tmp = tempfile::tempdir().unwrap();
    let a = map_file(2, 1, &[1, 2], &[0, 0]);
    let b = map_file(2, 1, &[3, 2], &[0, 0]);
    // Leads to level 6 and, blocked, to 7.
    let world = map_file(2, 1, &[1, 2], &[6, 0x8007]);
    let old = map_file(2, 1, &[1, 2], &[1, 6]);
    let layers = layers(
        tmp.path(),
        // Level 9 may be a secret.
        &[
            ("LEVEL06.CK1", &b),
            ("LEVEL09.CK1", &b),
            ("LEVEL80.CK1", &world),
        ],
        &[
            ("LEVEL01.CK1", &a),
            ("LEVEL06.CK1", &a),
            ("LEVEL07.CK1", &a),
            ("LEVEL80.CK1", &old),
            ("LEVEL81.CK1", &a),
        ],
        "MISSING.PAT",
    );
    let game = catalog::game("keen1").unwrap();
    let insight = read(game, &layers, false, None, None).unwrap();
    let listed: Vec<u8> = insight.levels.iter().map(|l| l.number).collect();
    assert_eq!(listed, [6, 7, 9, 80, 81]);
    // Nor drawn or counted.
    let opened = Opened::from_folders(game, layers, false, None, None);
    assert_eq!(opened.level_numbers(), listed);
    let counted: Vec<u8> = opened.program().unwrap().levels.into_keys().collect();
    assert_eq!(counted, [6, 7, 9, 80]);
}

#[test]
fn a_game_has_nothing_to_compare_with() {
    let tmp = tempfile::tempdir().unwrap();
    write_folder(
        tmp.path(),
        &[("LEVEL01.CK1", &map_file(2, 1, &[1, 2], &[0, 0]))],
    );
    let layers = Layers {
        lower: Some(tmp.path().to_path_buf()),
        upper: PathBuf::new(),
        mod_layer: None,
    };
    let insight = read(catalog::game("keen1").unwrap(), &layers, false, None, None).unwrap();
    assert_eq!(rows(&insight), [(1, LevelKind::Level, None, None)]);
    assert_eq!(insight.contents, None);
}

#[test]
fn a_generated_world_has_its_own_levels() {
    let tmp = tempfile::tempdir().unwrap();
    let (game, files) = (tmp.path().join("game"), tmp.path().join("mod"));
    let state = tmp.path().join("state");
    let (a, b) = (
        map_file(2, 1, &[1, 2], &[0, 0]),
        map_file(3, 1, &[1, 2, 3], &[0, 0, 0]),
    );
    write_folder(&game, &[("LEVEL01.CK3", &a), ("LEVEL80.CK3", &a)]);
    write_folder(&files, &[("PLAY.BAT", b"GEN\r\n")]);
    write_folder(&state, &[("LEVEL01.CK3", &b), ("PATCH.PAT", b"%end\n")]);
    let layers = Layers {
        lower: Some(game),
        upper: state,
        mod_layer: Some(ModLayer {
            files,
            base: None,
            recipe: Recipe::Batch {
                file: "PLAY.BAT".into(),
            },
            save_dirs: Vec::new(),
        }),
    };
    let play = Recipe::Patch {
        patcher: "CK3PATCH.EXE".into(),
        patch: "PATCH.PAT".into(),
        args: Default::default(),
    };
    let widths = |world| {
        let game = catalog::game("keen3").unwrap();
        let insight = read(game, &layers, false, world, None).unwrap();
        let widths = insight.levels.iter().map(|l| (l.number, l.width));
        widths.collect::<Vec<_>>()
    };
    assert_eq!(widths(Some(&play)), [(1, 3), (80, 2)]);
    // Without a world played, only what the mod is played over.
    assert_eq!(widths(None), [(1, 2), (80, 2)]);
}

/// Reads every game and mod installed in the data folder of debug
/// builds. None may fail; prints what each holds, those without levels
/// first.
///
/// `cargo test --lib insight::report -- --ignored --nocapture`
#[test]
#[ignore = "needs installed mods"]
fn installed() {
    let (_tmp, db) = stored::tests::dev_data();
    let ids: Vec<(String, String)> = db
        .conn()
        .prepare(
            "SELECT p.id, COALESCE(i.game_id, m.game_id) || ' ' || COALESCE(m.name, i.label)
             FROM profiles p LEFT JOIN installs i ON i.id = p.install_id
             LEFT JOIN mods m ON m.id = p.mod_id",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let started = std::time::Instant::now();
    // Every level drawn, and how many tiles in them there are none of.
    let pictures = |id: &str| {
        let opened = Opened::new(&db, id, None).unwrap();
        let maps = opened.maps();
        if maps.is_empty() {
            return "no maps".into();
        }
        // Keen 1-3 mods may have others for each level.
        let (tiles, _) = match opened.tiles(maps.keys().next().copied()) {
            Ok(tiles) => tiles,
            Err(e) => return format!("NO TILES: {e}"),
        };
        let used = |plane: usize| -> std::collections::BTreeSet<u16> {
            maps.values()
                .filter_map(|(_, m)| m.planes.get(plane))
                .flatten()
                .copied()
                .collect()
        };
        let missing = |plane, tiles: &[Option<_>]| {
            let used = used(plane);
            let none = |t: &&u16| tiles.get(usize::from(**t)).is_none_or(Option::is_none);
            used.iter().filter(none).count() * 100 / used.len().max(1)
        };
        let behind = missing(0, &tiles.background);
        let over = match opened.game.engine {
            Engine::Vorticons => 0,
            _ => missing(1, &tiles.foreground),
        };
        let undrawn = maps
            .keys()
            .filter(|&&n| n < 3 && opened.draw(n, |_, _, _| ()).is_none());
        format!(
            "{behind}% and {over}% of its tiles missing, {} undrawn, {}",
            undrawn.count(),
            match crate::insight::pictures::graphics(&db, id, None).unwrap() {
                g if g.sprites.is_none() => "NO SPRITES".into(),
                g => {
                    let count = |s: Option<crate::insight::pictures::Sheet>| {
                        s.map(|s| format!("{}/{}", s.shown, s.total))
                            .unwrap_or_default()
                    };
                    format!(
                        "pictures {} sprites {}",
                        count(g.pictures),
                        count(g.sprites)
                    )
                }
            }
        )
    };
    let describe = |id: &str, label: &str| {
        let at = std::time::Instant::now();
        let i = match insight(&db, id, None) {
            Ok(i) => i,
            Err(e) => return Err(format!("{label}: {e}")),
        };
        let count = |c| i.levels.iter().filter(|l| l.change == Some(c)).count();
        for l in i.levels.iter().filter(|l| l.kind != LevelKind::Level) {
            assert!(!l.off_map, "{label}: {} is no level", l.number);
        }
        Ok((
            i.levels.len(),
            format!(
                "{label} [{id}]: {:?} {} off the map {:?} {} levels, {} playable {} new {} changed {} same, title {:?}, \
                 {} texts, {} patches ({} others) {:?}, {:?}, {}, {:?}",
                i.sounds
                    .map(|s| (s.sounds.own, s.sounds.total, s.music.own, s.music.total)),
                {
                    let t = crate::insight::things::things(&db, id, None).unwrap();
                    let count = |list: &[crate::insight::things::Thing]| {
                        // Without Keen, who is in no list of levels.
                        let list = list.iter().filter(|t| !t.levels.is_empty());
                        let without = list.clone().filter(|t| t.image.is_none()).count();
                        format!("{} ({without} without a picture)", list.count())
                    };
                    format!("enemies {} items {}", count(&t.enemies), count(&t.items))
                },
                i.levels
                    .iter()
                    .filter(|l| l.off_map)
                    .map(|l| l.number)
                    .collect::<Vec<_>>(),
                i.levels.len(),
                i.levels.iter().filter(|l| l.playable).count(),
                count(LevelChange::New),
                count(LevelChange::Changed),
                count(LevelChange::Same),
                i.new_title,
                i.texts.len(),
                i.patches,
                i.other_patches,
                i.known_patches
                    .iter()
                    .map(|k| k.name.en.as_str())
                    .collect::<Vec<_>>(),
                i.tool,
                pictures(id),
                at.elapsed()
            ),
        ))
    };
    // Half the processors, so the computer stays usable.
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: Vec<_> = std::thread::scope(|s| {
        let work = || {
            let mut done = Vec::new();
            while let Some((id, label)) =
                ids.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
            {
                done.push(describe(id, label));
            }
            done
        };
        let running: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        running
            .into_iter()
            .flat_map(|t| t.join().unwrap())
            .collect()
    });
    let (lines, failed): (Vec<_>, Vec<_>) = results.into_iter().partition(Result::is_ok);
    let mut lines: Vec<(usize, String)> = lines.into_iter().flatten().collect();
    lines.sort();
    for (_, line) in &lines {
        eprintln!("{line}");
    }
    eprintln!("{} in {:?}", lines.len(), started.elapsed());
    let failed: Vec<String> = failed.into_iter().filter_map(Result::err).collect();
    assert!(failed.is_empty(), "{failed:#?}");
}
