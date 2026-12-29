//! Patch files as the episodes' patchers read them, and the files a profile
//! runs them on: shared by one-button firing and custom patches.

use std::fs;
use std::path::{Path, PathBuf};

use crate::catalog::Game;
use crate::error::Result;
use crate::recipe::{self, Recipe};

/// What a profile runs: patch files for the episode's patcher, or an
/// executable directly.
#[derive(Debug, PartialEq, Eq)]
pub enum Target {
    Patch(PathBuf),
    Exe(PathBuf),
}

/// Files as DOS sees them in a stack of directories: the first one that
/// has a name wins, case-insensitively, long names also by their 8.3 alias.
pub struct Files<'a>(pub &'a [&'a Path]);

impl Files<'_> {
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        let name = name.trim_start_matches(".\\").trim_start_matches("C:\\");
        self.0.iter().find_map(|dir| {
            let files: Vec<(String, PathBuf)> = fs::read_dir(dir)
                .ok()?
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
                .collect();
            let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
            files
                .iter()
                .position(|(n, _)| n.eq_ignore_ascii_case(name))
                .or_else(|| {
                    recipe::short_names(&names)
                        .iter()
                        .position(|s| s.eq_ignore_ascii_case(name))
                })
                .map(|i| files[i].1.clone())
        })
    }

    /// `name`, or `name` with one of `exts` added, as batch files spell it.
    pub fn find_with(&self, name: &str, exts: &[&str]) -> Option<PathBuf> {
        self.find(name)
            .or_else(|| exts.iter().find_map(|e| self.find(&format!("{name}.{e}"))))
    }

    pub fn names(&self) -> Vec<String> {
        self.0
            .iter()
            .filter_map(|dir| fs::read_dir(dir).ok())
            .flatten()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }

    pub fn episode_exe(&self, game: &Game) -> Option<PathBuf> {
        game.executables.iter().find_map(|e| self.find(e))
    }
}

/// What `recipe` runs; empty if it can't be told.
pub fn targets(game: &Game, recipe: &Recipe, files: &Files) -> Vec<Target> {
    match recipe {
        Recipe::Patch { patch, .. } => files.find(patch).map(Target::Patch).into_iter().collect(),
        // A launcher that runs the patcher, as Keen Q's KEENQ.COM, gets the
        // patch in each patch file it names: it may swap them around. The
        // Prisoner's Dilemma's DILEMMA.EXE, packed, puts together one that
        // starts with `patch1.ck6` or `patch2.ck6`.
        Recipe::Program { program, .. } => {
            let Some(path) = files.find(program) else {
                return Vec::new();
            };
            let names = files.names();
            let program = fs::read(&path).unwrap_or_default();
            let program = keen_graphics::unpack_exe(&program).unwrap_or(program);
            let patches: Vec<Target> =
                recipe::files_named_in(&program, names.iter().map(String::as_str))
                    .into_iter()
                    .filter_map(|n| files.find(n))
                    .filter(|p| {
                        p.extension().is_some_and(|e| e.eq_ignore_ascii_case("PAT"))
                            || starts_patch_file(p)
                    })
                    .map(Target::Patch)
                    .collect();
            if patches.is_empty() {
                vec![Target::Exe(path)]
            } else {
                patches
            }
        }
        Recipe::Episode => files
            .episode_exe(game)
            .map(Target::Exe)
            .into_iter()
            .collect(),
        Recipe::Batch { file } => {
            let Some(text) = files.find(file).and_then(|p| fs::read(p).ok()) else {
                return Vec::new();
            };
            let mut out = Vec::new();
            for cmd in recipe::batch_commands(&String::from_utf8_lossy(&text)) {
                let program = files.find_with(&cmd[0], &["EXE", "COM"]);
                let name = program.as_ref().and_then(|p| p.file_name());
                let name = name.map(|n| n.to_string_lossy().into_owned());
                if program.as_deref().is_some_and(recipe::is_patcher_at) {
                    out.extend(
                        cmd.get(1)
                            .and_then(|p| files.find_with(p, &["PAT"]))
                            .map(Target::Patch),
                    );
                } else if game
                    .executables
                    .iter()
                    .any(|e| name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(e)))
                {
                    out.extend(program.map(Target::Exe));
                }
            }
            out
        }
    }
}

