//! Keen 6.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[ENEMIES],
    items: ITEMS,
    places: &[PLACES],
    sounds: SOUNDS,
    music: MUSIC,
    first_sprite: 46,
    sprites: 390,
    list: List {
        at: 0xE952,
        first: [0x68, 0x92],
        last: 254,
    },
    // The demos have fewer.
    tiles: &[(2376, 2736), (1296, 2736)],
    head_file: Some("MAPHEAD.CK6"),
    ..GALAXY
};

const ENEMIES: &[Kind] = &[
    kind("Bloog", 342, [&[4], &[5], &[6]]),
    one("Blooglet", 351, &[7, 8, 9, 10, 11, 12, 13, 14]),
    kind("Fleex", 239, [&[18], &[19], &[20]]),
    kind("Bobba", 402, [&[41], &[42], &[43]]),
    kind("Nospike", 298, [&[47], &[48], &[49]]),
    kind("Gik", 387, [&[50], &[51], &[52]]),
    kind("Orbatrix", 329, [&[70], &[71], &[72]]),
    kind("Bipship", 269, [&[73], &[74], &[75]]),
    kind("Flect", 317, [&[76], &[77], &[78]]),
    kind("Blorb", 399, [&[79], &[80], &[81]]),
    kind("Ceilick", 246, [&[82], &[83], &[84]]),
    kind("Blooguard", 254, [&[85], &[86], &[87]]),
    kind("Babobba", 285, [&[102], &[103], &[104]]),
    one("laser", 176, &[53, 54, 55, 56]),
    one("Molly", 433, &[21, 22, 23, 24]),
];

const ITEMS: &[Kind] = &[
    one("points100", 150, &[61]),
    one("points200", 152, &[62]),
    one("points500", 154, &[63]),
    one("points1000", 156, &[64]),
    one("points2000", 158, &[65]),
    one("points5000", 160, &[66]),
    one("extraLife", 162, &[67]),
    one("raygun", 173, &[68, 69]),
    one("redGem", 164, &[57]),
    one("yellowGem", 166, &[58]),
    one("blueGem", 168, &[59]),
    one("greenGem", 170, &[60]),
    one("sandwich", 182, &[100]),
    one("rope", 183, &[99]),
    one("passcard", 435, &[101]),
];

const PLACES: &[Place] = &[
    // Keen
    place(&[1], 52, [0, -241], 1),
    place(&[2], 60, [0, -241], 1),
    // Keen on the world map
    place(&[3], 186, [0, 0], 1),
    // platform, and what shows where it goes
    place(
        &[27, 28, 29, 30, 32, 35, 36, 37, 38, 39, 40],
        424,
        [0, 0],
        0,
    ),
    up_to(0, place(&[33], 424, [0, 0], 0)),
    up_to(1, place(&[34], 424, [0, 0], 0)),
    place(&[36], 425, [256, 256], 0),
    place(&[37], 426, [256, 256], 0),
    place(&[38], 427, [256, 256], 0),
    place(&[39], 428, [256, 256], 0),
    // Grabbiter, satellite and rocket on the world map
    place(&[88], 217, [0, 0], 2),
    place(&[89], 213, [0, 0], 2),
    place(&[105], 210, [0, 0], 3),
    // Bloog
    place(&[4, 5, 6], 342, [0, -512], 0),
    // Blooglet
    place(&[7, 11], 351, [0, -128], 0),
    place(&[8, 12], 360, [0, -128], 0),
    place(&[9, 13], 369, [0, -128], 0),
    place(&[10, 14], 378, [0, -128], 0),
    // Fleex
    place(&[18, 19, 20], 239, [0, -640], 0),
    // Bobba
    place(&[41, 42, 43], 406, [0, -512], 0),
    // Nospike
    place(&[47, 48, 49], 298, [0, -384], 0),
    // Gik
    place(&[50, 51, 52], 387, [0, 0], 0),
    // Orbatrix
    place(&[70, 71, 72], 335, [0, -384], 0),
    // Bipship
    place(&[73, 74, 75], 269, [0, -384], 0),
    // Flect
    place(&[76, 77, 78], 319, [0, -256], 0),
    // Blorb
    place(&[79, 80, 81], 399, [0, -128], 0),
    // Ceilick
    place(&[82, 83, 84], 248, [0, 0], 0),
    // Blooguard
    place(&[85, 86, 87], 254, [0, -640], 0),
    // Babobba
    place(&[102, 103, 104], 289, [0, -512], 0),
    // laser
    place(&[53, 54, 55, 56], 176, [0, 0], 0),
    // Molly
    place(&[21, 22, 23, 24], 433, [0, -128], 0),
];

const MUSIC: &[&str] = &[
    "A World of Wonderment",
    "Brer Tar",
    "To the Future",
    "Faster",
    "Space Funk",
    "Aliens Ate My Babysitter",
    "Ominous",
    "Metal",
    "Mamba Snake",
];

const SOUNDS: &str = "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd gemDrops blorbBounces \
     pogojumpsnd gotbonussnd ammo drop - wldentersnd lvldonesnd wldblocksnd bumpheadsnd \
     - extramansnd dooropensnd gem plummetsnd switch bipSquished keendiesnd \
     bipshipExplodes shothit bobbaJumps bobbaLands - enemyShoots enemyShotHits \
     bobbaShoots - satellite statusShow statusHide gikJumps gikLands orbatrixBounces - \
     - teleportsnd shotBounces flagSpins flagLands questItem paddleKeen paddleWall \
     paddleOther paddleLost paddleWon ceilickAttack slamsnd ropeThrown rocketFlies \
     ceilickLaughs rocketStarts grabbiter stomp flames";
