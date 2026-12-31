//! Keen 4-6's "Play new levels" (`.local/plans/level-packs-play.md`): one
//! of the level pack's levels started on its own with `/TEDLEVEL n`, and
//! the game patched so it doesn't run TED5 after it: where the release
//! allows, the level ends like a game, with the high scores, and the game
//! goes on as after one; else, and on Quit from the menu, it exits to DOS.
//! Offered are the levels the pack changes, also those without an entrance
//! on the world map, but none that is a copy of a level of the game or of
//! another of the pack's, nor one off the world map named like a new level
//! on it; never the high score level, which only "What's inside" starts
//! (`Program::scores`). Where the pack
//! changes every level on its world map, only if it has one besides.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use keen_graphics::maps::{Level, Maps};

use super::{Patch, Stack, extension};
use crate::catalog::Game;
use crate::custom_patches::{self, CustomStatus};
use crate::patchfile::{Files, apply_writes, tokens, without_comments};
use crate::recipe::Recipe;

/// One release of Keen 4, 5 or 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Release {
    pub game: &'static str,
    /// The SHA-256 of its load image, unpacked.
    image: &'static str,
    /// What patch files call it in `%version`; demos and builds by others
    /// have none.
    pub patch_version: Option<&'static str>,
    /// Right after `TEDDeath`'s call of `ShutdownId()`: where `mov ax,
    /// 4C00h; int 21h` makes the game exit to DOS.
    pub exit: usize,
    /// The map header linked in (`MAPHEAD`): the RLEW tag, then where each
    /// map's header is in `GAMEMAPS`.
    pub maphead: usize,
    /// `levelnames`: a far pointer to each level's name.
    pub names: usize,
    /// Where the level is made to end like a game; releases built
    /// otherwise have none and exit.
    pub ending: Option<Ending>,
}

/// The places that make a level started with `/TEDLEVEL` end like a game
/// (`CK_GAME.C` `GameLoop`, `CK_MAIN.C` `DemoLoop`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ending {
    /// In `GameLoop`, `TEDDeath()`'s far call for a level that ended other
    /// than by dying or loading a game; becomes `jmp check_score`.
    pub(super) game_loop: usize,
    /// `check_score:`, with `CheckHighScore`, after which `GameLoop`
    /// returns.
    pub(super) check_score: usize,
    /// In `DemoLoop`, `TEDDeath(); state = 0; playstate = 0;` after the
    /// level; becomes `state = 4; playstate = 0; tedlevel = 0;`: out of
    /// the TED mode, the demo loop starting with the high score table.
    pub(super) demo_loop: usize,
    /// Where `tedlevel` and `playstate` are in the data segment.
    pub(super) tedlevel: u16,
    pub(super) playstate: u16,
}

impl Ending {
    /// What's written, and what's there in the release.
    pub(super) fn writes(&self) -> [(usize, Vec<u8>, Vec<Option<u8>>); 2] {
        let jump = (self.check_score as isize - (self.game_loop as isize + 3)) as i16;
        let [t0, t1] = self.tedlevel.to_le_bytes();
        let [p0, p1] = self.playstate.to_le_bytes();
        let any = None;
        [
            (
                self.game_loop,
                [vec![0xE9], jump.to_le_bytes().to_vec()].concat(),
                // call far TEDDeath (its segment relocated, not written)
                vec![Some(0x9A), any, any],
            ),
            (
                self.demo_loop,
                vec![
                    0xBF, 0x04, 0x00, 0x31, 0xC0, 0xA3, p0, p1, 0xA3, t0, t1, 0x90,
                ],
                // push cs; call TEDDeath; xor di, di; mov playstate, 0
                [0x0E, 0xE8]
                    .map(Some)
                    .into_iter()
                    .chain([any, any])
                    .chain([0x33, 0xFF, 0xC7, 0x06, p0, p1, 0x00, 0x00].map(Some))
                    .collect(),
            ),
        ]
    }
}

/// `mov ax, 4C00h; int 21h`.
pub(super) const EXIT: [u8; 5] = [0xB8, 0x00, 0x4C, 0xCD, 0x21];

const fn release(
    game: &'static str,
    image: &'static str,
    patch_version: Option<&'static str>,
    exit: usize,
    maphead: usize,
    names: usize,
    ending: Option<Ending>,
) -> Release {
    Release {
        game,
        image,
        patch_version,
        exit,
        maphead,
        names,
        ending,
    }
}

const fn ending(
    game_loop: usize,
    check_score: usize,
    demo_loop: usize,
    tedlevel: u16,
    playstate: u16,
) -> Option<Ending> {
    Some(Ending {
        game_loop,
        check_score,
        demo_loop,
        tedlevel,
        playstate,
    })
}

/// Found in `.local/games/versions` (`tests::releases_as_shipped`).
const RELEASES: &[Release] = &[
    // Commander Keen 4 Special Demo Version
    release(
        "keen4",
        "a49d01fc9dd2da97813dae27bd8fba88038a030b5d4487d25e5734c22594a75e",
        None,
        0x345E,
        0x1E690,
        0x3057E,
        None,
    ),
    // Commander Keen 4 v1.0
    release(
        "keen4",
        "1ac61a35fdba14fc38c6ffcb9ef227ad1f9e403783f1a1bf35fdb0ae8f343f85",
        Some("1.0"),
        0x39CC,
        0x235B0,
        0x2F3D4,
        None,
    ),
    // Commander Keen 4 v1.0 CGA
    release(
        "keen4",
        "5027ce9b47e484cb2c3ade05c5148e677e6ff586bd6cfc49e766c49b096e103c",
        None,
        0x3950,
        0x211C0,
        0x2CFB0,
        None,
    ),
    // Commander Keen 4 v1.1
    release(
        "keen4",
        "a375f57b5c26e2f8c988a62e4f1221a379618773cc1b18a446c993b580369f7a",
        Some("1.1"),
        0x39EB,
        0x23780,
        0x2F660,
        None,
    ),
    // Commander Keen 4 v1.1 CGA
    release(
        "keen4",
        "ed660237dec4d3f811c5344cc7a2d4d81c1f1f751ba77ac64227f46a42fd6d69",
        None,
        0x3950,
        0x211D0,
        0x2CFC0,
        None,
    ),
    // Commander Keen 4 v1.2
    release(
        "keen4",
        "d1897dfed6887cf4c3636fcede551ffdac049a29ab17e1d7ac9e4c37e6acc8b3",
        Some("1.2"),
        0x3A7D,
        0x239E0,
        0x2F8F8,
        ending(0x6941, 0x6A3A, 0x3B73, 0x9E21, 0x9E23),
    ),
    // Commander Keen 4 v1.4
    release(
        "keen4",
        "7b07ca9bc0784ef094fc4f1295613a9734ff0fe8480a66613079bb3bbf98929a",
        Some("1.4"),
        0x3B00,
        0x24830,
        0x30764,
        ending(0x6A8D, 0x6BAA, 0x3BFA, 0x7ADC, 0x7A70),
    ),
    // Commander Keen 4 v1.4 CGA
    release(
        "keen4",
        "0ce7412f8092f11b4570d0b7f1023d0ff0e2fe38848b2f522d348ccb5790809a",
        Some("cga-1.4"),
        0x3A65,
        0x221E0,
        0x2E024,
        ending(0x4EE6, 0x4FF7, 0x3B5F, 0x7F7A, 0x7F0E),
    ),
    // Commander Keen 4 v1.4 FormGen Corporation CGA
    release(
        "keen4",
        "d6af51410ba8bdb9b67e7e0176a64ce9250afb56ce0daaa4370be59f1d29a805",
        None,
        0x3A65,
        0x221E0,
        0x2E024,
        ending(0x4EE6, 0x4FF7, 0x3B5F, 0x7F7A, 0x7F0E),
    ),
    // Commander Keen 4 v1.4 FormGen Corporation EGA. CKPatch refuses it as
    // sold, packed, but takes it unpacked for v1.4: so three mods bring it.
    release(
        "keen4",
        "aaa4e776428af989dedcb7cefd771fec97896bcd4ff5e3636c13188eac5b6615",
        Some("1.4"),
        0x3B00,
        0x24830,
        0x30764,
        ending(0x6A8D, 0x6BAA, 0x3BFA, 0x7ADC, 0x7A70),
    ),
    // Commander Keen 4 v1.4 GT Interactive Software
    release(
        "keen4",
        "1b25241b71210516d35339257898d5767a48bcc561bae74848210b84dc8097cb",
        None,
        0x4084,
        0x24D10,
        0x30C44,
        ending(0x700B, 0x7128, 0x417E, 0x7B5E, 0x7AF2),
    ),
    // Commander Keen 5 v1.0
    release(
        "keen5",
        "4ae9a4f6fb421366664a0ab7c56db180814eb231919d880b33bde22c57b3454c",
        Some("1.0"),
        0x3A7A,
        0x24980,
        0x30A90,
        ending(0x6902, 0x69F1, 0x3B6D, 0x94D1, 0x94D3),
    ),
    // Commander Keen 5 v1.4
    release(
        "keen5",
        "3ba9564ef9827ec2e1b8e022b7f5b643fe5fd53e6c27faf16854576c41f13253",
        Some("1.4"),
        0x3AFD,
        0x25990,
        0x31AB4,
        ending(0x6A4E, 0x6B5B, 0x3BF4, 0x6FDC, 0x6F70),
    ),
    // Commander Keen 5 v1.4 CGA
    release(
        "keen5",
        "718341e625a4097342eb03d2d1556521d21bbff5fb5d97fbb587d589be1e5c46",
        Some("cga-1.4"),
        0x3A42,
        0x231D0,
        0x2F228,
        ending(0x4E8A, 0x4F91, 0x3B39, 0x7448, 0x73DC),
    ),
    // Commander Keen 5 v1.4 GT Interactive Software
    release(
        "keen5",
        "a37ae19a855734ee9f4dce62030025cde417c654a95903fff65d33d5c3b7fe97",
        None,
        0x4081,
        0x25EF0,
        0x32014,
        ending(0x6FCC, 0x70D9, 0x4178, 0x705E, 0x6FF2),
    ),
    // Commander Keen 6 Apogee Demo Version
    release(
        "keen6",
        "55f434c533d8567d431de6f74963eb6422d9c0a63d7009276c486bf3663a3da8",
        None,
        0x399B,
        0x1FF40,
        0x2C63C,
        None,
    ),
    // Commander Keen 6 Promotional Release Version
    release(
        "keen6",
        "112a2e396fcc72245a2811be93732e3e424b656e1e711d14fb83fb32df13e20c",
        None,
        0x399B,
        0x1FE90,
        0x2C532,
        None,
    ),
    // Commander Keen 6 Special Demo Version
    release(
        "keen6",
        "6d493d5532a3256ae74f880237f184943835116ef8767e018df8892ea360207b",
        None,
        0x398B,
        0x1F560,
        0x2BC5C,
        None,
    ),
    // Commander Keen 6 id Anthology Version, Commander Keen 6 v1.0 CGA
    release(
        "keen6",
        "add5523a54992f8d307af6573ba77e32f9eaab677a0f9a5af797ad2e3188477a",
        None,
        0x391B,
        0x21940,
        0x2ECFA,
        None,
    ),
    // Commander Keen 6 v1.0
    release(
        "keen6",
        "8a6f25acb154c7162ca0ef4ec72e746bc5b1615d834e409b309386ba05702a36",
        Some("1.0"),
        0x39B7,
        0x23C50,
        0x3103E,
        None,
    ),
    // Commander Keen 6 v1.0 (hacked)
    release(
        "keen6",
        "746c9e8ba6afe1f1dc165c3c08ce3953184cbeda2f591ce7c9277e5b4bcd2559",
        None,
        0x39B7,
        0x23C50,
        0x3103E,
        None,
    ),
    // Commander Keen 6 v1.4
    release(
        "keen6",
        "75216fa922c2d2fe4293e64a988e435ada3fdc2874f05aec6bda830bf5c6ad14",
        Some("1.4"),
        0x3AE1,
        0x25080,
        0x324B2,
        ending(0x687E, 0x6962, 0x3BDB, 0x7618, 0x75AC),
    ),
    // Commander Keen 6 v1.4 CGA
    release(
        "keen6",
        "6e9c0ccfd4a75dc5415be0481cdd41de21ad5d58e0eb630775183868b977e2e7",
        None,
        0x3A45,
        0x22C50,
        0x3004E,
        ending(0x4EA1, 0x4F7C, 0x3B3F, 0x7B72, 0x7B06),
    ),
    // Commander Keen 6 v1.5
    release(
        "keen6",
        "39a17b0a95bf805f7388a79c0b51c22aaa28585ae8be95495e4e75000815d627",
        Some("1.5"),
        0x3FA5,
        0x29AE0,
        0x32112,
        None,
    ),
    // Commander Keen 6 v1.5 (hacked)
    release(
        "keen6",
        "25f81aa2713062f27b4d68d0fbe11fa4850e43c75b6b5eab23491816b5a96c9a",
        None,
        0x3FA5,
        0x29AE0,
        0x32112,
        None,
    ),
    // Commander Keen 6 v1.5 CGA
    release(
        "keen6",
        "12b9f24a466ae200b3460506a34e5a1aa7c8978ecb3195600eaaebdf4454fe1a",
        None,
        0x3F09,
        0x229C0,
        0x2FDBE,
        None,
    ),
];

