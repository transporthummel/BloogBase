//! Operation Station Infiltration v1.4, a source mod built on Keen 5.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[keen5::ENEMIES, ENEMIES],
    places: &[keen5::PLACES, PLACES],
    // Their names aren't known.
    sounds: "",
    sprites: 436,
    ..keen5::TABLES
};

/// What Operation Station Infiltration has besides Keen 5's, named as its
/// sprites are.
const ENEMIES: &[Kind] = &[
    kind("Big Ampton", 448, [&[132], &[133], &[134]]),
    kind("Robo Blue", 460, [&[126], &[127], &[128]]),
    kind("Robo Green", 469, [&[129], &[130], &[131]]),
    kind("Robo Yellow", 482, [&[138], &[139], &[140]]),
    kind("Sparky Jr.", 496, [&[141], &[142], &[143]]),
    kind("Sparky II", 508, [&[149], &[150], &[151]]),
    kind("Sparky III", 521, [&[152], &[153], &[154]]),
    kind("Vlorg", 534, [&[135], &[136], &[137]]),
];

/// What Operation Station Infiltration v1.4 has besides Keen 5's, measured
/// alike.
const PLACES: &[Place] = &[
    // Big Ampton
    place(&[132, 133, 134], 448, [0, -640], 0),
    // Robo Blue
    place(&[126, 127, 128], 460, [0, -896], 0),
    // Robo Green
    place(&[129, 130, 131], 469, [0, -1024], 0),
    // Robo Yellow
    place(&[138, 139, 140], 482, [0, -1024], 0),
    // Sparky Jr.
    place(&[141, 142, 143], 496, [0, -288], 0),
    // Sparky II
    place(&[149, 150, 151], 508, [0, -384], 0),
    // Sparky III
    place(&[152, 153, 154], 521, [0, -256], 1),
    // Vlorg
    place(&[135, 136, 137], 534, [0, -512], 3),
    // Its eye, which the game draws on it.
    place(&[135, 136, 137], 533, [176, -512 + 176], 3),
];
