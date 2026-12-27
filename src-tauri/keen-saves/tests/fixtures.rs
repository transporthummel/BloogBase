//! Real saves made by playing. The Keen 4-6 and Keen Dreams fixtures are cut
//! after the game state: the rest of those files is level data.

use keen_saves::{
    Difficulty, Episode, ParseError, SaveInfo, SaveLayout, is_complete, mended_shadowlands, parse,
};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn keen1() {
    let info = parse(Episode::Keen1, &fixture("SAVED1.CK1")).unwrap();
    assert_eq!(
        info,
        SaveInfo {
            score: Some(123_100),
            lives: Some(4),
            ammo: Some(64),
            levels_done: Some(13),
            on_world_map: Some(true),
            ship_parts: Some(3),
            ..SaveInfo::default()
        }
    );
}

#[test]
fn keen2_and_3_have_no_ship_parts() {
    let k2 = parse(Episode::Keen2, &fixture("SAVED1.CK2")).unwrap();
    assert_eq!(
        (k2.score, k2.lives, k2.ship_parts),
        (Some(0x0004_9f98), Some(1), None)
    );
    let k3 = parse(Episode::Keen3, &fixture("SAVED1.CK3")).unwrap();
    assert_eq!(
        (k3.score, k3.lives, k3.ammo),
        (Some(503_200), Some(9), Some(49))
    );
}

#[test]
fn keen4() {
    let info = parse(Episode::Keen4, &fixture("SAVEGAM0.CK4")).unwrap();
    assert_eq!(
        info,
        SaveInfo {
            name: Some("pabba".into()),
            score: Some(48_100),
            lives: Some(13),
            ammo: Some(45),
            levels_done: Some(2),
            difficulty: Some(Difficulty::Hard),
            on_world_map: Some(false),
            level: Some(3),
            ship_parts: None,
        }
    );
}

#[test]
fn keen6() {
    let info = parse(Episode::Keen6, &fixture("SAVEGAM0.CK6")).unwrap();
    assert_eq!(info.name.as_deref(), Some("pabba"));
    assert_eq!(
        (info.score, info.lives, info.ammo, info.levels_done),
        (Some(655_700), Some(21), Some(102), Some(16))
    );
    assert_eq!(info.difficulty, Some(Difficulty::Hard));
}

#[test]
fn keen5() {
    let info = parse(Episode::Keen5, &fixture("SAVEGAM0.CK5")).unwrap();
    assert_eq!(
        info,
        SaveInfo {
            name: Some("cheesecake".into()),
            score: Some(2_200),
            lives: Some(2),
            ammo: Some(9),
            levels_done: Some(0),
            difficulty: Some(Difficulty::Hard),
            on_world_map: Some(false),
            level: Some(1),
            ship_parts: None,
        }
    );
}

#[test]
fn dreams() {
    let info = parse(Episode::Dreams, &fixture("SAVEGM0.KDR")).unwrap();
    assert_eq!(
        info,
        SaveInfo {
            name: Some("papa".into()),
            score: Some(138_700),
            lives: Some(12),
            ammo: Some(71),
            levels_done: Some(10),
            difficulty: Some(Difficulty::Hard),
            on_world_map: Some(false),
            level: Some(16),
            ship_parts: None,
        }
    );
}

#[test]
fn dreams_saves_normal_as_zero() {
    let mut data = fixture("SAVEGM0.KDR");
    data[0x62] = 0;
    let info = parse(Episode::Dreams, &data).unwrap();
    assert_eq!(info.difficulty, Some(Difficulty::Normal));
}

#[test]
fn a_level_that_cant_be_right_is_left_out() {
    let mut data = fixture("SAVEGAM0.CK4");
    let level = |data: &[u8]| parse(Episode::Keen4, data).unwrap().level;
    // The map, lives and difficulty are the last words of the game state.
    data[120..122].copy_from_slice(&500u16.to_le_bytes());
    assert_eq!(level(&data), None);
    data[120..122].copy_from_slice(&5u16.to_le_bytes());
    assert_eq!(level(&data), Some(5));
    data[124..126].copy_from_slice(&9u16.to_le_bytes());
    assert_eq!(level(&data), None);
}

