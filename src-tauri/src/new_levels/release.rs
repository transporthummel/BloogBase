//! What "Only the new levels" reads from and patches into each release's
//! executable, by the SHA-256 of its load image, so a mod's own copy of an
//! episode (often unpacked with UNLZEXE) is known too. The November beta of
//! Keen 1 keeps its tile info elsewhere and isn't here.

use keen_graphics::{lzexe, pklite};

use super::map::DoneTiles;
use crate::detect::sha256_hex;

/// One release of Keen 1, 2 or 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Release {
    pub game: &'static str,
    /// The SHA-256 of its load image, unpacked.
    image: &'static str,
    /// What patch files call it in `%version`; betas have none.
    pub patch_version: Option<&'static str>,
    /// Where the tile info starts in the load image: six arrays of a word
    /// per tile (animation, behaviour, then the walls north, east, south
    /// and west). Mods load their own there with `%patchfile`.
    pub tile_info: usize,
    /// Keen 1: the low byte of the immediate a new game starts the pogo
    /// with (`mov word [gamestate.pogo], 0`, `MenuLoop`, `KEENDEMO.C`).
    pub pogo: Option<usize>,
}

/// How many tiles each episode's tile info has.
pub fn tiles(game: &str) -> usize {
    match game {
        "keen1" => 611,
        "keen2" => 689,
        _ => 715,
    }
}

const fn keen1(
    image: &'static str,
    version: Option<&'static str>,
    tile_info: usize,
    pogo: usize,
) -> Release {
    Release {
        game: "keen1",
        image,
        patch_version: version,
        tile_info,
        pogo: Some(pogo),
    }
}

const fn later(
    game: &'static str,
    image: &'static str,
    version: &'static str,
    tile_info: usize,
) -> Release {
    Release {
        game,
        image,
        patch_version: Some(version),
        tile_info,
        pogo: None,
    }
}

/// Found in `.local/games/versions` (`tests::releases_as_shipped`).
const RELEASES: &[Release] = &[
    keen1(
        "77cef803ba1a2aad7777020620124ad11a95e7df1f426df07560dbec0506532d",
        None,
        0xF808,
        0x9149,
    ),
    keen1(
        "0d3374a6d738e229422c86161bff461051f05f1e60f3dd55690428c91d99e042",
        Some("1.1"),
        0x131F8,
        0x9213,
    ),
    keen1(
        "5bdbd3925fb0eca8f127c9fc952cb3df249bd5496a8535d804061f31bdd39add",
        Some("1.3"),
        0x12F78,
        0x8FD0,
    ),
    keen1(
        "f2a38bf36ac19dba85fd6335b1c9fc0dea0a15647a3b0c0257f109c10df3400a",
        Some("1.31"),
        0x130F8,
        0x900E,
    ),
    keen1(
        "9cff4774a41327ccfcd32d182be2a732ee2ae6b47c19d937a0445fd87137445c",
        Some("1.32"),
        0x1416A,
        0x90D5,
    ),
    keen1(
        "2726a2f7e36aff575c5d3966d1cfe2ddc74e2b56f5575f77b830e485626e5e6f",
        Some("1.34"),
        0x1340A,
        0x90A6,
    ),
    later(
        "keen2",
        "c6c5895f7ede46ea29f373945fed81878659f6e76774c83b1180f73013bacd81",
        "1.0",
        0x17938,
    ),
    later(
        "keen2",
        "74e6b83bb544f445fa2c1fd86cdb1cbddce294c30b7a239b80fe94ac9bec9df9",
        "1.1",
        0x176B8,
    ),
    later(
        "keen2",
        "fecf8b912b4e258b73eef3aa4aebfacf809d5b925a10ce388d0e7b314d9096e3",
        "1.31",
        0x17828,
    ),
    later(
        "keen2",
        "3ae0507b608bd307ac42d0cebd82f178d83f90d525d8d4f21d050630c24b7334",
        "1.32",
        0x175DA,
    ),
    later(
        "keen3",
        "650ae12d992297da62bf333eef639f63f70d7c05e24b2cae0a971707616352cd",
        "1.0",
        0x199F8,
    ),
    later(
        "keen3",
        "b9b39711c22aef2a5a28ea7035a325ca0058b0fa0e6a9eecbc2e1ed7a0b3ad52",
        "1.1",
        0x19758,
    ),
    later(
        "keen3",
        "741d0bfcd8b166f99f777abc825deb4f5ee8d6a7469f847506bedcd69c5d1ebb",
        "1.31",
        0x198C8,
    ),
    later(
        "keen3",
        "403b0aa62b4a953f38d842372fc13307b9ddffc308b4d233c58a89d98c83eb31",
        "1.32",
        0x1955A,
    ),
];