/// Whether a file starts as a patch file does, with `%ext`, whatever its
/// name. Not one a launcher adds to another, as `patch3.ck6` of The
/// Prisoner's Dilemma.
fn starts_patch_file(path: &Path) -> bool {
    fs::read(path).is_ok_and(|text| {
        first_word(&text).is_some_and(|first| first.eq_ignore_ascii_case(b"%ext"))
    })
}

/// The first word of a patch file, past the comments.
fn first_word(text: &[u8]) -> Option<&[u8]> {
    text.split(|&b| b == b'\n')
        .map(<[u8]>::trim_ascii)
        .find(|line| !line.is_empty() && !line.starts_with(b"#"))
        .and_then(|line| line.split(u8::is_ascii_whitespace).next())
}

/// The text of `patch`, one of the patch files `recipe` runs from `files`,
/// as the patcher gets it: a launcher may add another it names, which goes on
/// without an `%ext`, as The Prisoner's Dilemma's does `patch3.ck6`.
pub fn patch_text(recipe: &Recipe, patch: &Path, files: &Files) -> Option<String> {
    let mut text = fs::read(patch).ok()?;
    if let Recipe::Program { program, .. } = recipe
        && let Some(program) = files.find(program).and_then(|p| fs::read(p).ok())
    {
        let program = keen_graphics::unpack_exe(&program).unwrap_or(program);
        let names = files.names();
        let mut added = Vec::new();
        for name in recipe::files_named_in(&program, names.iter().map(String::as_str)) {
            let Some(path) = files.find(name).filter(|p| !added.contains(p)) else {
                continue;
            };
            if let Ok(more) = fs::read(&path)
                && first_word(&more).is_some_and(goes_on)
            {
                text.push(b'\n');
                text.extend(more);
                added.push(path);
            }
        }
    }
    Some(String::from_utf8_lossy(&text).into_owned())
}

/// Whether a patch file whose first word is `word` goes on from another.
fn goes_on(word: &[u8]) -> bool {
    [
        &b"%version"[..],
        b"%patch",
        b"%patchfile",
        b"%maphead",
        b"%gamemaps",
        b"%egahead",
        b"%egagraph",
        b"%audio",
        b"%level.name",
        b"%level.entry",
    ]
    .iter()
    .any(|d| word.eq_ignore_ascii_case(d))
}

/// The load image of an executable, unpacked if LZEXE or PKLITE packed it.
pub fn image(exe: &Path) -> Option<Vec<u8>> {
    keen_graphics::load_image(&fs::read(exe).ok()?).ok()
}

/// The load image `target` runs, with its patch file's writes for
/// `version`, the version as patch files call it.
pub fn target_image(game: &Game, target: &Target, files: &Files, version: &str) -> Option<Vec<u8>> {
    match target {
        Target::Exe(exe) => image(exe),
        Target::Patch(patch) => files.episode_exe(game).and_then(|exe| {
            let mut image = image(&exe)?;
            let text = fs::read(patch).ok()?;
            apply_writes(&mut image, &String::from_utf8_lossy(&text), files, version);
            Some(image)
        }),
    }
}

/// Writes the executable at `path` back unpacked, its load image
/// as `change` leaves it. One that can't be unpacked stays as it is. For
/// writes that leave the relocations alone; else there's [`patch_exe`].
pub fn change_exe(path: &Path, change: impl FnOnce(&mut [u8])) -> Result<()> {
    let Ok(mut exe) = keen_graphics::unpack_exe(&fs::read(path)?) else {
        return Ok(());
    };
    let header = usize::from(u16::from_le_bytes([exe[8], exe[9]])) * 16;
    change(&mut exe[header..]);
    fs::write(path, exe)?;
    Ok(())
}