#[test]
fn wrong_files_are_errors_not_panics() {
    assert_eq!(
        parse(Episode::Keen4, &fixture("SAVEGAM0.CK6")),
        Err(ParseError::BadSignature)
    );
    assert!(matches!(
        parse(Episode::Keen4, b"CK4\0"),
        Err(ParseError::TooShort { .. })
    ));
    assert!(matches!(
        parse(Episode::Keen1, &[0; 10]),
        Err(ParseError::WrongSize { .. })
    ));
    assert!(parse(Episode::Dreams, &[]).is_err());
    for len in 0..140 {
        let data = vec![0xffu8; len];
        for ep in [
            Episode::Keen1,
            Episode::Keen4,
            Episode::Keen6,
            Episode::Dreams,
        ] {
            let _ = parse(ep, &data);
        }
    }
}

#[test]
fn names_are_trimmed_and_cleaned() {
    let mut data = fixture("SAVEGAM0.CK4");
    data[8..16].copy_from_slice(b" a\x82b    ");
    data[16] = 0;
    let info = parse(Episode::Keen4, &data).unwrap();
    assert_eq!(info.name.as_deref(), Some("a\u{FFFD}b"));
    data[8] = 0;
    assert_eq!(parse(Episode::Keen4, &data).unwrap().name, None);
}

#[test]
fn episodes_from_game_ids() {
    assert_eq!(Episode::from_game_id("kdreams"), Some(Episode::Dreams));
    assert_eq!(Episode::from_game_id("keen5"), Some(Episode::Keen5));
    assert_eq!(Episode::from_game_id("doom"), None);
}

/// Foray in the Forest 2.0a, a new Expert game saved right on the world map
/// (`FITF-X.EXE /NOWAIT`, which marks the opening rocket done).
#[test]
fn foray_in_the_forest() {
    let data = fixture("SAVEGAM0.CKS");
    let info = parse(Episode::Keen4, &data).unwrap();
    assert_eq!(
        info,
        SaveInfo {
            name: Some("test".into()),
            score: Some(0),
            lives: Some(3),
            ammo: Some(3),
            levels_done: Some(0),
            difficulty: Some(Difficulty::Expert),
            on_world_map: Some(true),
            level: Some(0),
            ship_parts: None,
        }
    );

    // The classic build writes the same layout under its own extension.
    let mut classic = data.clone();
    classic[..4].copy_from_slice(b"CKC\0");
    assert_eq!(parse(Episode::Keen4, &classic).unwrap(), info);

    // A level done counts; the world map and the opening rocket don't.
    let mut later = data.clone();
    let levels = 42 + 4;
    later[levels + 2 * 5] = 3; // done and perfect
    assert_eq!(parse(Episode::Keen4, &later).unwrap().levels_done, Some(1));

    // Anything the game can't have written is refused.
    let mut odd = data.clone();
    odd[126] = 9; // difficulty
    assert_eq!(
        parse(Episode::Keen4, &odd),
        Err(ParseError::Implausible("difficulty"))
    );
    let mut odd = data.clone();
    odd[levels] = 7;
    assert_eq!(
        parse(Episode::Keen4, &odd),
        Err(ParseError::Implausible("levels"))
    );
    // Only Keen 4 knows the signature.
    assert_eq!(parse(Episode::Keen5, &data), Err(ParseError::BadSignature));
}

/// Atroxian Realm 1.4: a Normal game saved on the world map after the crash
/// site, and a Hard one saved inside the crash site (map 25).
#[test]
fn atroxian_realm() {
    let data = fixture("SAVEGAM4.CKD");
    assert_eq!(
        parse(Episode::Keen4, &data).unwrap(),
        SaveInfo {
            name: Some("map".into()),
            score: Some(700),
            lives: Some(4),
            ammo: Some(5),
            levels_done: Some(0),
            difficulty: Some(Difficulty::Normal),
            on_world_map: Some(true),
            level: Some(0),
            ship_parts: None,
        }
    );
    assert_eq!(
        parse(Episode::Keen4, &fixture("SAVEGAM1.CKD")).unwrap(),
        SaveInfo {
            name: Some("crash hard".into()),
            score: Some(0),
            lives: Some(5),
            ammo: Some(5),
            levels_done: Some(0),
            difficulty: Some(Difficulty::Hard),
            on_world_map: Some(false),
            level: Some(25),
            ship_parts: None,
        }
    );

    // A level done counts; the crash site, marked done in this save, doesn't.
    let levels = 42 + 4;
    assert_eq!(data[levels + 2 * 25], 1);
    let mut later = data.clone();
    later[levels + 2 * 3] = 1;
    assert_eq!(parse(Episode::Keen4, &later).unwrap().levels_done, Some(1));

    // Anything the game can't have written is refused.
    let mut odd = data.clone();
    odd[0x80] = 9; // difficulty
    assert_eq!(
        parse(Episode::Keen4, &odd),
        Err(ParseError::Implausible("difficulty"))
    );
    let mut odd = data.clone();
    odd[levels] = 7;
    assert_eq!(
        parse(Episode::Keen4, &odd),
        Err(ParseError::Implausible("levels"))
    );
    let mut odd = data.clone();
    odd[0x7C] = 26; // map
    assert_eq!(
        parse(Episode::Keen4, &odd),
        Err(ParseError::Implausible("map"))
    );
    assert_eq!(parse(Episode::Keen5, &data), Err(ParseError::BadSignature));
}

