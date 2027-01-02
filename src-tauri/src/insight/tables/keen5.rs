//! Keen 5.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[ENEMIES],
    items: ITEMS,
    places: &[PLACES],
    sounds: SOUNDS,
    music: MUSIC,
    first_sprite: 102,
    sprites: 346,
    list: List {
        at: 0xF4C6,
        first: [0x146, 0x170],
        last: 254,
    },
    tiles: &[(1512, 2952)],
    head_file: Some("MAPHEAD.CK5"),
    ..GALAXY
};

pub const ENEMIES: &[Kind] = &[
    kind("Sparky", 366, [&[4], &[5], &[6]]),
    kind("Shikadi Mine", 380, [&[7], &[8], &[9]]),
    kind(
        "Slicestar",
        385,
        [&[10, 19, 22], &[11, 20, 23], &[12, 21, 24]],
    ),
    kind("Robo Red", 387, [&[13], &[14], &[15]]),
    kind("Spirogrip", 393, [&[16], &[17], &[18]]),
    kind("Little Ampton", 405, [&[42], &[43], &[44]]),
    kind("Volte-Face", 417, [&[71], &[72], &[73]]),
    kind("Shelley", 428, [&[74], &[75], &[76]]),
    kind("Spindred", 424, [&[77], &[78], &[79]]),
    kind("Shikadi Master", 304, [&[88], &[89], &[90]]),
    kind("Shikadi", 320, [&[99], &[100], &[101]]),
    kind("Shockshund", 337, [&[102], &[103], &[104]]),
    kind("Sphereful", 358, [&[105], &[106], &[107]]),
    kind(
        "laser",
        236,
        [&[45, 46, 47, 48], &[49, 50, 51, 52], &[53, 54, 55, 56]],
    ),
    one("Korath", 294, &[124]),
];

const ITEMS: &[Kind] = &[
    one("points100", 210, &[61]),
    one("points200", 212, &[62]),
    one("points500", 214, &[63]),
    one("points1000", 216, &[64]),
    one("points2000", 218, &[65]),
    one("points5000", 220, &[66]),
    one("extraLife", 222, &[67]),
    one("raygun", 233, &[68, 69]),
    one("redGem", 224, &[57]),
    one("yellowGem", 226, &[58]),
    one("blueGem", 228, &[59]),
    one("greenGem", 230, &[60]),
    one("keycard", 207, &[70]),
];

pub const PLACES: &[Place] = &[
    // Keen
    place(&[1], 108, [0, -241], 1),
    place(&[2], 116, [0, -241], 1),
    // Keen on the world map
    place(&[3], 244, [0, 0], 1),
    // platform
    place(
        &[27, 28, 29, 30, 32, 35, 36, 37, 38, 39, 40],
        446,
        [0, 0],
        0,
    ),
    up_to(0, place(&[33], 446, [0, 0], 0)),
    up_to(1, place(&[34], 446, [0, 0], 0)),
    place(&[80, 81, 82, 83, 84, 85, 86, 87], 422, [64, 64], 0),
    // Sparky
    place(&[4, 5, 6], 366, [0, -256], 0),
    // Shikadi Mine
    place(&[7, 8, 9], 378, [0, -497], 0),
    // Its eye, which the game draws on it.
    place(&[7, 8, 9], 379, [256, -497 + 208], 2),
    // Slicestar
    place(&[10, 19, 22, 11, 20, 23, 12, 21, 24], 385, [0, 0], 2),
    // Robo Red
    place(&[13, 14, 15], 387, [0, -1024], 0),
    // Spirogrip
    place(&[16, 17, 18], 393, [0, -256], 0),
    // Little Ampton
    place(&[42, 43, 44], 405, [0, -128], 0),
    // Volte-Face
    place(&[71, 72, 73], 417, [0, 0], 2),
    // Shelley
    place(&[74, 75, 76], 428, [0, 0], 0),
    // Spindred
    place(&[77, 78, 79], 424, [0, -128], 0),
    // Shikadi Master
    place(&[88, 89, 90], 304, [0, -384], 0),
    // Shikadi
    place(&[99, 100, 101], 320, [0, -256], 0),
    // Shockshund
    place(&[102, 103, 104], 339, [0, -128], 0),
    // Sphereful
    place(&[105, 106, 107], 358, [0, -256], 1),
    // The stars around it
    place(&[105, 106, 107], 362, [384, 128], 0),
    place(&[105, 106, 107], 362, [0, 128], 0),
    place(&[105, 106, 107], 362, [0, -256], 2),
    place(&[105, 106, 107], 362, [384, -256], 2),
    // laser
    place(
        &[45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56],
        236,
        [0, 0],
        0,
    ),
    // Korath
    place(&[124], 294, [0, -128], 0),
];

const MUSIC: &[&str] = &[
    "Came In",
    "Armageddon Machine",
    "High Scores",
    "Snooping",
    "Bagpipes",
    "Wednesday on the Beach",
    "Unknown",
    "Security Center",
    "Help",
    "Be Sphereful With My Diamonds",
    "Make It Tighter",
    "Omegamatic",
    "Fanfare",
    "Quantum Explosion Dynamo",
];

const SOUNDS: &str = "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd mineExplodes \
     slicestarBounces pogojumpsnd gotbonussnd ammo drop - wldentersnd lvldonesnd \
     wldblocksnd bumpheadsnd highBounce extramansnd cardDoor gem plummetsnd switch - \
     keendiesnd - shothit - spirogripGrabs spindredBounces enemyShoots enemyShotHits \
     amptonWalks amptonWalks2 amptonHit statusShow statusHide shelleyExplodes \
     spindredTurns masterAttack masterSparks shikadiAttack teleportsnd shockshundBarks \
     flagSpins flagLands shockballBursts paddleKeen paddleWall paddleOther paddleLost \
     paddleWon - fuseBursts gameoversnd gameOver2 getcardsnd - fuseLanding \
     sparkyCharges spherefulBounces dooropensnd spirogripFlies - elevatorDoor";