/// Whether the table has a release with this hash.
#[cfg(test)]
pub(super) fn knows(image: &str) -> bool {
    RELEASES.iter().any(|r| r.image == image)
}

/// The release of `game` whose load image `image` is.
pub fn identify(game: &str, image: &[u8]) -> Option<&'static Release> {
    let hash = super::image_hash(image);
    RELEASES.iter().find(|r| r.game == game && r.image == hash)
}

/// How many levels the game has names for (`GAMELEVELS`, `CK_DEF.H`); maps
/// after them aren't offered.
const GAMELEVELS: u16 = 25;

/// What "Play new levels" offers for a pack.
pub(super) struct Offer {
    /// By number.
    pub(super) levels: Vec<u8>,
    /// Their names, as the game shows them.
    pub(super) names: Vec<String>,
    /// Those without an entrance on the world map.
    pub(super) hidden: Vec<u8>,
    pub(super) exit: Patch,
    /// As [`Program::number`].
    pub(super) number: Option<usize>,
}

/// The level whose map is the high score screen's: no new level of a
/// pack's, but one that can be played (`Program::levels`). The game's, but
/// for mods that patch the number in `CheckHighScore` to have a level more
/// (The Dead in the Desert Community Levelpack: 19, its 18 a level);
/// `original` and `image`: the program as it was and as patched.
pub(crate) fn high_scores(game: &str, original: &[u8], image: &[u8]) -> u16 {
    let usual = usual_high_scores(game);
    let [n0, n1] = usual.to_le_bytes();
    // mov [scorescreenkludge], 1; mov [gamestate.mapon], n; mov ax, 1
    let places: Vec<usize> = original
        .windows(15)
        .enumerate()
        .filter(|(_, code)| {
            code[..2] == [0xC7, 0x06]
                && code[4..8] == [1, 0, 0xC7, 0x06]
                && code[10..] == [n0, n1, 0xB8, 1, 0]
        })
        .map(|(at, _)| at)
        .collect();
    let [at] = places[..] else {
        return usual;
    };
    match (original.get(at..at + 15), image.get(at..at + 15)) {
        (Some(was), Some(is)) if was[..10] == is[..10] && was[12..] == is[12..] => {
            let n = u16::from_le_bytes([is[10], is[11]]);
            if (1..GAMELEVELS).contains(&n) {
                n
            } else {
                usual
            }
        }
        _ => usual,
    }
}

/// The same in the games themselves (`HIGHSCORE_MAP`).
fn usual_high_scores(game: &str) -> u16 {
    match game {
        "keen4" => 19,
        "keen5" => 15,
        _ => 18,
    }
}

/// An entrance on the world map: info `$C001`-`$C012` (`CheckEnterLevel`,
/// `CK_KEEN2.C`).
fn entrance(info: u16) -> Option<u16> {
    (0xC001..=0xC012).contains(&info).then(|| info - 0xC000)
}

/// Whether the mod takes out `InitGame`'s call of `US_TextScreen`, to start
/// without the text screen: that also reads `/TEDLEVEL`. The call comes after
/// the loop over the arguments for `JERK`; releases without one aren't told.
fn skips_text_screen(release: &Release, original: &[u8], image: &[u8]) -> bool {
    // inc si; cmp si, [_argc]; jl; call far
    let call = original[..release.exit.min(original.len())]
        .windows(12)
        .position(|c| c[..3] == [0x46, 0x3B, 0x36] && c[5] == 0x7C && c[7] == 0x9A)
        .map(|at| at + 7..at + 12);
    call.is_some_and(|call| original.get(call.clone()) != image.get(call))
}

/// Makes `DemoLoop` start a level whatever the arguments said: the write that
/// has it take one for asked, and where it loads the number, for
/// [`level_number`]. `None` where the mod changes these places.
fn without_argument(
    release: &Release,
    original: &[u8],
    image: &[u8],
) -> Option<((usize, Vec<u8>), usize)> {
    let ending = release.ending?;
    let [t0, t1] = ending.tedlevel.to_le_bytes();
    let from = ending.demo_loop.checked_sub(0x80)?;
    let code = original.get(from..ending.demo_loop)?;
    // cmp [tedlevel], 0; je
    let asked = code
        .windows(7)
        .position(|c| c[..6] == [0x83, 0x3E, t0, t1, 0, 0x74])?;
    // mov ax, [tedlevelnum]; mov [gamestate.mapon], ax
    let number = code[asked..]
        .windows(4)
        .position(|c| c[0] == 0xA1 && c[3] == 0xA3)?;
    let (asked, number) = (from + asked, from + asked + number);
    let same = |range: std::ops::Range<usize>| original.get(range.clone()) == image.get(range);
    // mov byte [tedlevel], 1; nop; nop
    let write = vec![0xC6, 0x06, t0, t1, 1, 0x90, 0x90];
    (same(asked..asked + 7) && same(number..number + 6)).then_some(((asked, write), number))
}

/// `mov ax, level` in place of loading the number, at `at`.
pub(super) fn level_number(at: usize, level: u8) -> (usize, Vec<u8>) {
    (at, vec![0xB8, level, 0])
}

/// The program that runs, ready to start one of its levels.
pub(super) struct Program {
    release: Release,
    /// Its load image, as it was and as the mod patches it.
    original: Vec<u8>,
    image: Vec<u8>,
    /// The mod's patch file, and its directives for the release.
    patch: Option<String>,
    directives: Vec<(String, String)>,
    /// Makes the game end or exit after the level.
    pub(super) exit: Patch,
    /// Where the level's number has to go, as the mod's program doesn't read
    /// `/TEDLEVEL` ([`level_number`]).
    pub(super) number: Option<usize>,
    /// The high score level ([`high_scores`]).
    pub(super) high_scores: u16,
    /// What the high score level needs besides, where the program has no
    /// texts for it (Keen 4, or a mod that moved it up).
    pub(super) scores: Option<Patch>,
}

/// The high score level's name and entry text, Keen 6's.
const SCORES_NAME: &[u8] = b"High Scores\0";
const SCORES_ENTER: &[u8] = b"Keen is in the High\nScore screen. Call Id!\0";

