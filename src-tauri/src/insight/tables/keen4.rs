//! Keen 4.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[ENEMIES],
    items: ITEMS,
    places: &[PLACES],
    keens: &[1, 2, 3, 42],
    // wetsuit
    item_places: &[place(&[35], 430, [0, -256], 0)],
    sounds: SOUNDS,
    music: MUSIC,
    first_sprite: 124,
    sprites: 397,
    list: List {
        at: 0xEE85,
        first: [0x64, 0x90],
        last: 254,
    },
    tiles: &[(1296, 2916)],
    head_file: Some("MAPHEAD.CK4"),
    ..GALAXY
};

pub const ENEMIES: &[Kind] = &[
    kind("Berkeloid", 503, [&[5], &[49], &[50]]),
    kind("Wormouth", 457, [&[7], &[51], &[52]]),
    kind("Skypest", 443, [&[8], &[45], &[46]]),
    one("Thundercloud", 498, &[9]),
    one("Inchworm", 333, &[11]),
    one("Bounder", 491, &[12]),
    kind("Blue Eagle", 367, [&[76], &[77], &[78]]),
    one("egg", 362, &[13]),
    kind("Lick", 469, [&[14], &[47], &[48]]),
    kind("Dopefish", 404, [&[15], &[87], &[88]]),
    one("Schoolfish", 421, &[16]),
    kind("Sprite", 431, [&[17], &[23], &[24]]),
    one("Treasure Eater", 338, &[18]),
    one("Mimrock", 388, &[19]),
    kind("Arachnut", 425, [&[20], &[73], &[74]]),
    one("Mad Mushroom", 325, &[21]),
    kind("Poison Slug", 315, [&[22], &[43], &[44]]),
    one("mine", 440, &[69, 70, 71, 72]),
    kind(
        "dart",
        380,
        [&[53, 54, 55, 56], &[79, 80, 81, 82], &[83, 84, 85, 86]],
    ),
    one("Council Member", 356, &[4]),
    one("Princess Lindsey", 329, &[6]),
];

const ITEMS: &[Kind] = &[
    one("points100", 227, &[61]),
    one("points200", 229, &[62]),
    one("points500", 231, &[63]),
    one("points1000", 233, &[64]),
    one("points2000", 235, &[65]),
    one("points5000", 237, &[66]),
    one("extraLife", 239, &[67]),
    // The second only if Keen has less than five shots, as in Keen 5 and 6.
    one("raygun", 251, &[68, 34]),
    one("redGem", 242, &[57]),
    one("yellowGem", 244, &[58]),
    one("blueGem", 246, &[59]),
    one("greenGem", 248, &[60]),
    one("wetsuit", 430, &[35]),
];

pub const PLACES: &[Place] = &[
    // Keen
    place(&[1], 130, [0, -241], 1),
    place(&[2], 138, [0, -241], 1),
    // Keen, swimming
    place(&[42], 311, [0, 0], 1),
    // Keen on the world map
    place(&[3], 256, [0, 0], 1),
    // The Foot
    place(&[10], 337, [0, -768], 0),
    // platform, with its jets
    place(&[27, 28, 29, 30, 32], 484, [0, 0], 0),
    place(&[27], 489, [32, 144], 0),
    place(&[27], 487, [736, 128], 0),
    place(&[28], 485, [-16, 48], 0),
    place(&[30], 485, [768, 80], 1),
    // Berkeloid
    place(&[5, 49, 50], 503, [0, -512], 0),
    // Wormouth
    place(&[7, 51, 52], 457, [0, 143], 0),
    // Skypest
    place(&[8, 45, 46], 443, [0, 0], 0),
    // Thundercloud
    place(&[9], 498, [0, 0], 2),
    // Inchworm
    place(&[11], 333, [0, 0], 2),
    // Bounder
    place(&[12], 495, [0, -128], 0),
    // Blue Eagle
    place(&[76, 77, 78], 371, [0, -241], 2),
    // egg
    place(&[13], 362, [0, -113], 2),
    // Lick
    place(&[14, 47, 48], 471, [0, 0], 2),
    // Dopefish
    place(&[15, 87, 88], 404, [0, -768], 2),
    // Schoolfish
    place(&[16], 423, [0, 0], 0),
    // Sprite
    place(&[17, 23, 24], 431, [0, 0], 0),
    // Treasure Eater
    place(&[18], 338, [0, -384], 3),
    // Mimrock
    place(&[19], 388, [0, -208], 3),
    // Arachnut
    place(&[20, 73, 74], 425, [0, -369], 0),
    // Mad Mushroom
    place(&[21], 327, [0, -241], 0),
    // Poison Slug
    place(&[22, 43, 44], 315, [0, -113], 2),
    // mine
    place(&[69, 70, 71, 72], 440, [0, 0], 0),
    // dart
    place(&[53, 79, 83], 380, [144, -48], 0),
    place(&[54, 80, 84], 384, [128, 80], 0),
    place(&[55, 81, 85], 382, [144, 0], 0),
    place(&[56, 82, 86], 386, [-48, 112], 0),
    // Council Member
    place(&[4], 356, [0, -369], 0),
    // Princess Lindsey
    place(&[6], 329, [0, -256], 0),
];

const MUSIC: &[&str] = &[
    "Shadowlands",
    "Eat Your Veggies",
    "Too Hot",
    "Slug Village",
    "Kick in the Pants",
    "Ancients",
];

const SOUNDS: &str = "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd wormouthBite - \
     pogojumpsnd gotbonussnd ammo drop - wldentersnd lvldonesnd wldblocksnd bumpheadsnd \
     highBounce extramansnd dooropensnd gem plummetsnd switch squish keendiesnd - \
     shothit swim swim2 bounce eaterEats eaterGone councilSaved lickAttack \
     berkeloidAttack statusShow statusHide blub mineExplodes spriteShoots thunder \
     fireballLands dart burp flagSpins flagLands foot slugSlime paddleKeen paddleWall \
     paddleOther paddleLost paddleWon";
