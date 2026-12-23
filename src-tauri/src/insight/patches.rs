//! Which known patches a mod makes to the game's program
//! (`.local/plans/mod-insight.md`, phase 4): those KeenWiki describes that
//! mods use most, listed in `catalog/known-patches.json`.

use std::ops::Range;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::patchfile::{number, tokens, value};

const WIKI: &str = "https://keenwiki.shikadi.net/wiki/Patch:";

/// A patch as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KnownPatch {
    /// What it changes, for players.
    pub name: Names,
    /// Its page on KeenWiki.
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Type)]
pub struct Names {
    pub en: String,
    pub de: String,
}

#[derive(Deserialize)]
struct Entry {
    name: Names,
    /// Without `Patch:`.
    page: String,
    /// The ways it's made; any will do.
    fits: Vec<Fit>,
}

#[derive(Deserialize)]
struct Fit {
    game: String,
    sites: Vec<Site>,
}

/// Bytes in the load image. Only where they were as listed is the program
/// the release the patch is for.
#[derive(Deserialize)]
struct Site {
    at: String,
    was: String,
    /// `..` for a byte that mods choose.
    now: String,
}

/// [`Site`], read.
struct Bytes {
    at: usize,
    was: Vec<u8>,
    now: Vec<Option<u8>>,
}

impl Site {
    fn read(&self) -> Option<Bytes> {
        let byte = |b: &str| u8::from_str_radix(b, 16).ok();
        Some(Bytes {
            at: usize::from_str_radix(&self.at, 16).ok()?,
            was: self
                .was
                .split_whitespace()
                .map(byte)
                .collect::<Option<_>>()?,
            now: self
                .now
                .split_whitespace()
                .map(|b| match b {
                    ".." => Some(None),
                    b => byte(b).map(Some),
                })
                .collect::<Option<_>>()?,
        })
    }
}

impl Bytes {
    fn range(&self) -> Range<usize> {
        self.at..self.at + self.was.len()
    }

    fn made(&self, original: &[u8], image: &[u8]) -> bool {
        original.get(self.range()) == Some(&self.was[..])
            && image.get(self.range()).is_some_and(|bytes| {
                bytes
                    .iter()
                    .zip(&self.now)
                    .all(|(b, now)| now.is_none_or(|n| n == *b))
            })
    }
}

/// An entry with the bytes for each game.
type Known = (Entry, Vec<(String, Vec<Bytes>)>);

static KNOWN: LazyLock<Vec<Known>> = LazyLock::new(|| {
    let entries: Vec<Entry> =
        serde_json::from_str(include_str!("../../catalog/known-patches.json"))
            .expect("bundled known-patches.json is invalid");
    entries
        .into_iter()
        .map(|e| {
            let fits = e
                .fits
                .iter()
                .map(|f| {
                    let sites = f.sites.iter().map(Site::read).collect::<Option<_>>();
                    (f.game.clone(), sites.expect("bytes in known-patches.json"))
                })
                .collect();
            (e, fits)
        })
        .collect()
});

/// The known patches that turned `original` into `image`, both the program
/// of `game_id`, and how many of the patch file's `%patch` lines (`writes`,
/// what follows the word) belong to none of them. Lines that write texts
/// aren't counted, the page lists those.
pub fn known(
    game_id: &str,
    original: &[u8],
    image: &[u8],
    writes: &[&str],
) -> (Vec<KnownPatch>, u32) {
    let mut found = Vec::new();
    let mut places: Vec<Range<usize>> = Vec::new();
    for (entry, fits) in KNOWN.iter() {
        let fit = fits
            .iter()
            .find(|(game, sites)| game == game_id && sites.iter().all(|s| s.made(original, image)));
        if let Some((_, sites)) = fit {
            places.extend(sites.iter().map(Bytes::range));
            found.push(KnownPatch {
                name: entry.name.clone(),
                url: format!("{WIKI}{}", entry.page),
            });
        }
    }
    let others = writes
        .iter()
        .filter(|w| !w.contains('"'))
        .filter_map(|w| write_of(w))
        .filter(|(at, bytes)| {
            let end = at + bytes.len();
            !places.iter().any(|p| p.start < end && *at < p.end)
        })
        .count();
    (found, others as u32)
}