/// Return to the Shadowlands 1.8: a Normal game saved inside Dunesville
/// (map 1), and one saved on the world map after finishing it.
#[test]
fn return_to_the_shadowlands() {
    let data = fixture("rtts/SAVEGAM1.CK4");
    assert_eq!(
        parse(Episode::Keen4, &data).unwrap(),
        SaveInfo {
            name: Some("test22".into()),
            score: Some(800),
            lives: Some(3),
            ammo: Some(0),
            levels_done: Some(1),
            difficulty: Some(Difficulty::Normal),
            on_world_map: Some(true),
            level: Some(0),
            ship_parts: None,
        }
    );
    assert_eq!(
        parse(Episode::Keen4, &fixture("rtts/SAVEGAM0.CK4")).unwrap(),
        SaveInfo {
            name: Some("test1".into()),
            score: Some(600),
            lives: Some(3),
            ammo: Some(4),
            levels_done: Some(0),
            difficulty: Some(Difficulty::Normal),
            on_world_map: Some(false),
            level: Some(1),
            ship_parts: None,
        }
    );

    // The rocket the game starts on, marked done, doesn't count.
    let levels = 41 + 4;
    assert_eq!(data[levels + 2 * 20], 1);

    // Anything the game can't have written falls back to Keen 4's layout.
    let mut odd = data.clone();
    odd[0x7F] = 9; // difficulty
    assert_ne!(parse(Episode::Keen4, &odd).unwrap().score, Some(800));
}

/// Keen Dreams Gold Edition: Easy games, one saved on the map a new game
/// starts on (22), one later with two flower powers.
#[test]
fn keen_dreams_gold_edition() {
    assert_eq!(
        parse(Episode::Keen4, &fixture("KDGOLD0.SAV")).unwrap(),
        SaveInfo {
            name: Some("save 1".into()),
            score: Some(0),
            lives: Some(3),
            ammo: Some(0),
            levels_done: Some(0),
            difficulty: Some(Difficulty::Easy),
            on_world_map: None,
            level: Some(22),
            ship_parts: None,
        }
    );
    let data = fixture("KDGOLD2.SAV");
    assert_eq!(
        parse(Episode::Keen4, &data).unwrap(),
        SaveInfo {
            name: Some("ssave 3".into()),
            score: Some(200),
            lives: Some(3),
            ammo: Some(2),
            levels_done: Some(0),
            difficulty: Some(Difficulty::Easy),
            on_world_map: None,
            level: Some(1),
            ship_parts: None,
        }
    );

    let (levels, map, difficulty) = (54, 109, 111);
    // A level done counts, the start maps don't.
    let mut later = data.clone();
    later[levels + 3] = 1;
    later[levels + 22] = 1;
    assert_eq!(parse(Episode::Keen4, &later).unwrap().levels_done, Some(1));
    // On the maps 23-46 the score box shows the ammo instead.
    let mut night = data.clone();
    night[map] = 30;
    night[103] = 7;
    assert_eq!(parse(Episode::Keen4, &night).unwrap().ammo, Some(7));
    // Its own Keen and Grand.
    let mut own = data.clone();
    own[difficulty] = 4;
    assert_eq!(
        parse(Episode::Keen4, &own).unwrap().difficulty,
        Some(Difficulty::Keen)
    );
    own[difficulty] = 5;
    assert_eq!(
        parse(Episode::Keen4, &own).unwrap().difficulty,
        Some(Difficulty::Grand)
    );

    // Anything the game can't have written is refused.
    let mut odd = data.clone();
    odd[difficulty] = 9;
    assert_eq!(
        parse(Episode::Keen4, &odd),
        Err(ParseError::Implausible("difficulty"))
    );
    let mut odd = data.clone();
    odd[map] = 48;
    assert_eq!(
        parse(Episode::Keen4, &odd),
        Err(ParseError::Implausible("map"))
    );
    let mut odd = data.clone();
    odd[levels] = 2;
    assert_eq!(
        parse(Episode::Keen4, &odd),
        Err(ParseError::Implausible("levels"))
    );
    assert_eq!(parse(Episode::Keen5, &data), Err(ParseError::BadSignature));
}