/// Gives the high score level `scores` texts, Keen 4's or one a mod moved
/// up: null pointers stand where the program would have them, and a patch
/// can't write pointers, whose segments DOS sets. So the code that reads
/// them (`SetupGameLevel`, `HandleDeath`, `DrawStatusWindow`) takes those of
/// the last level before it with some, rewritten, whatever level is played.
/// `None` where the code or the texts aren't as the release has them.
fn scores_texts(release: &Release, original: &[u8], image: &[u8], scores: u16) -> Option<Patch> {
    let last = (1..scores)
        .rev()
        .find(|&n| has_texts(original, release.names, n))?;
    let enter = release.names + usize::from(GAMELEVELS) * 4;
    // mov bx, [level]; shl bx, 2 (in two ways); push [bx + table + 2];
    // push [bx + table]
    let mut reads: Vec<(usize, usize)> = Vec::new();
    for (at, code) in original.windows(16).enumerate() {
        let table = usize::from(u16::from_le_bytes([code[14], code[15]]));
        if code[..2] == [0x8B, 0x1E]
            && matches!(
                code[4..8],
                [0xD1, 0xE3, 0xD1, 0xE3] | [0xB1, 0x02, 0xD3, 0xE3]
            )
            && code[8..10] == [0xFF, 0xB7]
            && code[12..14] == [0xFF, 0xB7]
            && usize::from(u16::from_le_bytes([code[10], code[11]])) == table + 2
        {
            reads.push((at, table));
        }
    }
    // The entry texts are read once, the names, right before them, twice.
    let size = usize::from(GAMELEVELS) * 4;
    let count = |table| reads.iter().filter(|(_, t)| *t == table).count();
    let tables: BTreeSet<usize> = reads.iter().map(|&(_, table)| table).collect();
    let mut names = tables.into_iter().filter(|&t| {
        count(t) == 2
            && count(t + size) == 1
            && release.names >= t
            && (release.names - t).is_multiple_of(16)
    });
    let (Some(names), None) = (names.next(), names.next()) else {
        return None;
    };
    let [i0, i1] = (last * 4).to_le_bytes();
    // mov bx, last * 4
    let read = vec![0xBB, i0, i1, 0x90, 0x90, 0x90, 0x90, 0x90];
    let mut writes: Vec<(usize, Vec<u8>)> = Vec::new();
    for (at, _) in reads
        .into_iter()
        .filter(|&(_, t)| t == names || t == names + size)
    {
        if original.get(at..at + 16) != image.get(at..at + 16) {
            return None;
        }
        writes.push((at, read.clone()));
    }
    for (table, text) in [(release.names, SCORES_NAME), (enter, SCORES_ENTER)] {
        let at = far_pointer(original, table, last)?;
        let room = original.get(at..)?.iter().position(|&b| b == 0)? + 1;
        if far_pointer(image, table, last) != Some(at) || room < text.len() {
            return None;
        }
        writes.push((at, text.to_vec()));
    }
    Some(Patch {
        writes,
        version: release.patch_version,
        note: "The high score level's name and entry text",
    })
}

impl Program {
    /// What `recipe` runs from `stack`; `None` where it can't start a level
    /// on its own.
    pub(super) fn new(
        game: &Game,
        recipe: &Recipe,
        stack: &Stack,
        identify: &dyn Fn(&str, &[u8]) -> Option<Release>,
    ) -> Option<Program> {
        let dirs = stack.dirs();
        let files = Files(&dirs);
        // The arguments reach the game from the patcher or the episode itself,
        // and through a batch file that runs one of them; not through a menu.
        match recipe {
            Recipe::Episode | Recipe::Patch { .. } => {}
            Recipe::Batch { file } => {
                batch_with_args(game, &fs::read(files.find(file)?).ok()?, &files)?;
            }
            Recipe::Program { .. } => return None,
        }
        let (original, patch) = super::program(game, recipe, &files)?;
        let release = identify(&game.id, &original)?;
        let mut image = original.clone();
        if let Some(text) = &patch {
            apply_writes(&mut image, text, &files, release.patch_version?);
        }
        let takes = |lines: &str| {
            custom_patches::status(game, recipe, &dirs, lines) == CustomStatus::Applied
        };
        Program::of(game, release, original, image, patch, &takes)
    }

    /// The `release` with the load image `original`, `image` as `patch`, the
    /// text of a patch file, leaves it. `takes`: whether lines for a patch
    /// file reach what runs.
    pub(super) fn of(
        game: &Game,
        release: Release,
        original: Vec<u8>,
        image: Vec<u8>,
        patch: Option<String>,
        takes: &dyn Fn(&str) -> bool,
    ) -> Option<Program> {
        let directives = match &patch {
            Some(text) => directives(text, release.patch_version?),
            None => Vec::new(),
        };
        // The patch's spot as the episode has it, the mod's patches leaving
        // it alone.
        let around = release.exit.checked_sub(4)?..release.exit + EXIT.len();
        if original.get(around.clone()) != image.get(around) {
            return None;
        }
        let mut writes = vec![(release.exit, EXIT.to_vec())];
        // The level ends like a game where the places are as the release has
        // them, the mod leaving them alone; else it exits.
        let ending = release.ending.map(|e| e.writes()).filter(|writes| {
            writes.iter().all(|(at, _, was)| {
                let around = *at..at + was.len();
                original.get(around.clone()) == image.get(around)
                    && original[*at..]
                        .iter()
                        .zip(was)
                        .all(|(b, w)| w.is_none_or(|w| *b == w))
            })
        });
        let note = match ending {
            Some(ending) => {
                writes.extend(ending.into_iter().map(|(at, bytes, _)| (at, bytes)));
                "Play new levels: the level ends like a game, and Quit exits to DOS"
            }
            None => "Play new levels: the game exits after the level",
        };
        let number = if skips_text_screen(&release, &original, &image) {
            let (asked, number) = without_argument(&release, &original, &image)?;
            writes.push(asked);
            Some(number)
        } else {
            None
        };
        let exit = Patch {
            writes,
            version: release.patch_version,
            note,
        };
        if !takes(&exit.lines()) {
            return None;
        }
        let high_scores = high_scores(&game.id, &original, &image);
        let scores = if has_texts(&image, release.names, high_scores) {
            None
        } else {
            scores_texts(&release, &original, &image, high_scores).filter(|p| takes(&p.lines()))
        };
        Some(Program {
            release,
            original,
            image,
            patch,
            directives,
            exit,
            number,
            high_scores,
            scores,
        })
    }

    /// Whether the game can start level `n`: not one it has no texts
    /// for and can't be given any. Level 0 counts, as some mods have a level
    /// there; that it's no world map is for the caller to check.
    fn starts(&self, n: u16) -> bool {
        (0..GAMELEVELS).contains(&n)
            && (has_texts(&self.image, self.release.names, n)
                || n == self.high_scores && self.scores.is_some())
    }

    /// Every level [`Program::starts`]; whether there is a map for it isn't
    /// asked.
    pub(super) fn levels(&self) -> Vec<u8> {
        (0..GAMELEVELS)
            .filter(|&n| self.starts(n))
            .map(|n| n as u8)
            .collect()
    }
}

/// What "Play new levels" offers for the mod run with `recipe` from
/// `stack`, and the patch that makes the game exit after the level. `None`
/// where it isn't offered.
pub(super) fn plan_with(
    game: &Game,
    recipe: &Recipe,
    stack: &Stack,
    identify: &dyn Fn(&str, &[u8]) -> Option<Release>,
) -> Option<Offer> {
    let program = Program::new(game, recipe, stack, identify)?;
    let Program {
        release,
        original,
        image,
        patch,
        directives,
        ..
    } = &program;
    let dirs = stack.dirs();
    let files = Files(&dirs);

    // The maps the run plays, and those below it.
    let named = |directive: &str| {
        directives
            .iter()
            .find(|(n, _)| n == directive)
            .and_then(|(_, rest)| tokens(rest).into_iter().next())
            .map(|f| f.trim_matches('"').to_string())
    };
    let ext = patch
        .as_deref()
        .and_then(extension)
        .unwrap_or_else(|| format!("CK{}", &game.id[4..]));
    let gamemaps = named("gamemaps").unwrap_or_else(|| format!("GAMEMAPS.{ext}"));
    let maphead = named("maphead");
    let linked = original.get(release.maphead..)?;
    let read = |files: &Files, gamemaps: &str| -> Option<Maps> {
        let data = fs::read(files.find(gamemaps)?).ok()?;
        let head = maphead
            .as_deref()
            .and_then(|m| files.find(m))
            .and_then(|p| fs::read(p).ok());
        Maps::new(head.as_deref().unwrap_or(linked), data)
    };
    let maps = read(&files, &gamemaps)?;
    let below_dirs: Vec<&Path> = stack.base.into_iter().chain(stack.install).collect();
    let below = Files(&below_dirs);
    let old = read(&below, &gamemaps)
        .or_else(|| read(&below, &format!("GAMEMAPS.CK{}", &game.id[4..])))?;

    let world = maps.level(0)?;
    let entrances: BTreeSet<u16> = world.planes[2]
        .iter()
        .filter_map(|&i| entrance(i))
        .collect();
    let levels: Vec<(u16, Level)> = (1..GAMELEVELS)
        .filter(|&n| n != program.high_scores && program.starts(n))
        .filter_map(|n| maps.level(n).map(|l| (n, l)))
        .collect();
    type Numbered = Vec<(u16, Level)>;
    let (mut changed, same): (Numbered, Numbered) = levels
        .into_iter()
        .partition(|(n, l)| old.level(*n).as_ref() != Some(l));
    // New: not a copy of a level of the game's (an author's backup, or an
    // original level under another number), nor of another of the pack's;
    // of copies, the one on the world map is kept, else the first.
    let below: Vec<Level> = (0..100).filter_map(|n| old.level(n)).collect();
    changed.sort_by_key(|(n, _)| (!entrances.contains(n), *n));
    let mut new: Numbered = Vec::new();
    for (n, level) in changed {
        if !below.contains(&level) && !new.iter().any(|(_, l)| *l == level) {
            new.push((n, level));
        }
    }
    new.sort_by_key(|(n, _)| *n);

    // The names the game shows: the patch's, else the program's, else the
    // map's own.
    let named: Vec<(u16, String)> = new
        .into_iter()
        .map(|(n, _)| {
            let name = level_name(directives, n)
                .or_else(|| program_name(image, release.names, n))
                .or_else(|| maps.name(n).map(|n| one_line(&n)))
                .unwrap_or_default();
            (n, name)
        })
        .collect();
    // A level off the world map named like a new one on it is taken for a
    // version of that one (an author's draft), not a level of its own.
    let on_map: Vec<&str> = named
        .iter()
        .filter(|(n, _)| entrances.contains(n))
        .map(|(_, name)| name.as_str())
        .collect();
    let draft = |n: u16, name: &str| {
        !entrances.contains(&n)
            && !name.trim().is_empty()
            && on_map.iter().any(|m| m.eq_ignore_ascii_case(name.trim()))
    };
    let named: Vec<(u16, String)> = named
        .iter()
        .filter(|(n, name)| !draft(*n, name))
        .cloned()
        .collect();
    let (new, names): (Vec<u16>, Vec<String>) = named.into_iter().unzip();
    let hidden: Vec<u16> = new
        .iter()
        .copied()
        .filter(|n| !entrances.contains(n))
        .collect();
    // Something to skip on the world map, or a level it doesn't lead to.
    let kept = same.iter().any(|(n, _)| entrances.contains(n));
    if new.is_empty() || !(kept || !hidden.is_empty()) {
        return None;
    }
    let as_u8 = |levels: &[u16]| levels.iter().map(|&n| n as u8).collect();
    Some(Offer {
        levels: as_u8(&new),
        names,
        hidden: as_u8(&hidden),
        exit: program.exit,
        number: program.number,
    })
}