/// Where a `%patch` line writes and what.
fn write_of(write: &str) -> Option<(usize, Vec<u8>)> {
    let tokens = tokens(write);
    let at = number(tokens.first()?)? as usize;
    Some((
        at,
        tokens[1..]
            .iter()
            .map_while(|t| value(t))
            .flatten()
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Names of the patches found and how many others, in a Keen 4 program
    /// that is as shipped where `known-patches.json` looks.
    fn found(writes: &[&str]) -> (Vec<String>, u32) {
        let mut original = vec![0; 0x40000];
        for (_, fits) in KNOWN.iter() {
            for site in fits.iter().filter(|(g, _)| g == "keen4").flat_map(|f| &f.1) {
                original[site.range()].copy_from_slice(&site.was);
            }
        }
        let mut image = original.clone();
        for write in writes {
            let (at, bytes) = write_of(write).unwrap();
            image[at..at + bytes.len()].copy_from_slice(&bytes);
        }
        let (known, others) = known("keen4", &original, &image, writes);
        (known.into_iter().map(|k| k.name.en).collect(), others)
    }

    #[test]
    fn known_patches_by_their_bytes() {
        assert_eq!(
            found(&["$123F9 $EB"]),
            (vec!["The Dopefish never eats Keen".into()], 0)
        );
        // Other bytes there are another patch, and half of one is none.
        assert_eq!(found(&["$123F9 $90"]), (vec![], 1));
        assert_eq!(found(&["$103D0 $EB"]), (vec![], 1));
    }

    #[test]
    fn others_are_counted_without_texts() {
        // Written in two parts, with one byte that's the mod's choice.
        let wetsuit = [
            "$12A30 $55 $8B $EC $56 $57 $8B $7E $06 $8B $76 $08 $83 $3C",
            "$12A3D $05 $75 $2A $C7 $06 $7A5CW $0001W $B8 $002DW $50 $9A $187409F1RL",
            "$12A4F $83 $C4 $02 $9A $0E8F0AE2RL $9A $16540D59RL $57",
        ];
        let other = ["$100 $90", "$200 \"Hello\" $00", "$300 $1234W"];
        let (names, others) = found(&[&wetsuit[..], &other[..]].concat());
        assert_eq!(names, ["Finding the wetsuit doesn’t finish the level"]);
        assert_eq!(others, 2);
    }

    #[test]
    fn only_in_the_release_it_is_for() {
        let mut image = vec![0; 0x20000];
        let original = image.clone();
        image[0x123F9] = 0xEB;
        assert_eq!(
            known("keen4", &original, &image, &["$123F9 $EB"]),
            (vec![], 1)
        );
    }

    #[test]
    fn the_list_is_sound() {
        let mut names: Vec<&str> = KNOWN.iter().map(|(e, _)| e.name.en.as_str()).collect();
        let all = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all, "a name is used twice");
        for (e, fits) in KNOWN.iter() {
            assert!(
                !e.name.en.is_empty() && !e.name.de.is_empty(),
                "{}",
                e.name.en
            );
            for (game, sites) in fits {
                assert!(
                    crate::catalog::game(game).is_some(),
                    "{}: {game}",
                    e.name.en
                );
                assert!(!sites.is_empty(), "{}", e.name.en);
                for s in sites {
                    assert_eq!(s.was.len(), s.now.len(), "{} {:X}", e.name.en, s.at);
                    let changes = s
                        .was
                        .iter()
                        .zip(&s.now)
                        .any(|(w, n)| n.is_some_and(|n| n != *w));
                    assert!(changes, "{} {:X} changes nothing", e.name.en, s.at);
                }
            }
        }
    }

    /// `was` in `known-patches.json` against the releases most mods are for.
    ///
    /// `cargo test --lib insight::patches -- --ignored`
    #[test]
    #[ignore = "needs .local/games/versions"]
    fn as_shipped() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.local/games/versions");
        for (game, exe) in [
            ("keen1", "Commander Keen 1 v1.31/KEEN1.EXE"),
            ("keen2", "Commander Keen 2 v.1.31/KEEN2.EXE"),
            ("keen3", "Commander Keen 3 v1.31/KEEN3.EXE"),
            ("keen4", "Commander Keen 4 v1.4/KEEN4E.EXE"),
            ("keen5", "Commander Keen 5 v1.4/KEEN5E.EXE"),
            ("keen6", "Commander Keen 6 v1.4/KEEN6.EXE"),
            ("kdreams", "Keen Dreams v1.13 Shareware/KDREAMS.EXE"),
        ] {
            let image = keen_graphics::load_image(&std::fs::read(root.join(exe)).unwrap()).unwrap();
            for (e, fits) in KNOWN.iter() {
                for s in fits.iter().filter(|(g, _)| g == game).flat_map(|f| &f.1) {
                    assert_eq!(
                        image.get(s.range()),
                        Some(&s.was[..]),
                        "{} {game} {:X}",
                        e.name.en,
                        s.at
                    );
                }
            }
        }
    }
}