/// A Keen 1 release with its tile info and pogo where a test put them.
#[cfg(test)]
pub fn test_keen1(tile_info: usize, pogo: usize) -> Release {
    keen1("", Some("1.31"), tile_info, pogo)
}

/// The unpacked load image of an executable, packed with LZEXE, PKLITE or
/// not at all.
pub fn load_image(exe: &[u8]) -> Option<Vec<u8>> {
    if pklite::is_pklite(exe) {
        pklite::load_image(exe).ok()
    } else {
        lzexe::load_image(exe).ok()
    }
}

/// The release of `game` whose load image `image` is.
pub fn identify(game: &str, image: &[u8]) -> Option<&'static Release> {
    let hash = sha256_hex(image);
    RELEASES.iter().find(|r| r.game == game && r.image == hash)
}

/// Where the game marks done levels on the world map (`KEENDEMO.C`, after
/// `ScanWorldMap`): after the `switch` on the entrance's type, ten
/// `mov word es:[bx], n` (`26 C7 07 n n`): the info word off, the single
/// "done" tile, four info words off, the four tiles of a 2x2 one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoneCode {
    /// Where the `switch` starts; the code is compared from a little before.
    start: usize,
    /// The offsets of the five tile values.
    tiles: [usize; 5],
}

impl DoneCode {
    /// Found in `image`, the same way in every release.
    pub fn find(image: &[u8]) -> Option<DoneCode> {
        const SWITCH: [Option<u8>; 10] = [
            Some(0x0B),
            Some(0xC0),
            Some(0x74),
            Some(0x08),
            Some(0x3D),
            Some(0x01),
            Some(0x00),
            Some(0x74),
            None,
            Some(0xE9),
        ];
        let start = image
            .windows(SWITCH.len())
            .position(|w| w.iter().zip(SWITCH).all(|(b, p)| p.is_none_or(|p| p == *b)))?;
        let writes: Vec<usize> = (start..(start + 0x200).min(image.len().saturating_sub(4)))
            .filter(|&i| image[i..i + 3] == [0x26, 0xC7, 0x07])
            .map(|i| i + 3)
            .take(10)
            .collect();
        if writes.len() < 10 {
            return None;
        }
        Some(DoneCode {
            start,
            tiles: [writes[1], writes[6], writes[7], writes[8], writes[9]],
        })
    }

    /// The tiles `image` puts on a done level.
    pub fn tiles(&self, image: &[u8]) -> Option<DoneTiles> {
        let word = |at: usize| Some(u16::from_le_bytes(image.get(at..at + 2)?.try_into().ok()?));
        Some(DoneTiles {
            single: word(self.tiles[0])?,
            wide: [
                word(self.tiles[1])?,
                word(self.tiles[2])?,
                word(self.tiles[3])?,
                word(self.tiles[4])?,
            ],
        })
    }