/// The arguments a batch file is started with, the level and difficulty,
/// added as `%1 %2 %3` to its lines that run the patcher or the episode:
/// right after the patch file or the program, as the game stops looking
/// for `/TEDLEVEL` at `-nowait` (`US_TextScreen`). `None` where the batch
/// file takes arguments of its own or runs neither.
pub fn batch_with_args(game: &Game, text: &[u8], files: &Files) -> Option<Vec<u8>> {
    let end = text.iter().position(|&b| b == 0x1A).unwrap_or(text.len());
    let (text, rest) = text.split_at(end);
    let own_args = text
        .windows(2)
        .any(|w| w[0] == b'%' && (w[1].is_ascii_digit() || w[1] == b'*'));
    if own_args {
        return None;
    }
    // How many words of the line come before the arguments: the patcher
    // and its patch file, or the episode.
    let runs_game = |line: &str| -> Option<usize> {
        let command = crate::recipe::batch_commands(line).into_iter().next()?;
        let program = files.find_with(&command[0], &["EXE", "COM"])?;
        if crate::recipe::is_patcher_at(&program) {
            return Some(2);
        }
        let name = program.file_name()?.to_string_lossy().into_owned();
        game.executables
            .iter()
            .any(|e| name.eq_ignore_ascii_case(e))
            .then_some(1)
    };
    let mut out = Vec::with_capacity(text.len() + 32);
    let mut added = false;
    for line in text.split_inclusive(|&b| b == b'\n') {
        let body_end = line
            .iter()
            .rposition(|&b| !matches!(b, b'\r' | b'\n' | b'\0' | b' ' | b'\t'))
            .map_or(0, |i| i + 1);
        let (body, ending) = line.split_at(body_end);
        let ending: Vec<u8> = ending.iter().copied().filter(|&b| b != 0).collect();
        match runs_game(&String::from_utf8_lossy(body)) {
            Some(words) => {
                let at = after_words(body, words);
                out.extend(&body[..at]);
                out.extend(b" %1 %2 %3");
                out.extend(&body[at..]);
                added = true;
            }
            None => out.extend(body),
        }
        out.extend(ending);
    }
    out.extend(rest);
    added.then_some(out)
}

/// Where the first `count` words of `line` end, or the line does.
fn after_words(line: &[u8], count: usize) -> usize {
    let blank = |b: u8| b.is_ascii_whitespace() || b == 0;
    let mut at = 0;
    for _ in 0..count {
        while line.get(at).is_some_and(|&b| blank(b)) {
            at += 1;
        }
        while line.get(at).is_some_and(|&b| !blank(b)) {
            at += 1;
        }
    }
    at
}

/// The directives of a patch file for `version`, by lower-case name, with
/// the text up to the next one: values go on over several lines.
pub(crate) fn directives(text: &str, version: &str) -> Vec<(String, String)> {
    let text = without_comments(text.split('\u{1A}').next().unwrap_or(""));
    let wanted = version.to_ascii_uppercase();
    let mut section: Option<String> = None;
    let mut out = Vec::new();
    for directive in text.split('%').skip(1) {
        let (name, rest) = directive
            .split_once(char::is_whitespace)
            .unwrap_or((directive, ""));
        let name = name.to_ascii_lowercase();
        let rest = rest.to_string();
        match name.as_str() {
            "end" => break,
            "version" => section = tokens(&rest).first().map(|v| v.to_ascii_uppercase()),
            _ if section
                .as_deref()
                .is_some_and(|v| *v != wanted && v != "ALL") => {}
            _ => out.push((name, rest)),
        }
    }
    out
}

/// The name `%level.name` gives level `n`, the last one that does.
pub(crate) fn level_name(directives: &[(String, String)], n: u16) -> Option<String> {
    directives
        .iter()
        .filter(|(name, _)| name == "level.name")
        .filter_map(|(_, rest)| {
            let rest = rest.trim_start();
            let (number, text) = rest.split_once(char::is_whitespace)?;
            (crate::patchfile::number(number)? == u32::from(n)).then(|| one_line(text))
        })
        .rfind(|name| !name.is_empty())
}

/// A name as one line, without its quotes.
pub(crate) fn one_line(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = words.strip_prefix('"').unwrap_or(&words);
    words.strip_suffix('"').unwrap_or(words).to_string()
}

/// Level `n`'s name in the program, `image` as the patches leave it. Not
/// one that starts inside a word: a mod wrote other texts there and never
/// shows the names, like Skater Squirrel.
pub(crate) fn program_name(image: &[u8], names: usize, n: u16) -> Option<String> {
    let at = far_pointer(image, names, n)?;
    if image.get(at.checked_sub(1)?)?.is_ascii_alphabetic() {
        return None;
    }
    let bytes = image.get(at..)?;
    let end = bytes.iter().take(64).position(|&b| b == 0)?;
    let name = one_line(&String::from_utf8_lossy(&bytes[..end]));
    (!name.is_empty()).then_some(name)
}