/// The fixture up to where the levels start, with hand-made planes and
/// `objects` objects behind it: the fixtures hold no level data.
fn whole(name: &str, at: usize, objects: usize) -> Vec<u8> {
    let mut data = fixture(name);
    data.resize(at, 0);
    for words in [3u16, 50, 2] {
        data.extend((words * 2).to_le_bytes());
        data.extend((0..words).flat_map(|w| (w + 1).to_le_bytes()));
    }
    for left in (0..objects).rev() {
        let mut object = [1u8; 76];
        object[72..74].copy_from_slice(&(left as u16).to_le_bytes());
        data.extend(object);
    }
    data
}

const LEVELS: [(&str, usize); 4] = [
    ("SAVEGAM0.CK4", 128),
    ("SAVEGAM0.CK5", 130),
    ("SAVEGAM0.CK6", 132),
    ("SAVEGM0.KDR", 100),
];

#[test]
fn whole_saves_are_complete() {
    for name in ["SAVED1.CK1", "SAVED1.CK2", "SAVED1.CK3"] {
        assert!(is_complete(SaveLayout::Vorticons, &fixture(name)), "{name}");
    }
    for (name, at) in LEVELS {
        for objects in [2, 5] {
            let data = whole(name, at, objects);
            assert!(is_complete(SaveLayout::Levels { at }, &data), "{name}");
        }
    }
}

#[test]
fn every_cut_is_incomplete() {
    let k1 = fixture("SAVED1.CK1");
    assert!((0..k1.len()).all(|n| !is_complete(SaveLayout::Vorticons, &k1[..n])));
    for (name, at) in LEVELS {
        let data = whole(name, at, 4);
        for n in 0..data.len() {
            assert!(
                !is_complete(SaveLayout::Levels { at }, &data[..n]),
                "{name} cut at {n}"
            );
        }
    }
}

#[test]
fn old_bytes_after_the_end_are_fine() {
    for (name, at) in LEVELS {
        let mut data = whole(name, at, 3);
        data.extend([0xFF; 500]);
        assert!(is_complete(SaveLayout::Levels { at }, &data), "{name}");
    }
}

#[test]
fn a_wrong_layout_is_incomplete() {
    let data = whole("SAVEGAM0.CK5", 130, 3);
    assert!(!is_complete(SaveLayout::Levels { at: 144 }, &data));
}

#[test]
fn odd_lengths_dont_panic() {
    let layout = SaveLayout::Levels { at: 4 };
    for data in [&[][..], &[1], &[0xFF; 6], &[0xFF; 300]] {
        assert!(!is_complete(layout, data));
        assert!(!is_complete(SaveLayout::Vorticons, data));
    }
}

/// A QuickSave by BloogBase 1.7.0, cut after the game state like the others.
#[test]
fn a_shadowlands_quicksave_with_a_wrong_header() {
    let broken = fixture("rtts/QUICK170.CK4");
    let info = parse(Episode::Keen4, &broken).unwrap();
    assert_eq!(
        info,
        SaveInfo {
            name: Some("QUICK".into()),
            score: Some(600),
            lives: Some(3),
            ammo: Some(5),
            levels_done: Some(0),
            difficulty: Some(Difficulty::Normal),
            on_world_map: Some(false),
            level: Some(1),
            ship_parts: None,
        }
    );
    let mended = mended_shadowlands(&broken).unwrap();
    // The mod's own header has 41 bytes, and the same up to the name.
    let own = fixture("rtts/SAVEGAM0.CK4");
    assert_eq!(mended[..6], own[..6]);
    assert_eq!(mended[41..], broken[42..]);
    assert_eq!(parse(Episode::Keen4, &mended), Ok(info));

    // After another save in the slot, its header shows through instead.
    let mut later = broken.clone();
    later[..4].copy_from_slice(&[0xE3, 1, 0, b'b']);
    later[6..8].copy_from_slice(&[1, 0]);
    assert_eq!(mended_shadowlands(&later), Some(mended.clone()));

    for whole in [&mended, &own, &fixture("SAVEGAM0.CK4")] {
        assert_eq!(mended_shadowlands(whole), None);
    }
    assert_eq!(mended_shadowlands(&broken[..60]), None);
}
