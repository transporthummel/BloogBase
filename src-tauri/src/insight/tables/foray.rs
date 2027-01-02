//! Foray in the Forest v2.0, a source mod in place of Keen 4.

use super::*;

pub const TABLES: Tables = Tables {
    enemies: &[ENEMIES],
    items: ITEMS,
    places: &[PLACES],
    item_places: &[
        // lollipop, which gives the same as the candy with the other value
        place(&[4], 213, [0, 0], 2),
        // plushie
        place(&[82], 235, [0, -160], 0),
    ],
    sounds: SOUNDS,
    first_sprite: 103,
    sprites: 706,
    tiles: &[(3168, 3780)],
    renamed_tiles: &[(0x5C, SLUG_SODA), (0x6E, SLUG_SODA)],
    head_file: Some("MAPHEAD.CKS"),
    own_names: true,
    meaning,
    ..SOURCE_MOD
};

/// The first level shows the plushies that were found in the others.
fn meaning(level: u8, value: u16) -> Option<u16> {
    match value {
        82..=87 if level == 1 => None,
        _ => Some(value),
    }
}

const SLUG_SODA: &str = "Super Secret Slug Slime Soda";

/// Named as in Foray in the Forest's "Cast of Characters" and its list of
/// creatures on KeenWiki. Left out are Efree, who comes when Keen has nothing
/// to do, and what the mad machines of the Janitor clone.
const ENEMIES: &[Kind] = &[
    one("Blu Bird", 587, &[23]),
    one("Brain Fucl", 316, &[13]),
    one("Chemolain", 459, &[70]),
    one("Corona Plant", 784, &[76, 77, 78]),
    one("Crocodent", 549, &[24]),
    one("Dickie \"Dig\" Diggens", 685, &[20]),
    one("Dung Beetle", 451, &[69]),
    one("Fat Red Cat", 655, &[10]),
    one("Flying Smirky", 381, &[18]),
    one("Froggo", 701, &[47]),
    one("Fungus Amongus", 445, &[16]),
    one("Gelatin Spoop", 569, &[11]),
    one("Gretenta", 735, &[33]),
    one("Lapis Crab", 617, &[45, 80]),
    one("Leavea Trip", 666, &[36]),
    one("Legbery", 508, &[75]),
    one("Lemon Shark", 661, &[117]),
    one("Levar", 515, &[9]),
    one("Mummy", 796, &[116]),
    one("Nipnap", 780, &[79]),
    one("Nisasi", 774, &[42]),
    one("Optiquat", 431, &[14]),
    one("Pat-o-Pat", 411, &[37, 38]),
    // The second has a doughnut on its back.
    one("Poison Slug", 371, &[22, 123]),
    one("Puffpuff", 503, &[12]),
    one("Purple Tentacle", 532, &[5]),
    one("Salamander", 475, &[74]),
    one("Skypest", 396, &[8]),
    one("Sneaky Tree", 702, &[21]),
    one("Thornbush", 695, &[15]),
    one("Waddle", 715, &[17]),
    one("Wormouth", 488, &[7]),
    one("Zibblinx", 752, &[39]),
    // The second can't be seen until the first has been talked to.
    one("Princess Lindsey", 425, &[6, 89]),
    one("Sleepwalking Council Page", 342, &[48, 50]),
    one("The Janitor", 414, JANITORS),
];

const ITEMS: &[Kind] = &[
    one("points100", 208, &[61]),
    one("points200", 210, &[62]),
    // The second is a lollipop ([`Tables::item_places`]).
    one("points500", 212, &[63, 4]),
    one("points1000", 214, &[64]),
    one("points2000", 216, &[65]),
    one("points5000", 218, &[66]),
    // 10000 points.
    one("Flying Doughnut", 383, &[90]),
    one("extraLife", 220, &[67]),
    // The second is only there for who has less than five shots.
    one("raygun", 232, &[68, 34]),
    one("redGem", 223, &[57]),
    one("yellowGem", 225, &[58]),
    one("blueGem", 227, &[59]),
    one("greenGem", 229, &[60]),
    one("Yorp Plushie", 235, &[82]),
    one("Bear Plushie", 237, &[83]),
    one("Keen Plushie", 239, &[84]),
    one("Vorticon Plushie", 241, &[85]),
    one("Garg Plushie", 243, &[86]),
    one("Mortimer Plushie", 245, &[87]),
    // Two tiles, which the game counts.
    Kind {
        id: SLUG_SODA,
        look: 0,
        sprite: None,
        values: [&[], &[], &[]],
        tiles: None,
    },
];

const JANITORS: &[u16] = &[
    56, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114,
];

