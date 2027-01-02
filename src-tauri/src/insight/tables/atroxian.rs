//! Atroxian Realm v1.4, a source mod in place of Keen 4.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[ENEMIES],
    items: ITEMS,
    places: &[PLACES],
    sounds: SOUNDS,
    first_sprite: 134,
    sprites: 397,
    tiles: &[(1386, 3204)],
    head_file: Some("MAPHEAD.CKD"),
    own_names: true,
    ..SOURCE_MOD
};

/// Of Atroxian Realm, which has none of Keen 4's. The names are KeenWiki's;
/// its source calls the Guard Drone "Krile Guardian" and the Krile Sentry
/// "Moxel".
const ENEMIES: &[Kind] = &[
    kind("Atroxian", 385, [&[76], &[77], &[78]]),
    kind("Atroxite", 484, [&[14], &[47], &[48]]),
    one("Atroxus", 414, &[15]),
    one("Axoclaw", 508, &[9]),
    kind("Axosis", 435, [&[20], &[73], &[74]]),
    one("Beetlebone", 335, &[21]),
    one("Dartfrog", 501, &[12]),
    kind("Guard Drone", 513, [&[5], &[49], &[50]]),
    kind("Hornet", 469, [&[7], &[51], &[52]]),
    one("Krile Ghost", 290, &[18]),
    kind("Krile Sentry", 441, [&[17], &[23], &[24]]),
    kind("Larvac", 325, [&[22], &[43], &[44]]),
    kind("Larvbat", 453, [&[8], &[45], &[46]]),
    one("Magmine", 343, &[11]),
    one("Splider", 403, &[19]),
    one("Moving Fireball", 450, &[70, 71, 72]),
    kind(
        "dart",
        392,
        [&[53, 54, 55, 56], &[79, 80, 81, 82], &[83, 84, 85, 86]],
    ),
    // As it starts to explode; until then it's built of tiles.
    one("Atroxian Power Grid", 366, &[4]),
    one("Cyraaun Kriuus Llquo", 364, &[38, 40]),
    one("Elder Caraanae-Augustrus Krislen", 363, &[6]),
];

const ITEMS: &[Kind] = &[
    one("points100", 237, &[61]),
    one("points200", 239, &[62]),
    one("points500", 241, &[63]),
    one("points1000", 243, &[64]),
    one("points2000", 245, &[65]),
    one("points5000", 247, &[66]),
    one("extraLife", 249, &[67]),
    // Three extra lives.
    one("3-UP Hyper Star", 340, &[69]),
    one("raygun", 261, &[68, 34]),
    one("redGem", 252, &[57]),
    one("yellowGem", 254, &[58]),
    one("blueGem", 256, &[59]),
    one("greenGem", 258, &[60]),
];

/// Of Atroxian Realm v1.4, measured alike; the darts as its `AR_DartGun`
/// shoots them. Its bridge, checkpoints and platforms aren't listed.
/// Left out is what can't be seen: where Atroxus starts to talk (39 and 87),
/// and the Atroxian Power Grid (4), which is built of tiles until it explodes.
const PLACES: &[Place] = &[
    // Keen
    place(&[1], 140, [0, -241], 1),
    place(&[2], 148, [0, -241], 1),
    // Keen on the world map
    place(&[3], 276, [0, 0], 1),
    // platform
    place(&[27, 28, 29, 30, 32], 494, [0, 0], 0),
    // bridge
    place(&[35], 440, [0, 0], 0),
    // checkpoint
    place(&[42], 298, [0, 0], 0),
    // Atroxian
    place(&[76, 77, 78], 385, [0, 0], 0),
    // Atroxite
    place(&[14, 47, 48], 484, [0, 0], 0),
    // Atroxus
    place(&[15], 414, [0, 0], 1),
    // Axoclaw
    place(&[9], 508, [0, 0], 0),
    // Axosis
    place(&[20, 73, 74], 435, [0, -384], 0),
    // Beetlebone
    place(&[21], 335, [0, -256], 0),
    // Dartfrog, sitting: it only starts with a jump where there's no floor.
    place(&[12], 501, [0, -128], 0),
    // Guard Drone
    place(&[5, 49, 50], 513, [0, -1280], 0),
    // Hornet
    place(&[7, 51, 52], 469, [0, -256], 0),
    // Krile Ghost, which can't be seen until an Axosis is near Keen.
    place(&[18], 290, [0, -768], 1),
    // Krile Sentry
    place(&[17, 23, 24], 441, [0, 0], 0),
    // Larvac
    place(&[22, 43, 44], 325, [0, -128], 0),
    // Larvbat
    place(&[8, 45, 46], 453, [0, 0], 0),
    // Magmine
    place(&[11], 343, [0, 0], 0),
    // Splider
    place(&[19], 403, [0, -256], 0),
    // Moving Fireball
    place(&[70, 71, 72], 450, [0, 0], 0),
    // dart
    place(&[53, 79, 83], 392, [128, 0], 0),
    place(&[54, 80, 84], 396, [0, 64], 0),
    place(&[55, 81, 85], 390, [128, 0], 0),
    place(&[56, 82, 86], 394, [0, 64], 0),
    // Cyraaun Kriuus Llquo
    place(&[38, 40], 364, [0, 0], 0),
    // Elder Caraanae-Augustrus Krislen
    place(&[6], 363, [0, 0], 0),
];

const SOUNDS: &str = "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd - larvacSlime \
     pogojumpsnd gotbonussnd ammo drop atroxianGrounded wldentersnd lvldonesnd \
     wldblocksnd bumpheadsnd dartfrogJumps extramansnd dooropensnd gem plummetsnd \
     gunclick axosisSquished keendiesnd atroxusBombExplodes shothit atroxusCharges \
     checkpoint krileGuardianThrows growl krileGhostAttack generatorExplodes \
     atroxiteAttack magmineExplodes statusShow statusHide splider atroxusBombDrops \
     hornetAttack axoclawShoots atroxiteStunned dart beetleboneJumps flagSpins \
     flagLands sentryShoots sentryShotHits paddleKeen paddleWall paddleOther paddleLost \
     paddleWon";
