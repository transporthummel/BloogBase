//! Return to the Shadowlands v1.8, a source mod built on Keen 4.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[keen4::ENEMIES, ENEMIES],
    places: &[keen4::PLACES, PLACES],
    sounds: SOUNDS,
    gone: Some(241),
    sprites: 431,
    ..keen4::TABLES
};

/// What Return to the Shadowlands has besides Keen 4's, numbered as if it had
/// all of its sprites ([`Tables::gone`]).
const ENEMIES: &[Kind] = &[
    kind("Badoing", 527, [&[36], &[37], &[38]]),
    kind("Witch Doctor", 531, [&[39], &[40], &[41]]),
    kind("Stingaru", 541, [&[89], &[106], &[107]]),
    one("Oracle Janitor", 535, &[33]),
];

/// What Return to the Shadowlands v1.8 has besides Keen 4's, measured alike.
const PLACES: &[Place] = &[
    // Badoing, hidden
    place(&[36, 37, 38], 521, [0, 0], 0),
    // Witch Doctor
    place(&[39, 40, 41], 531, [0, -256], 0),
    // Oracle Janitor
    place(&[33], 535, [0, -369], 0),
    // Stingaru
    place(&[89, 106, 107], 555, [0, -240], 0),
];

const SOUNDS: &str = "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd wormouthBite - \
     pogojumpsnd gotbonussnd ammo drop witchDoctorSearches wldentersnd lvldonesnd \
     wldblocksnd bumpheadsnd highBounce extramansnd dooropensnd gem plummetsnd switch \
     squish keendiesnd witchDoctorCharges shothit swim swim2 bounce eaterEats eaterGone \
     councilSaved lickAttack berkeloidAttack statusShow statusHide blub mineExplodes \
     spriteShoots thunder fireballLands dart burp flagSpins flagLands foot slugSlime \
     paddleKeen paddleWall paddleOther paddleLost paddleWon badoingPops stingaruJumps";