/// The unpacked executable `exe` with `writes`, each an offset into the load
/// image and its bytes. Relocations inside them go; the words at `segments`,
/// offsets into the load image, get relocated instead. `None` if a write
/// goes past the image.
pub fn patch_exe(exe: &[u8], writes: &[(usize, &[u8])], segments: &[usize]) -> Option<Vec<u8>> {
    let word = |at: usize| {
        exe.get(at..at + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
    };
    let (last, pages, count) = (word(2)?, word(4)?, usize::from(word(6)?));
    let (header, table) = (usize::from(word(8)?) * 16, usize::from(word(0x18)?));
    let end = usize::from(pages) * 512
        - if last == 0 {
            0
        } else {
            512 - usize::from(last)
        };
    let image = exe.get(header..end.min(exe.len()))?;
    let mut image = image.to_vec();
    for &(offset, bytes) in writes {
        image
            .get_mut(offset..offset + bytes.len())?
            .copy_from_slice(bytes);
    }
    let written = |at: usize| {
        writes
            .iter()
            .any(|&(offset, bytes)| at + 1 >= offset && at < offset + bytes.len())
    };
    let mut relocs: Vec<usize> = (0..count)
        .map(|i| {
            let (off, seg) = (word(table + i * 4)?, word(table + i * 4 + 2)?);
            Some(usize::from(seg) * 16 + usize::from(off))
        })
        .collect::<Option<_>>()?;
    relocs.retain(|&at| !written(at));
    relocs.extend(segments);

    let header_len = (table + relocs.len() * 4).next_multiple_of(16);
    let size = header_len + image.len();
    let mut out = exe[..table.min(header)].to_vec();
    out.resize(table, 0);
    for at in &relocs {
        out.extend(((at & 0xF) as u16).to_le_bytes());
        out.extend(u16::try_from(at >> 4).ok()?.to_le_bytes());
    }
    out.resize(header_len, 0);
    let set =
        |out: &mut Vec<u8>, at: usize, w: u16| out[at..at + 2].copy_from_slice(&w.to_le_bytes());
    set(&mut out, 2, (size % 512) as u16);
    set(&mut out, 4, u16::try_from(size.div_ceil(512)).ok()?);
    set(&mut out, 6, u16::try_from(relocs.len()).ok()?);
    set(&mut out, 8, u16::try_from(header_len / 16).ok()?);
    out.extend(image);
    out.extend(exe.get(end..).unwrap_or_default());
    Some(out)
}

/// `text` with `lines` added before its `%end`, in a `%version` section
/// for `version`, the version they're for: always with `own_section`, else
/// only where a section for one version would hold them otherwise. The
/// oldest CKPatches (CK1PATCH of 9608 bytes, for one) and MultiMania's
/// KDrPatch 0.9.0 write nothing after a `%version` line, but for
/// `%version all`.
pub fn with_lines(text: &[u8], lines: &str, version: &str, own_section: bool) -> Vec<u8> {
    let mut at = text.len();
    let mut one_version = false;
    let mut start = 0;
    for line in text.split_inclusive(|&b| b == b'\n') {
        let line_text = String::from_utf8_lossy(line);
        let mut words = line_text.split_whitespace();
        let first = words.next().unwrap_or("");
        if first.eq_ignore_ascii_case("%end") {
            at = start;
            break;
        }
        if first.eq_ignore_ascii_case("%version") {
            one_version = !words.next().is_some_and(|v| v.eq_ignore_ascii_case("all"));
        }
        start += line.len();
    }
    let mut block = String::new();
    if at > 0 && text[at - 1] != b'\n' {
        block.push('\n');
    }
    if one_version || own_section {
        block.push_str("\n%version ");
        block.push_str(version);
    }
    block.push_str(lines);
    block.push('\n');
    let mut out = text[..at].to_vec();
    out.extend(block.as_bytes());
    out.extend(&text[at..]);
    out
}

/// Writes what a patch file's `%patch` and `%patchfile` lines change into
/// `image`, as the patcher would for `version`.
pub fn apply_writes(image: &mut [u8], text: &str, files: &Files, version: &str) {
    let mut write = |offset: usize, bytes: &[u8]| {
        for (i, b) in bytes.iter().enumerate() {
            if let Some(slot) = image.get_mut(offset + i) {
                *slot = *b;
            }
        }
    };
    // Directives with the text up to the next one: values may go on over
    // several lines.
    let text = without_comments(text.split('\u{1A}').next().unwrap_or(""));
    let wanted = version.to_ascii_uppercase();
    let mut version: Option<String> = None;
    for directive in text.split('%').skip(1) {
        let tokens = tokens(directive);
        let Some(name) = tokens.first() else { continue };
        let name = name.to_ascii_lowercase();
        if name == "end" {
            break;
        }
        if name == "version" {
            version = tokens.get(1).map(|v| v.to_ascii_uppercase());
            continue;
        }
        if version
            .as_deref()
            .is_some_and(|v| *v != wanted && v != "ALL")
        {
            continue;
        }
        let Some(offset) = tokens.get(1).and_then(|t| number(t)) else {
            continue;
        };
        match name.as_str() {
            "patch" => {
                let mut bytes = Vec::new();
                for token in &tokens[2..] {
                    let Some(value) = value(token) else { break };
                    bytes.extend(value);
                }
                write(offset as usize, &bytes);
            }
            "patchfile" => {
                if let Some(data) = tokens
                    .get(2)
                    .and_then(|n| files.find(n.trim_matches('"')))
                    .and_then(|p| fs::read(p).ok())
                {
                    // `[seek [length]]`: where to start in the file, and
                    // the most bytes to take.
                    let part = |i: usize| tokens.get(i).and_then(|t| number(t));
                    let data = data
                        .get(part(3).unwrap_or(0) as usize..)
                        .unwrap_or_default();
                    let length = part(4).map_or(data.len(), |n| data.len().min(n as usize));
                    write(offset as usize, &data[..length]);
                }
            }
            _ => {}
        }
    }
}

/// A patch file without its comments: `#` to the end of its line, outside
/// quoted strings, as CKPatch reads it. Values go on after a comment on the
/// next line (`$53 # push bx`), and a `%` in a comment starts nothing.
pub fn without_comments(text: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            let mut quoted = false;
            let end = line
                .char_indices()
                .find(|&(_, c)| {
                    if c == '"' {
                        quoted = !quoted;
                    }
                    c == '#' && !quoted
                })
                .map(|(i, _)| i);
            match end {
                Some(i) if line.ends_with('\n') => format!("{}\n", &line[..i]),
                Some(i) => line[..i].to_string(),
                None => line.to_string(),
            }
        })
        .collect()
}