/// Where entry `n` of a table of far pointers points, `None` where it's
/// null.
fn far_pointer(image: &[u8], table: usize, n: u16) -> Option<usize> {
    let at = table + usize::from(n) * 4;
    let word = |at: usize| {
        Some(usize::from(u16::from_le_bytes(
            image.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    let (offset, segment) = (word(at)?, word(at + 2)?);
    ((offset, segment) != (0, 0)).then_some(segment * 16 + offset)
}

/// Whether the program has a name and an entry text for level `n`: the
/// game copies both from null for a level without (`levelnames`,
/// `levelenter` right after it), and crashes. Keen 4 and 6 have neither
/// for levels 19 and on, Keen 5 for 16 and on.
fn has_texts(image: &[u8], names: usize, n: u16) -> bool {
    let enter = names + usize::from(GAMELEVELS) * 4;
    far_pointer(image, names, n).is_some() && far_pointer(image, enter, n).is_some()
}

/// A Keen 4 v1.4 release with its parts where a test put them.
#[cfg(test)]
pub fn test_release(exit: usize, maphead: usize, names: usize) -> Release {
    release("keen4", "", Some("1.4"), exit, maphead, names, None)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A map for [`map_files`]: its number, size, planes and name.
    #[derive(Clone)]
    pub struct TestMap {
        pub n: u16,
        pub width: u16,
        pub height: u16,
        pub planes: [Vec<u16>; 3],
        pub name: &'static str,
    }

    /// `MAPHEAD` and `GAMEMAPS` holding `maps`, packed without runs (no
    /// word may start with `$A7` or `$A8`, nor be `$ABCD`).
    pub fn map_files(maps: &[TestMap]) -> (Vec<u8>, Vec<u8>) {
        let mut data = b"TED5v1.0".to_vec();
        let mut offsets = [0u32; 100];
        for map in maps {
            let mut starts = [0u32; 3];
            let mut lengths = [0u16; 3];
            for (p, plane) in map.planes.iter().enumerate() {
                starts[p] = data.len() as u32;
                let words = 1 + plane.len();
                data.extend(((words * 2) as u16).to_le_bytes());
                data.extend(((plane.len() * 2) as u16).to_le_bytes());
                for w in plane {
                    data.extend(w.to_le_bytes());
                }
                lengths[p] = (2 + words * 2) as u16;
            }
            offsets[usize::from(map.n)] = data.len() as u32;
            for s in starts {
                data.extend(s.to_le_bytes());
            }
            for l in lengths {
                data.extend(l.to_le_bytes());
            }
            data.extend(map.width.to_le_bytes());
            data.extend(map.height.to_le_bytes());
            let mut name = [0u8; 16];
            name[..map.name.len()].copy_from_slice(map.name.as_bytes());
            data.extend(name);
        }
        let mut head = 0xABCDu16.to_le_bytes().to_vec();
        for o in offsets {
            head.extend(o.to_le_bytes());
        }
        (head, data)
    }

    #[test]
    fn maps_read_as_written() {
        let (head, data) = map_files(&[TestMap {
            n: 3,
            width: 2,
            height: 1,
            planes: [vec![1, 2], vec![0, 0], vec![0xC001, 5]],
            name: "Three",
        }]);
        let maps = Maps::new(&head, data).unwrap();
        assert_eq!(maps.level(0), None);
        let level = maps.level(3).unwrap();
        assert_eq!((level.width, level.height), (2, 1));
        assert_eq!(level.planes[2], [0xC001, 5]);
        assert_eq!(maps.name(3).as_deref(), Some("Three"));
    }

    const EXIT_AT: usize = 0x40;
    const MAPHEAD_AT: usize = 0x100;
    const NAMES_AT: usize = 0x300;
    const ENDING: Ending = Ending {
        game_loop: 0x60,
        check_score: 0x80,
        demo_loop: 0x90,
        tedlevel: 0x7ADC,
        playstate: 0x7A70,
    };

    fn keen4() -> &'static Game {
        crate::catalog::game("keen4").unwrap()
    }

    /// Level `n` of 2 x 1 tiles, each `tile`.
    fn level(n: u16, tile: u16, name: &'static str) -> TestMap {
        TestMap {
            n,
            width: 2,
            height: 1,
            planes: [vec![tile, tile], vec![0, 0], vec![0, 0]],
            name,
        }
    }

    /// The game's maps: a world map with entrances to levels 1-3, those,
    /// level 4 and the high score level 19.
    fn game_maps() -> Vec<TestMap> {
        let world = TestMap {
            n: 0,
            width: 4,
            height: 1,
            planes: [vec![0; 4], vec![0; 4], vec![0xC001, 0xC002, 0xC003, 0]],
            name: "World",
        };
        let mut maps = vec![world];
        maps.extend([1, 2, 3, 4, 19].map(|n| level(n, n, "")));
        maps
    }

    /// The game's maps with these levels instead.
    fn with(levels: &[TestMap]) -> Vec<TestMap> {
        let mut maps = game_maps();
        for l in levels {
            let at = maps.iter().position(|m| m.n == l.n).unwrap();
            maps[at] = TestMap {
                planes: l.planes.clone(),
                ..*l
            };
        }
        maps
    }

    /// An unpacked Keen 4 executable with `head` linked in, a name for
    /// level 3, and empty names and entry texts for the other levels but
    /// 20, which has none.
    fn exe(head: &[u8]) -> Vec<u8> {
        let mut image = vec![0u8; 0x400];
        image[MAPHEAD_AT..MAPHEAD_AT + head.len()].copy_from_slice(head);
        image[0x3E0..0x3E6].copy_from_slice(b"Third\0");
        // 003F:0000 is $3F0, empty.
        let levels = usize::from(GAMELEVELS);
        for n in (0..2 * levels).filter(|n| n % levels != 20) {
            let at = NAMES_AT + n * 4;
            image[at..at + 4].copy_from_slice(&[0x00, 0x00, 0x3F, 0x00]);
        }
        // GameLoop's far call, DemoLoop's call and what follows.
        image[0x60] = 0x9A;
        image[0x90..0x9C]
            .copy_from_slice(&[0x0E, 0xE8, 0, 0, 0x33, 0xFF, 0xC7, 0x06, 0x70, 0x7A, 0, 0]);
        let at = NAMES_AT + 3 * 4;
        image[at..at + 4].copy_from_slice(&[0x00, 0x00, 0x3E, 0x00]);
        let mut exe = vec![0u8; 0x20];
        exe[..2].copy_from_slice(b"MZ");
        exe[8] = 2;
        exe.extend(image);
        exe
    }

    struct Setup {
        tmp: tempfile::TempDir,
        install: std::path::PathBuf,
        own: std::path::PathBuf,
    }

    /// The game, and the mod with `files`.
    fn setup(files: &[(&str, &[u8])]) -> Setup {
        let tmp = tempfile::tempdir().unwrap();
        let install = tmp.path().join("base");
        let own = tmp.path().join("mod");
        let (head, data) = map_files(&game_maps());
        crate::source::testutil::write_folder(
            &install,
            &[("KEEN4E.EXE", &exe(&head)), ("GAMEMAPS.CK4", &data)],
        );
        crate::source::testutil::write_folder(&own, files);
        Setup { tmp, install, own }
    }

    impl Setup {
        fn plan(&self, recipe: &Recipe) -> Option<super::super::Run> {
            let stack = Stack {
                own: &self.own,
                base: None,
                install: Some(&self.install),
                own_files: false,
            };
            super::super::galaxy_plan(keen4(), recipe, &stack, &|_, _| {
                Some(Release {
                    ending: Some(ENDING),
                    ..test_release(EXIT_AT, MAPHEAD_AT, NAMES_AT)
                })
            })
        }

        /// Any level started, of the mod or, without `recipe`, the game.
        fn any_level(&self, recipe: Option<&Recipe>) -> Option<super::super::Run> {
            let stack = Stack {
                own: if recipe.is_some() {
                    &self.own
                } else {
                    &self.install
                },
                base: None,
                install: recipe.is_some().then_some(self.install.as_path()),
                own_files: false,
            };
            let recipe = recipe.unwrap_or(&Recipe::Episode);
            super::super::any_level_with(keen4(), recipe, &stack, &|_, _| {
                Some(test_release(EXIT_AT, MAPHEAD_AT, NAMES_AT))
            })
        }

        /// The files as a launch composes them.
        fn composed(&self) -> std::path::PathBuf {
            let dir = self.tmp.path().join("composed");
            fs::create_dir_all(&dir).unwrap();
            for from in [&self.install, &self.own] {
                for entry in fs::read_dir(from).unwrap() {
                    let entry = entry.unwrap();
                    fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
                }
            }
            dir
        }
    }

    fn patch() -> Recipe {
        Recipe::Patch {
            patcher: "CK4PATCH.EXE".into(),
            patch: "MOD.PAT".into(),
            args: Vec::new(),
        }
    }

    const PAT: &str = "%ext ck4\n%gamemaps custmaps.ck4\n%maphead maphead.ck4\n\
                       %level.name 2\nNew Two\n%end\n";

    /// The mod's own maps and patch file.
    fn pack(maps: &[TestMap], pat: &str) -> Setup {
        let (head, data) = map_files(maps);
        setup(&[
            ("MOD.PAT", pat.as_bytes()),
            ("MAPHEAD.CK4", &head),
            ("CUSTMAPS.CK4", &data),
        ])
    }

    #[test]
    fn offers_the_changed_levels_by_name() {
        // Level 4 has no entrance; 19 is the high scores'.
        let s = pack(
            &with(&[
                level(2, 9, "Map Two"),
                level(3, 8, ""),
                level(4, 7, "Secret"),
                level(19, 6, ""),
            ]),
            PAT,
        );
        let run = s.plan(&patch()).unwrap();
        assert_eq!(run.shown.levels, [2, 3, 4]);
        assert_eq!(run.shown.names, ["New Two", "Third", "Secret"]);
        assert_eq!(run.shown.hidden, [4]);
        assert!(run.shown.one_level);

        let dir = s.composed();
        super::super::apply(keen4(), &patch(), &dir, &run).unwrap();
        let text = fs::read_to_string(dir.join("MOD.PAT")).unwrap();
        assert!(
            text.ends_with(
                "\n\
                 # Play new levels: the level ends like a game, and Quit exits to DOS, \
                 added by BloogBase\n\
                 %patch $0040 $B8 $00 $4C $CD $21\n\
                 %patch $0060 $E9 $1D $00\n\
                 %patch $0090 $BF $04 $00 $31 $C0 $A3 $70 $7A $A3 $DC $7A $90\n%end\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn not_copies_of_the_games_levels_or_the_packs() {
        // Level 3 is the game's level 1, 4 a backup of the pack's level 2;
        // below, 4 is the game's level 2 under another number.
        let s = pack(
            &with(&[level(2, 9, ""), level(3, 1, "Three"), level(4, 9, "Backup")]),
            PAT,
        );
        let run = s.plan(&patch()).unwrap();
        assert_eq!(run.shown.levels, [2]);
        assert!(run.shown.hidden.is_empty());
        let copies = pack(&with(&[level(3, 1, ""), level(4, 2, "")]), PAT);
        assert_eq!(copies.plan(&patch()), None);
    }

    #[test]
    fn not_a_level_off_the_world_map_named_like_a_new_one_on_it() {
        // As KeenMark 5's level 16, a draft of its level 2.
        let draft = pack(
            &with(&[level(2, 9, "Map Two"), level(4, 8, "new two")]),
            PAT,
        );
        let run = draft.plan(&patch()).unwrap();
        assert_eq!(run.shown.levels, [2]);
        assert!(run.shown.hidden.is_empty());
        // Named like a level that stays as it was: a level of its own.
        let own = pack(&with(&[level(4, 8, "Third")]), PAT);
        assert_eq!(own.plan(&patch()).unwrap().shown.levels, [4]);
    }

    #[test]
    fn a_level_off_the_world_map_alone_or_with_all_on_it() {
        // As Br1ck's Keen 5 Level, whose new level is 14.
        let hidden = pack(&with(&[level(4, 9, "")]), PAT);
        let run = hidden.plan(&patch()).unwrap();
        assert_eq!((run.shown.levels, run.shown.hidden), (vec![4], vec![4]));
        // Every level on the world map changed: played as usual, unless
        // there's one it doesn't lead to.
        let all = [level(1, 9, ""), level(2, 8, ""), level(3, 7, "")];
        assert_eq!(pack(&with(&all), PAT).plan(&patch()), None);
        let mut more = all.to_vec();
        more.push(level(4, 6, ""));
        let run = pack(&with(&more), PAT).plan(&patch()).unwrap();
        assert_eq!(run.shown.levels, [1, 2, 3, 4]);
    }

    #[test]
    fn not_a_level_the_program_has_no_texts_for() {
        // As PCKF Keen 6 Patchwork LevelPair's level 19, which Keen 6
        // crashes on.
        let mut maps = with(&[level(4, 9, "")]);
        maps.push(level(20, 8, "Twenty"));
        let run = pack(&maps, PAT).plan(&patch()).unwrap();
        assert_eq!(run.shown.levels, [4]);
    }

    #[test]
    fn any_level_starts_in_the_game_and_mods_that_change_them_all() {
        // With 0, a level in some mods, and the high scores' 19, but not 20,
        // which has no texts.
        let all: Vec<u8> = (0..=24).filter(|n| *n != 20).collect();
        let every = with(&[level(1, 9, ""), level(2, 8, ""), level(3, 7, "")]);
        let s = pack(&every, PAT);
        assert_eq!(s.plan(&patch()), None);
        assert_eq!(s.any_level(Some(&patch())).unwrap().shown.levels, all);
        let run = s.any_level(None).unwrap();
        assert_eq!(run.shown.levels, all);
        super::super::apply(keen4(), &Recipe::Episode, &s.install, &run).unwrap();
        let exe = fs::read(s.install.join("KEEN4E.EXE")).unwrap();
        assert_eq!(exe[0x20 + EXIT_AT..0x20 + EXIT_AT + 5], EXIT);
        // Where the mod patches the exit, none does.
        let s = pack(&every, &format!("%patch $42 $90\n{PAT}"));
        assert_eq!(s.any_level(Some(&patch())), None);
    }

    /// `mov [kludge], 1; mov [mapon], n; mov ax, 1` at `at`.
    fn write_scores_number(image: &mut [u8], at: usize, n: u8) {
        image[at..at + 15].copy_from_slice(&[
            0xC7, 0x06, 0x10, 0x70, 1, 0, 0xC7, 0x06, 0x20, 0x70, n, 0, 0xB8, 1, 0,
        ]);
    }

    #[test]
    fn the_high_scores_are_where_the_program_says() {
        let mut original = vec![0u8; 0x100];
        assert_eq!(high_scores("keen6", &original, &original), 18);
        write_scores_number(&mut original, 0x40, 18);
        assert_eq!(high_scores("keen6", &original, &original), 18);
        let with = |at: usize, byte: u8| {
            let mut image = original.clone();
            image[at] = byte;
            high_scores("keen6", &original, &image)
        };
        // As The Dead in the Desert Community Levelpack has it.
        assert_eq!(with(0x4A, 19), 19);
        // Beyond the levels, or other code.
        assert_eq!(with(0x4A, 25), 18);
        assert_eq!(with(0x4A, 0), 18);
        assert_eq!(with(0x46, 0x90), 18);
    }

    #[test]
    fn a_level_where_the_high_scores_were_is_one_of_the_packs() {
        // The high scores moved from 19 to 4.
        let s = pack(&with(&[level(4, 9, ""), level(19, 8, "")]), PAT);
        let path = s.install.join("KEEN4E.EXE");
        let mut exe = fs::read(&path).unwrap();
        write_scores_number(&mut exe, 0x20 + 0x10, 19);
        fs::write(&path, exe).unwrap();
        assert_eq!(s.plan(&patch()).unwrap().shown.levels, [4]);
        let own = s.own.join("MOD.PAT");
        let text = fs::read_to_string(&own).unwrap();
        fs::write(&own, format!("%patch $1A $04\n{text}")).unwrap();
        assert_eq!(s.plan(&patch()).unwrap().shown.levels, [19]);
    }

    #[test]
    fn the_high_scores_get_texts_where_the_program_has_none() {
        // The names at $300, the data segment at $100.
        let read = |table: u16| {
            let [a, b] = table.to_le_bytes();
            let [c, d] = (table + 2).to_le_bytes();
            [
                0x8B, 0x1E, 0x10, 0x00, 0xD1, 0xE3, 0xD1, 0xE3, 0xFF, 0xB7, c, d, 0xFF, 0xB7, a, b,
            ]
        };
        let mut image = vec![0u8; 0x600];
        for (at, table) in [(0x20, 0x264), (0x40, 0x200), (0x60, 0x200)] {
            image[at..at + 16].copy_from_slice(&read(table));
        }
        for (table, segment) in [(0x300, 0x50), (0x364, 0x54)] {
            image[table + 18 * 4 + 2] = segment;
        }
        image[0x500..0x530].fill(b'n');
        image[0x540..0x570].fill(b'e');
        let release = test_release(EXIT_AT, MAPHEAD_AT, NAMES_AT);
        let texts = scores_texts(&release, &image, &image, 19).unwrap();
        // Moved further up, as The Pyramid of the Allowed does.
        assert_eq!(
            scores_texts(&release, &image, &image, 24).as_ref(),
            Some(&texts)
        );
        let code = vec![0xBB, 72, 0, 0x90, 0x90, 0x90, 0x90, 0x90];
        assert_eq!(
            texts.writes,
            [
                (0x20, code.clone()),
                (0x40, code.clone()),
                (0x60, code),
                (0x500, SCORES_NAME.to_vec()),
                (0x540, SCORES_ENTER.to_vec()),
            ]
        );
        // A mod that changes how they are read, or where they are.
        for at in [0x42, 0x300 + 18 * 4] {
            let mut patched = image.clone();
            patched[at] ^= 1;
            assert_eq!(scores_texts(&release, &image, &patched, 19), None);
        }

        // Only the high scores' start gets them.
        let run = super::super::Run {
            how: super::super::How::Level {
                exit: Patch {
                    writes: Vec::new(),
                    version: None,
                    note: "",
                },
                number: None,
                scores: Some((19, texts.clone())),
            },
            ..pack(&with(&[level(4, 9, "")]), PAT).plan(&patch()).unwrap()
        };
        let writes = |n| {
            let start = super::super::Start::Level(super::super::LevelStart {
                level: n,
                difficulty: None,
                pogo: false,
                part: None,
                character: None,
            });
            match run.clone().picked(start).how {
                super::super::How::Level { exit, .. } => exit.writes,
                _ => unreachable!(),
            }
        };
        assert_eq!(writes(19), texts.writes);
        assert!(writes(4).is_empty());
    }

    #[test]
    fn an_episode_run_directly_gets_the_exit_written() {
        // The same layout as the game's, so the map header linked in fits.
        let (_, data) = map_files(&with(&[level(2, 9, "Map Two")]));
        let s = setup(&[("GAMEMAPS.CK4", &data)]);
        let run = s.plan(&Recipe::Episode).unwrap();
        assert_eq!(run.shown.levels, [2]);
        // Neither the patch nor the program names it.
        assert_eq!(run.shown.names, ["Map Two"]);
        let dir = s.composed();
        super::super::apply(keen4(), &Recipe::Episode, &dir, &run).unwrap();
        let exe = fs::read(dir.join("KEEN4E.EXE")).unwrap();
        assert_eq!(exe[0x20 + EXIT_AT..0x20 + EXIT_AT + 5], EXIT);
        assert_eq!(exe[0x20 + 0x60..0x20 + 0x63], [0xE9, 0x1D, 0x00]);
        assert_eq!(exe[0x20 + 0x90..0x20 + 0x93], [0xBF, 0x04, 0x00]);
    }

    #[test]
    fn exits_where_the_mod_changes_where_the_level_would_end_like_a_game() {
        let s = pack(&with(&[level(2, 9, "")]), &format!("%patch $93 $90\n{PAT}"));
        let run = s.plan(&patch()).unwrap();
        let dir = s.composed();
        super::super::apply(keen4(), &patch(), &dir, &run).unwrap();
        let text = fs::read_to_string(dir.join("MOD.PAT")).unwrap();
        assert!(
            text.ends_with(
                "# Play new levels: the game exits after the level, added by BloogBase\n\
                 %patch $0040 $B8 $00 $4C $CD $21\n%end\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn not_where_the_mod_patches_the_exit() {
        let maps = with(&[level(2, 9, "")]);
        let s = pack(&maps, &format!("%patch $42 $90\n{PAT}"));
        assert_eq!(s.plan(&patch()), None);
        let s = pack(&maps, PAT);
        assert!(s.plan(&patch()).is_some());
    }

    #[test]
    fn a_batch_file_passes_the_level_on_to_the_patcher() {
        // As TED5's GO4.BAT, which most level packs start with.
        const GO: &[u8] = b"@echo off\r\nif not exist fixmhead.exe goto just_run_it\r\n\
                            fixmhead ck4mhead.obj maphead.ck4\r\n:just_run_it\r\n\
                            ck4patch mod.pat -nowait\r\n:error\r\n\x1A";
        let batch = Recipe::Batch {
            file: "GO4.BAT".into(),
        };
        let s = pack(&with(&[level(2, 9, "")]), PAT);
        fs::write(s.own.join("GO4.BAT"), GO).unwrap();
        fs::write(s.own.join("CK4PATCH.EXE"), b"MZ").unwrap();
        let run = s.plan(&batch).unwrap();
        let dir = s.composed();
        super::super::apply(keen4(), &batch, &dir, &run).unwrap();
        assert_eq!(
            fs::read(dir.join("GO4.BAT")).unwrap(),
            b"@echo off\r\nif not exist fixmhead.exe goto just_run_it\r\n\
              fixmhead ck4mhead.obj maphead.ck4\r\n:just_run_it\r\n\
              ck4patch mod.pat %1 %2 %3 -nowait\r\n:error\r\n\x1A"
        );
        assert!(
            fs::read_to_string(dir.join("MOD.PAT"))
                .unwrap()
                .contains("$B8 $00 $4C")
        );

        // One that takes arguments of its own keeps them.
        fs::write(s.own.join("GO4.BAT"), b"ck4patch mod.pat %1\r\n").unwrap();
        assert_eq!(s.plan(&batch), None);
        // Through a menu they don't reach the game.
        let menu = Recipe::Program {
            program: "MENU.EXE".into(),
            args: Vec::new(),
        };
        assert_eq!(s.plan(&menu), None);
    }

    #[test]
    fn the_level_picked_follows_the_command() {
        use super::super::{LevelDifficulty, LevelStart, Start};
        let s = pack(&with(&[level(2, 9, "")]), PAT);
        let run = s.plan(&patch()).unwrap();
        let start = |level| {
            Start::Level(LevelStart {
                level,
                difficulty: Some(LevelDifficulty::Hard),
                pogo: false,
                part: None,
                character: None,
            })
        };
        assert_eq!(run.args(start(2)).unwrap(), ["/TEDLEVEL", "2", "hard"]);
        assert_eq!(run.args(start(1)), None);
        assert_eq!(run.args(Start::World), None);
    }

    /// As Kube or Zoltan's Revenge: the mod takes out the text screen, and
    /// with it the look at `/TEDLEVEL`.
    #[test]
    fn a_level_starts_without_the_text_screen() {
        use super::super::{LevelStart, Start, apply};
        let (head, _) = map_files(&game_maps());
        let mut exe = exe(&head);
        let mut put = |at: usize, code: &[u8]| {
            exe[0x20 + at..0x20 + at + code.len()].copy_from_slice(code);
        };
        // InitGame's loop and call; DemoLoop's look at tedlevel, tedlevelnum.
        let call = [0x9A, 0x9A, 0x07, 0x31, 0x19];
        put(0x14, &[0x46, 0x3B, 0x36, 0x3C, 0x74, 0x7C, 0xD7]);
        put(0x1B, &call);
        put(0x68, &[0x83, 0x3E, 0xDC, 0x7A, 0, 0x74, 0x54]);
        put(0x70, &[0xA1, 0xDA, 0x7A, 0xA3, 0x68, 0x7A]);
        let started = |patch_lines: &str| {
            let pat = PAT.replace("%end", &format!("{patch_lines}\n%end"));
            let s = pack(&with(&[level(2, 9, "")]), &pat);
            fs::write(s.install.join("KEEN4E.EXE"), &exe).unwrap();
            let start = Start::Level(LevelStart {
                level: 2,
                difficulty: None,
                pogo: false,
                part: None,
                character: None,
            });
            let run = s.plan(&patch())?.picked(start);
            let dir = s.composed();
            apply(keen4(), &patch(), &dir, &run).unwrap();
            Some(fs::read_to_string(dir.join("MOD.PAT")).unwrap())
        };
        let forced = "%patch $0068 $C6 $06 $DC $7A $01 $90 $90";
        let number = "%patch $0070 $B8 $02 $00";
        let nops = "%patch $1B $90 $90 $90 $90 $90";
        let text = started(nops).unwrap();
        assert!(text.contains(forced) && text.contains(number), "{text}");
        // The argument does where the game reads it.
        let text = started("").unwrap();
        assert!(!text.contains(forced) && !text.contains(number), "{text}");
        // Not where the mod has other code in the place.
        assert_eq!(started(&format!("{nops}\n%patch $70 $90")), None);
    }

    #[test]
    fn level_names_from_the_patch_file() {
        let text = "%ext ck4\n%level.name 18\nUnknown\n  Pyramid\n\n%level.entry 18\nKeen enters\n\
                    %version 1.0\n%level.name 2 Other\n%version 1.4\n%level.name 3 \"Quoted\"\n%end\n\
                    %level.name 4 After the end\n";
        let found = directives(text, "1.4");
        assert_eq!(level_name(&found, 18).as_deref(), Some("Unknown Pyramid"));
        assert_eq!(level_name(&found, 2), None);
        assert_eq!(level_name(&found, 3).as_deref(), Some("Quoted"));
        assert_eq!(level_name(&found, 4), None);
    }

    /// Each Galaxy release in `.local/games/versions`, with what patch
    /// files call it.
    const SHIPPED: &[(&str, &str, Option<&str>)] = &[
        ("keen4", "Commander Keen 4 Special Demo Version", None),
        ("keen4", "Commander Keen 4 v1.0", Some("1.0")),
        ("keen4", "Commander Keen 4 v1.0 CGA", None),
        ("keen4", "Commander Keen 4 v1.1", Some("1.1")),
        ("keen4", "Commander Keen 4 v1.1 CGA", None),
        ("keen4", "Commander Keen 4 v1.2", Some("1.2")),
        ("keen4", "Commander Keen 4 v1.4", Some("1.4")),
        ("keen4", "Commander Keen 4 v1.4 CGA", Some("cga-1.4")),
        (
            "keen4",
            "Commander Keen 4 v1.4 FormGen Corporation CGA",
            None,
        ),
        (
            "keen4",
            "Commander Keen 4 v1.4 FormGen Corporation EGA",
            Some("1.4"),
        ),
        (
            "keen4",
            "Commander Keen 4 v1.4 GT Interactive Software",
            None,
        ),
        ("keen5", "Commander Keen 5 v1.0", Some("1.0")),
        ("keen5", "Commander Keen 5 v1.4", Some("1.4")),
        ("keen5", "Commander Keen 5 v1.4 CGA", Some("cga-1.4")),
        (
            "keen5",
            "Commander Keen 5 v1.4 GT Interactive Software",
            None,
        ),
        ("keen6", "Commander Keen 6 Apogee Demo Version", None),
        (
            "keen6",
            "Commander Keen 6 Promotional Release Version",
            None,
        ),
        ("keen6", "Commander Keen 6 Special Demo Version", None),
        ("keen6", "Commander Keen 6 id Anthology Version", None),
        ("keen6", "Commander Keen 6 v1.0", Some("1.0")),
        ("keen6", "Commander Keen 6 v1.0 (hacked)", None),
        ("keen6", "Commander Keen 6 v1.0 CGA", None),
        ("keen6", "Commander Keen 6 v1.4", Some("1.4")),
        ("keen6", "Commander Keen 6 v1.4 CGA", None),
        ("keen6", "Commander Keen 6 v1.5", Some("1.5")),
        ("keen6", "Commander Keen 6 v1.5 (hacked)", None),
        ("keen6", "Commander Keen 6 v1.5 CGA", None),
    ];

    /// The episode's load image and its `GAMEMAPS` in `folder` of
    /// `.local/games/versions`.
    fn shipped(game: &str, folder: &str) -> Option<(Vec<u8>, Vec<u8>)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../.local/games/versions")
            .join(folder);
        let game = crate::catalog::game(game).unwrap();
        let dirs = [dir.as_path()];
        let files = Files(&dirs);
        let image = super::super::release::load_image(&fs::read(files.episode_exe(game)?).ok()?)?;
        let maps = fs::read(files.find(&format!("GAMEMAPS.CK{}", &game.id[4..]))?).ok()?;
        Some((image, maps))
    }

    /// Where the exit patch goes: after `push cs; call ShutdownId` in
    /// `TEDDeath`, `0E E8 ?? ?? 33 C0 50 B8 ?? ?? 50 B8 ?? ?? 50
    /// (50 | B8 ?? ?? 50) 9A ?? ?? ?? ?? 83 C4 08`.
    fn find_exit(image: &[u8]) -> Vec<usize> {
        let fits = |at: usize| {
            let b = |i: usize| image.get(at + i).copied();
            let tail = |i: usize| {
                b(i) == Some(0x9A)
                    && b(i + 5) == Some(0x83)
                    && b(i + 6) == Some(0xC4)
                    && b(i + 7) == Some(0x08)
            };
            b(0) == Some(0x0E)
                && b(1) == Some(0xE8)
                && b(4) == Some(0x33)
                && b(5) == Some(0xC0)
                && b(6) == Some(0x50)
                && b(7) == Some(0xB8)
                && b(10) == Some(0x50)
                && b(11) == Some(0xB8)
                && b(14) == Some(0x50)
                && ((b(15) == Some(0x50) && tail(16))
                    || (b(15) == Some(0xB8) && b(18) == Some(0x50) && tail(19)))
        };
        (0..image.len())
            .filter(|&at| fits(at))
            .map(|at| at + 4)
            .collect()
    }

    /// Where `pattern` (`None` for any byte) is in `image`.
    fn find_all(image: &[u8], pattern: &[Option<u8>]) -> Vec<usize> {
        (0..image.len().saturating_sub(pattern.len()))
            .filter(|&at| {
                pattern
                    .iter()
                    .enumerate()
                    .all(|(i, p)| p.is_none_or(|p| image[at + i] == p))
            })
            .collect()
    }

    fn pattern(text: &str) -> Vec<Option<u8>> {
        text.split_whitespace()
            .map(|t| u8::from_str_radix(t, 16).ok())
            .collect()
    }

    fn word(image: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([image[at], image[at + 1]])
    }

    /// GameLoop's TED block: `if (tedlevel) { loaded: goto; died: goto;
    /// else TEDDeath() }`; where its far call is, `tedlevel`, `playstate`.
    fn find_game_loop(image: &[u8]) -> Vec<(usize, u16, u16)> {
        let p =
            pattern("83 3E ?? ?? 00 74 ?? 83 3E ?? ?? 06 74 ?? 83 3E ?? ?? 01 75 03 E9 ?? ?? 9A");
        find_all(image, &p)
            .into_iter()
            .filter(|&at| word(image, at + 9) == word(image, at + 16))
            .map(|at| (at + 24, word(image, at + 2), word(image, at + 9)))
            .collect()
    }

    /// `check_score:` after `while (gamestate.lives >= 0); GameOver();`,
    /// `GameOver` called near (Keen 4, 6) or far (Keen 5).
    fn find_check_score(image: &[u8]) -> Vec<usize> {
        let near = find_all(image, &pattern("83 3E ?? ?? 00 7C 03 E9 ?? ?? 0E E8 ?? ??"));
        let far = find_all(
            image,
            &pattern("83 3E ?? ?? 00 7C 03 E9 ?? ?? 9A ?? ?? ?? ??"),
        );
        let mut found: Vec<usize> = near.iter().map(|at| at + 14).collect();
        found.extend(far.iter().map(|at| at + 15));
        found
    }

    /// The places of [`Ending`], where each is found once and they fit
    /// together: the demo loop's call is `TEDDeath`'s (`exit` - 7), the
    /// jump to `check_score` stays in `GameLoop`.
    fn find_ending(image: &[u8], exit: usize) -> Option<Ending> {
        let [(game_loop, tedlevel, playstate)] = find_game_loop(image)[..] else {
            return None;
        };
        let [check_score] = find_check_score(image)[..] else {
            return None;
        };
        let demo: Vec<usize> = find_demo_loop(image)
            .into_iter()
            .filter(|&(at, p)| {
                let call = at as isize + 4 + isize::from(word(image, at + 2) as i16);
                p == playstate && call == exit as isize - 7
            })
            .map(|(at, _)| at)
            .collect();
        let [demo_loop] = demo[..] else {
            return None;
        };
        (check_score > game_loop && check_score - game_loop < 0x1000).then_some(Ending {
            game_loop,
            check_score,
            demo_loop,
            tedlevel,
            playstate,
        })
    }

    /// DemoLoop's `TEDDeath(); state = 0; playstate = ex_stillplaying;`.
    fn find_demo_loop(image: &[u8]) -> Vec<(usize, u16)> {
        find_all(image, &pattern("0E E8 ?? ?? 33 FF C7 06 ?? ?? 00 00"))
            .into_iter()
            .map(|at| (at, word(image, at + 8)))
            .collect()
    }

    /// The linked map header: the first RLEW tag `$ABCD` whose offsets
    /// lead to a world map in `gamemaps`.
    fn find_maphead(image: &[u8], gamemaps: &[u8]) -> Option<usize> {
        (0..image.len().saturating_sub(402)).find(|&at| {
            image[at..at + 2] == [0xCD, 0xAB]
                && Maps::new(&image[at..], gamemaps.to_vec())
                    .and_then(|m| m.level(0))
                    .is_some_and(|l| l.planes[2].iter().any(|&i| entrance(i).is_some()))
        })
    }

    /// The far pointer table whose first entry points to `first`, the
    /// world map's name, with the entry texts after it.
    fn find_names(image: &[u8], first: &str) -> Option<usize> {
        let mut text = first.as_bytes().to_vec();
        text.push(0);
        let at = image.windows(text.len()).position(|w| w == text)?;
        (0..image.len() - 8).step_by(2).find(|&p| {
            let off = usize::from(u16::from_le_bytes([image[p], image[p + 1]]));
            let seg = usize::from(u16::from_le_bytes([image[p + 2], image[p + 3]]));
            let enter = p + usize::from(GAMELEVELS) * 4;
            seg * 16 + off == at
                && far_pointer(image, enter, 1)
                    .is_some_and(|e| image.get(e..e + 5) == Some(b"Keen "))
        })
    }

    /// Every release in the table is one in `.local/games/versions`, with
    /// the exit patch where the pattern is, the map header leading to the
    /// world map and the level names; prints an entry for one missing.
    ///
    /// `cargo test --lib new_levels::galaxy -- --ignored --nocapture`
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn releases_as_shipped() {
        let mut missing = Vec::new();
        let mut known = BTreeSet::new();
        for &(game, folder, version) in SHIPPED {
            let (image, gamemaps) = shipped(game, folder).unwrap_or_else(|| panic!("{folder}"));
            let exit = find_exit(&image);
            let first = match game {
                "keen4" => "Shadowlands",
                "keen5" => "Omegamatic",
                _ => "Fribbulus Xax",
            };
            let Some(release) = identify(game, &image) else {
                let hex = |at: Option<usize>| at.map_or("?".into(), |a| format!("{a:#X}"));
                missing.push(format!(
                    "    // {folder}\n    release(\"{game}\", \"{}\", {version:?}, {}, {}, {}),",
                    crate::detect::sha256_hex(&image),
                    hex(<[usize; 1]>::try_from(exit).ok().map(|[e]| e)),
                    hex(find_maphead(&image, &gamemaps)),
                    hex(find_names(&image, first)),
                ));
                continue;
            };
            let found = <[usize; 1]>::try_from(exit.clone())
                .ok()
                .and_then(|[e]| find_ending(&image, e));
            if release.ending != found {
                missing.push(format!(
                    "{folder}: ending {}",
                    found.map_or("None".into(), |e| format!(
                        "ending({:#X}, {:#X}, {:#X}, {:#X}, {:#X})",
                        e.game_loop, e.check_score, e.demo_loop, e.tedlevel, e.playstate
                    ))
                ));
            }
            // Where a level goes that no argument asks for.
            assert_eq!(
                without_argument(release, &image, &image).is_some(),
                release.ending.is_some(),
                "{folder}: tedlevel"
            );
            assert!(!skips_text_screen(release, &image, &image), "{folder}");
            known.insert(release.image);
            assert_eq!(exit, [release.exit], "{folder}: exit");
            assert_eq!(release.patch_version, version, "{folder}: version");
            let maps = Maps::new(&image[release.maphead..], gamemaps).unwrap();
            let world = maps.level(0).unwrap();
            assert!(
                world.planes[2].iter().any(|&i| entrance(i) == Some(1)),
                "{folder}: world map"
            );
            assert_eq!(
                program_name(&image, release.names, 0).as_deref(),
                Some(first),
                "{folder}: names"
            );
            // Entry texts after the names, as far as the game has levels.
            let last = match game {
                "keen5" => 15,
                _ => 18,
            };
            let enter = release.names + usize::from(GAMELEVELS) * 4;
            let text = far_pointer(&image, enter, 1).map(|at| &image[at..at + 5]);
            assert_eq!(text, Some(&b"Keen "[..]), "{folder}: entry texts");
            assert!(has_texts(&image, release.names, last), "{folder}: {last}");
            assert!(
                !has_texts(&image, release.names, last + 1),
                "{folder}: {}",
                last + 1
            );
            // The high scores, which Keen 4 has no texts for, nor the others
            // where a mod moves them up.
            let texts = scores_texts(release, &image, &image, last + 1)
                .unwrap_or_else(|| panic!("{folder}: no texts for the high scores"));
            assert_eq!(texts.writes.len(), 5, "{folder}");
            // Where the program has their number; the demo has none.
            let usual = usual_high_scores(game);
            assert_eq!(high_scores(game, &image, &image), usual, "{folder}");
            let moved = image.windows(9).enumerate().filter(|(at, code)| {
                code[..2] == [0xC7, 0x06] && code[4..] == [usual as u8, 0, 0xB8, 1, 0] && {
                    let mut patched = image.clone();
                    patched[at + 4] = 1;
                    high_scores(game, &image, &patched) == 1
                }
            });
            let there = usize::from(folder != "Commander Keen 4 Special Demo Version");
            assert_eq!(moved.count(), there, "{folder}: number of the high scores");
        }
        assert!(missing.is_empty(), "\n{}", missing.join("\n"));
        assert_eq!(known.len(), RELEASES.len());
    }

    #[test]
    fn program_names_through_far_pointers() {
        let mut image = vec![0u8; 0x80];
        image[0x40..0x4E].copy_from_slice(b"Border\nVillag\0");
        // 0003:0010 is $40.
        image[0x14..0x18].copy_from_slice(&[0x10, 0x00, 0x03, 0x00]);
        assert_eq!(
            program_name(&image, 0x10, 1).as_deref(),
            Some("Border Villag")
        );
        assert_eq!(program_name(&image, 0x10, 0), None);
        // Inside "Border".
        image[0x14] = 0x12;
        assert_eq!(program_name(&image, 0x10, 1), None);
    }

    /// The level's end and the high scores' texts, QuickSave and firing
    /// never write the same byte.
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn beside_quicksave_and_firing() {
        let mut levels = 0;
        for &(id, folder, _) in SHIPPED {
            let game = crate::catalog::game(id).unwrap();
            let from = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../.local/games/versions")
                .join(folder);
            let dirs = [from.as_path()];
            let exe = Files(&dirs).episode_exe(game).unwrap();
            let original = crate::patchfile::image(&exe).unwrap();
            let with = |change: &dyn Fn(&Path)| {
                let tmp = tempfile::tempdir().unwrap();
                let to = tmp.path().join(exe.file_name().unwrap());
                fs::copy(&exe, &to).unwrap();
                change(tmp.path());
                crate::patchfile::image(&to).unwrap()
            };
            let stack = Stack {
                own: &from,
                base: None,
                install: None,
                own_files: false,
            };
            let episode = &Recipe::Episode;
            let Some(run) = super::super::any_level(game, episode, &stack) else {
                continue;
            };
            levels += 1;
            let number = usual_high_scores(id) as u8;
            assert!(run.shown.levels.contains(&number), "{folder}");
            let run = run.picked(super::super::Start::Level(super::super::LevelStart {
                level: number,
                difficulty: None,
                pogo: false,
                part: None,
                character: None,
            }));
            let alone = [
                with(&|dir| {
                    crate::firing::apply(game, episode, dir, crate::firing::SPACE).unwrap();
                }),
                with(&|dir| {
                    crate::quicksave::apply(game, episode, dir).unwrap();
                }),
                with(&|dir| super::super::apply(game, episode, dir, &run).unwrap()),
            ];
            assert!(alone[2] != original, "{folder}");
            for (i, was) in original.iter().enumerate() {
                let writers = alone.iter().filter(|a| a[i] != *was).count();
                assert!(writers < 2, "{folder}: {i:04X} written twice");
            }
        }
        assert!(levels > 10, "{levels}");
    }
}