    /// Whether `patched` keeps done levels as `original` does: the code
    /// around the marking is the same but for the tiles it puts. The Art
    /// Pass Competition's 32 levels change it.
    pub fn unchanged(&self, original: &[u8], patched: &[u8]) -> bool {
        let from = self.start.saturating_sub(0x40);
        let to = (self.tiles[4] + 0x10).min(original.len());
        (from..to).all(|i| {
            self.tiles.iter().any(|&t| (t..t + 2).contains(&i)) || original.get(i) == patched.get(i)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// The load image of `name`'s episode executable in
    /// `.local/games/versions`.
    fn shipped(name: &str, game: &str) -> Option<Vec<u8>> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../.local/games/versions")
            .join(name);
        let exe = std::fs::read(dir.join(format!("KEEN{}.EXE", &game[4..]))).ok()?;
        load_image(&exe)
    }

    /// Every release in the table is one in `.local/games/versions`, with
    /// the tile info where it says (the same as v1.31's), the "done" tiles
    /// as the source has them and, for Keen 1, the pogo's start value
    /// where a new game's start values are set: after the lives
    /// (`C7 06 <lives> 04 00 C7 06 <lives+2> nn 00`), at gamestate + 6,
    /// which is lives - 50.
    ///
    /// `cargo test --lib new_levels::release -- --ignored`
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn releases_as_shipped() {
        let folders = [
            ("keen1", "Commander Keen 1 December Beta"),
            ("keen1", "Commander Keen 1 v1.1"),
            ("keen1", "Commander Keen 1 v1.3"),
            ("keen1", "Commander Keen 1 v1.31"),
            ("keen1", "Commander Keen 1 v1.32"),
            ("keen1", "Commander Keen 1 v1.34"),
            ("keen2", "Commander Keen 2 v1.0"),
            ("keen2", "Commander Keen 2 v1.1"),
            ("keen2", "Commander Keen 2 v.1.31"),
            ("keen2", "Commander Keen 2 v1.32"),
            ("keen3", "Commander Keen 3 v1.0"),
            ("keen3", "Commander Keen 3 v1.1"),
            ("keen3", "Commander Keen 3 v1.31"),
            ("keen3", "Commander Keen 3 v1.32"),
        ];
        let reference = |game: &str| {
            let (name, at) = match game {
                "keen1" => ("Commander Keen 1 v1.31", 0x130F8),
                "keen2" => ("Commander Keen 2 v.1.31", 0x17828),
                _ => ("Commander Keen 3 v1.31", 0x198C8),
            };
            shipped(name, game).unwrap()[at..at + tiles(game) * 12].to_vec()
        };
        for (game, name) in folders {
            let image = shipped(name, game).unwrap_or_else(|| panic!("{name}"));
            let release = identify(game, &image).unwrap_or_else(|| panic!("{name} unknown"));
            let info = release.tile_info;
            assert_eq!(
                image[info..info + tiles(game) * 12],
                reference(game),
                "{name}: tile info"
            );
            let done = DoneCode::find(&image).unwrap().tiles(&image).unwrap();
            let expected = if game == "keen3" {
                DoneTiles {
                    single: 56,
                    wide: [52, 53, 54, 55],
                }
            } else {
                DoneTiles {
                    single: 77,
                    wide: [78, 79, 80, 81],
                }
            };
            assert_eq!(done, expected, "{name}: done tiles");
            if let Some(pogo) = release.pogo {
                let lives = image
                    .windows(12)
                    .find_map(|w| {
                        (w[..2] == [0xC7, 0x06]
                            && w[4..8] == [0x04, 0x00, 0xC7, 0x06]
                            && u16::from_le_bytes([w[8], w[9]])
                                == u16::from_le_bytes([w[2], w[3]]) + 2
                            && w[11] == 0)
                            .then(|| u16::from_le_bytes([w[2], w[3]]))
                    })
                    .unwrap();
                let address = (lives - 50 + 6).to_le_bytes();
                assert_eq!(
                    image[pogo - 4..pogo + 2],
                    [0xC7, 0x06, address[0], address[1], 0, 0],
                    "{name}: pogo"
                );
            }
        }
        assert_eq!(folders.len(), RELEASES.len());
    }
}