// What can't be seen from the start: the flying boot (120), smoke (122), Nessi
// and the doughnut cloud on the world map (46, 118) and a fifth one of the
// machines that clone (55).
const PLACES: &[Place] = &[
    // Keen
    place(&[1], 109, [0, -241], 1),
    // In the first level 81 is where the game starts, 1 where Keen comes back
    // to the ship.
    place(&[2, 81], 117, [0, -241], 1),
    // Keen on the world map
    place(&[3], 262, [0, 0], 1),
    // platform
    place(&[27, 28, 29, 30, 32], 364, [0, 0], 0),
    // log
    place(&[71, 72, 73], 473, [0, 48], 0),
    // cloud
    place(&[19], 700, [0, 0], 2),
    // block that falls
    place(&[115], 792, [-128, 0], 0),
    place(&[115], 793, [-128, 0], 2),
    // checkpoint
    place(&[35], 678, [0, -704], 0),
    // Bean-with-Bacon Megarocket
    place(&[40], 660, [0, 0], 0),
    place(&[40], 659, [0, 0], IN_FRONT),
    // obelisk
    place(&[88], 714, [0, 0], 0),
    // what the machines clone: Levar, Diggens, Chemolain and Nisasi
    place(&[51], 521, [0, -129], 0),
    place(&[52], 681, [0, -49], 0),
    place(&[53], 459, [0, -353], 0),
    place(&[54], 774, [0, -129], 0),
    // Blu Bird
    place(&[23], 587, [0, 0], 2),
    // Brain Fucl
    place(&[13], 316, [0, 0], 2),
    // Chemolain
    place(&[70], 459, [0, 0], 1),
    // Corona Plant
    place(&[76], 782, [0, 0], 0),
    place(&[77], 784, [0, 0], 0),
    place(&[78], 786, [0, 0], 0),
    // Crocodent
    place(&[24], 549, [0, 32], 1),
    // Dickie "Dig" Diggens
    place(&[20], 685, [0, -64], 0),
    // Dung Beetle
    place(&[69], 451, [0, 80], 0),
    // Fat Red Cat
    place(&[10], 655, [0, -160], 1),
    // Flying Smirky
    place(&[18], 381, [0, 0], 0),
    // Froggo
    place(&[47], 701, [0, 0], 0),
    // Fungus Amongus, looking like a mushroom
    place(&[16], 450, [-256, -400], 0),
    // Gelatin Spoop, which comes and goes
    place(&[11], 569, [0, 0], 1),
    // Gretenta
    place(&[33], 735, [0, 0], 2),
    // Lapis Crab, on the ceiling and on the floor
    flipped(place(&[45], 617, [0, -16], 0)),
    place(&[80], 617, [0, -145], 0),
    // Leavea Trip, still a leaf
    place(&[36], 662, [0, 0], 0),
    // Legbery, looking like a bush
    place(&[75], 506, [0, -176], 0),
    // Lemon Shark
    place(&[117], 661, [0, 0], 0),
    // Levar: in all levels on a pole.
    place(&[9], 515, [-120, 0], 1),
    // Mummy, which rises out of the ground at one of them
    place(&[116], 794, [0, -320], 0),
    // Nipnap, asleep
    place(&[79], 777, [0, 0], 0),
    // Nisasi
    place(&[42], 766, [0, -176], 0),
    // Optiquat
    place(&[14], 431, [0, 0], 2),
    // Pat-o-Pat
    place(&[37], 411, [0, -192], IN_FRONT),
    place(&[38], 408, [0, -64], IN_FRONT),
    // Poison Slug, and the doughnut one carries
    place(&[22, 123], 371, [0, -113], 2),
    place(&[123], 218, [-64, -49], 2),
    // Puffpuff
    place(&[12], 503, [0, -144], 1),
    // Purple Tentacle, curled up
    place(&[5], 528, [0, 0], 1),
    // Salamander
    place(&[74], 475, [0, 0], 0),
    // Skypest
    place(&[8], 396, [0, 0], 0),
    // Sneaky Tree
    place(&[21], 702, [0, -384], 0),
    // Thornbush
    place(&[15], 695, [-64, -336], 0),
    // Waddle
    place(&[17], 715, [0, -432], 1),
    // Wormouth, in the grass
    place(&[7], 487, [0, 143], 0),
    // Zibblinx, in the ground
    place(&[39], 743, [0, -592], 0),
    // Princess Lindsey
    place(&[6, 89], 425, [0, -256], 0),
    // Sleepwalking Council Page
    place(&[48, 50], 342, [128, -240], 0),
    // The Janitor and a bucket
    place(JANITORS, 414, [0, -369], 0),
    place(JANITORS, 424, [0, 0], 0),
];

const SOUNDS: &str = "keenwalksnd keenwlk2snd keenjumpsnd keenlandsnd keenfiresnd wormouthBite - \
     pogojumpsnd gotbonussnd ammo drop - wldentersnd lvldonesnd - bumpheadsnd \
     tentacleSwings extramansnd dooropensnd gem plummetsnd clicksnd squish keendiesnd \
     kittenMeows shothit swim swim2 bounce smirkySteals smirkyTeleports councilSaved \
     optiquatLicks berkeloidAttack statusShow statusHide blub kittenExplodes \
     spriteShoots birdLaysEgg fireballLands slugSlime allPoints flagSpins flagLands \
     foot yetiCloud paddleKeen paddleWall paddleOther paddleLost paddleWon - refill - \
     keenStunned roots - - glitch checkpoint - - mummy mummyWraps janitorTalks bird \
     eggCracks fungus";