/// Words, with quoted strings kept whole (quotes included).
pub fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '"' {
            let mut s = String::from(chars.next().unwrap());
            for c in chars.by_ref() {
                s.push(c);
                if c == '"' {
                    break;
                }
            }
            out.push(s);
        } else {
            let mut s = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                s.push(c);
                chars.next();
            }
            out.push(s);
        }
    }
    out
}

/// `$1F2B`, `0x1F2B` or decimal.
pub fn number(token: &str) -> Option<u32> {
    if let Some(hex) = token
        .strip_prefix('$')
        .or_else(|| token.strip_prefix("0x"))
        .or_else(|| token.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        token.parse().ok()
    }
}

/// A `%patch` value: a byte, a word (`$1234W`), a long (`$12345678L`) or a
/// quoted string. Words and longs the patcher relocates (`$1234RW`,
/// `$12345678RL`) count as written, as in a load image at segment 0.
pub fn value(token: &str) -> Option<Vec<u8>> {
    if let Some(s) = token.strip_prefix('"') {
        return Some(s.strip_suffix('"').unwrap_or(s).bytes().collect());
    }
    let upper = token.to_ascii_uppercase();
    let upper = match upper
        .strip_suffix("RW")
        .or_else(|| upper.strip_suffix("RL"))
    {
        Some(n) => format!("{n}{}", &upper[upper.len() - 1..]),
        None => upper,
    };
    if let Some(n) = upper.strip_suffix('W') {
        return Some(u16::try_from(number(n)?).ok()?.to_le_bytes().to_vec());
    }
    if let Some(n) = upper.strip_suffix('L') {
        return Some(number(n)?.to_le_bytes().to_vec());
    }
    Some(vec![u8::try_from(number(token)?).ok()?])
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::source::testutil::write_folder;

    #[test]
    fn patch_files_without_end_or_versions() {
        let out = with_lines(b"%ext ck1\r\n%patch $10 $01", "\n# x\n", "1.4", false);
        assert_eq!(out, b"%ext ck1\r\n%patch $10 $01\n\n# x\n\n");
    }

    #[test]
    fn lines_get_a_section_for_their_version() {
        let plain = b"%ext ck4\n%patch $10 $01\n%end\n";
        assert_eq!(
            with_lines(plain, "\n%patch $20 $02", "1.4", true),
            b"%ext ck4\n%patch $10 $01\n\n%version 1.4\n%patch $20 $02\n%end\n"
        );
        let sections = b"%ext ck4\n%version 1.0\n%patch $10 $01\n%end\n";
        assert_eq!(
            with_lines(sections, "\n%patch $20 $02", "1.4", false),
            b"%ext ck4\n%version 1.0\n%patch $10 $01\n\n%version 1.4\n%patch $20 $02\n%end\n"
        );
        // As The Last Moon, whose old patcher knows no other section.
        let all = b"%ext ck1\n%version 1.0\n%version All\n%patch $10 $01\n%end\n";
        assert_eq!(
            with_lines(all, "\n%patch $20 $02", "1.31", false),
            b"%ext ck1\n%version 1.0\n%version All\n%patch $10 $01\n\n%patch $20 $02\n%end\n"
        );
    }

    #[test]
    fn patchfile_takes_a_part_of_the_file() {
        // `%patchfile <offset> <file> [seek [length]]`, as Shadow Jack.
        let tmp = tempfile::tempdir().unwrap();
        write_folder(tmp.path(), &[("DATA.BIN", b"abcdef")]);
        let dirs = [tmp.path()];
        let written = |line: &str| {
            let mut image = *b"........";
            let text = format!("%ext ck1\n%patchfile {line}\n%end\n");
            apply_writes(&mut image, &text, &Files(&dirs), "1.31");
            String::from_utf8(image.to_vec()).unwrap()
        };
        assert_eq!(written("$1 DATA.BIN"), ".abcdef.");
        assert_eq!(written("$1 DATA.BIN $4"), ".ef.....");
        assert_eq!(written("$1 DATA.BIN 1 $2 # a part"), ".bc.....");
        // No more than there is.
        assert_eq!(written("$1 DATA.BIN 4 100"), ".ef.....");
        assert_eq!(written("$1 DATA.BIN 100 1"), "........");
    }

    #[test]
    fn basic_launchers_name_patch_files() {
        // As Keen -6's KEEN-6.EXE: code follows the text without a gap.
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let text = b"ck1patch keen1.zat";
        let menu = |length: u8| [b"\x01\0", &[length, 0, b'v', 0][..], text, b"H\0\xB2"].concat();
        write_folder(
            dir,
            &[
                ("MENU.EXE", &menu(18)),
                ("OTHER.EXE", &menu(19)),
                ("KEEN1.ZAT", b"# a mod\n%ext ck1\n%end\n"),
            ],
        );
        let run = |program: &str| {
            let recipe = Recipe::Program {
                program: program.into(),
                args: Vec::new(),
            };
            let keen1 = crate::catalog::game("keen1").unwrap();
            targets(keen1, &recipe, &Files(&[dir]))
        };
        assert_eq!(run("MENU.EXE"), [Target::Patch(dir.join("KEEN1.ZAT"))]);
        // A name that goes on is another one.
        assert_eq!(run("OTHER.EXE"), [Target::Exe(dir.join("OTHER.EXE"))]);
    }

    #[test]
    fn launchers_patch_files_by_any_name() {
        // As The Prisoner's Dilemma's DILEMMA.EXE: `patch3.ck6` goes after
        // one of the others, and `patch.ck6` isn't there yet.
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write_folder(
            dir,
            &[
                (
                    "MENU.EXE",
                    b"ck6patch.exe\0patch.ck6\0patch1.ck6\0patch3.ck6\0patch2.ck6\0help.ck6\0",
                ),
                ("CK6PATCH.EXE", b"p"),
                ("patch1.ck6", b"# Keen\r\n\r\n%EXT ck6\r\n"),
                ("patch2.ck6", b"%ext\tck6\n"),
                ("patch3.ck6", b"%patch $10 $01\n%end\n"),
                ("patch4.ck6", b"%ext ck6\n%end\n"),
                ("HELP.CK6", b"%extra help"),
            ],
        );
        let menu = Recipe::Program {
            program: "MENU.EXE".into(),
            args: Vec::new(),
        };
        let keen6 = crate::catalog::game("keen6").unwrap();
        assert_eq!(
            targets(keen6, &menu, &Files(&[dir])),
            ["patch1.ck6", "patch2.ck6"].map(|n| Target::Patch(dir.join(n)))
        );
        let text = |recipe: &Recipe, n: &str| patch_text(recipe, &dir.join(n), &Files(&[dir]));
        assert_eq!(
            text(&menu, "patch2.ck6").unwrap(),
            "%ext\tck6\n\n%patch $10 $01\n%end\n"
        );
        let patch = Recipe::Patch {
            patcher: "CK6PATCH.EXE".into(),
            patch: "patch2.ck6".into(),
            args: Vec::new(),
        };
        assert_eq!(text(&patch, "patch2.ck6").unwrap(), "%ext\tck6\n");
    }

    #[test]
    fn comments_end_at_their_line() {
        let text = "%ext ck6\n%version 1.4 # 50% faster\n%patch $1\n\t$53 # push bx\n\
            \t$50\t\t# push ax, %patch $0 $FF\n\t\"a#b\" $00W # text\n%end\n";
        let mut image = vec![0u8; 8];
        apply_writes(&mut image, text, &Files(&[]), "1.4");
        assert_eq!(image, [0, 0x53, 0x50, b'a', b'#', b'b', 0, 0]);
    }

    #[test]
    fn writes_follow_the_version() {
        let tmp = tempfile::tempdir().unwrap();
        write_folder(tmp.path(), &[("DATA.BIN", b"xy")]);
        let dirs = [tmp.path()];
        let text = "%ext ck4\n%patch $0 $01\n%version 1.0\n%patch $1 $02\n\
            %version 1.4\n%patch $2 $03 $04W\n%patchfile $5 DATA.BIN\n\
            %version all\n%patch $7 \"z\"\n%end\n%patch $8 $09\n";
        let mut image = vec![0u8; 9];
        apply_writes(&mut image, text, &Files(&dirs), "1.4");
        assert_eq!(image, [1, 0, 3, 4, 0, b'x', b'y', b'z', 0]);
    }

    /// An unpacked executable: header with `relocs`, then `image`.
    pub fn exe(relocs: &[(u16, u16)], image: &[u8]) -> Vec<u8> {
        let header = (0x1C + relocs.len() * 4).next_multiple_of(16);
        let size = header + image.len();
        let mut out = vec![0u8; 0x1C];
        out[..2].copy_from_slice(b"MZ");
        out[2..4].copy_from_slice(&((size % 512) as u16).to_le_bytes());
        out[4..6].copy_from_slice(&(size.div_ceil(512) as u16).to_le_bytes());
        out[6..8].copy_from_slice(&(relocs.len() as u16).to_le_bytes());
        out[8..10].copy_from_slice(&((header / 16) as u16).to_le_bytes());
        out[0x18] = 0x1C;
        for (off, seg) in relocs {
            out.extend(off.to_le_bytes());
            out.extend(seg.to_le_bytes());
        }
        out.resize(header, 0);
        out.extend(image);
        out
    }

    #[test]
    fn patched_executables_keep_their_relocations_right() {
        let image: Vec<u8> = (0..0x40).collect();
        // Relocations at 0x02, 0x11 (1:1) and 0x30.
        let before = exe(&[(2, 0), (1, 1), (0, 3)], &image);
        let mut tail = before.clone();
        tail.extend(b"overlay");
        let out = patch_exe(&tail, &[(0x10, &[0xAA, 0xBB, 0xCC])], &[0x20, 0x3E]).unwrap();
        let mut patched = image.clone();
        patched[0x10..0x13].copy_from_slice(&[0xAA, 0xBB, 0xCC]);
        let mut want = exe(&[(2, 0), (0, 3), (0, 2), (0xE, 3)], &patched);
        want.extend(b"overlay");
        assert_eq!(out, want);
        // A word that starts just before a write is written over too.
        let out = patch_exe(&before, &[(0x03, &[0])], &[]).unwrap();
        assert_eq!(out[6], 2);
        assert_eq!(patch_exe(&before, &[(0x3F, &[0, 0])], &[]), None);
    }

    #[test]
    fn patch_values() {
        assert_eq!(value("$5065W"), Some(vec![0x65, 0x50]));
        assert_eq!(value("$12345678L"), Some(vec![0x78, 0x56, 0x34, 0x12]));
        assert_eq!(value("0x1F"), Some(vec![0x1F]));
        assert_eq!(value("\"Hi\""), Some(b"Hi".to_vec()));
        assert_eq!(value("$1931RW"), Some(vec![0x31, 0x19]));
        assert_eq!(value("$00011931rl"), Some(vec![0x31, 0x19, 0x01, 0x00]));
        assert_eq!(value("$100"), None);
        assert_eq!(value("#comment"), None);
        assert_eq!(
            tokens("patch $1 \"a b\" $2"),
            ["patch", "$1", "\"a b\"", "$2"]
        );
    }
}
