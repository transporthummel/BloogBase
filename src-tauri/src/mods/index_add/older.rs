//! Older downloads of a mod's KeenWiki page as further `downloads` of its
//! entry, so the app knows those versions too in a player's own folder or
//! ZIP (by their `fingerprint`, standalone mods also by `programs`). The
//! page lists its downloads newest first; what follows the entry's newest
//! one there is taken, when it starts as the entry says (or, for a
//! standalone mod, with a program of its own).

use std::fs;
use std::path::Path;

use crate::detect::sha256_hex;
use crate::keenwiki::{self, WikiDownload, WikiMod};
use crate::recipe::Recipe;
use crate::source::{Source, split_dir};

use super::super::analyze::analyze;
use super::{fingerprint, fingerprint_yaml, quoted, recipe_yaml, repo, scalar, versions_named};

/// The entry older downloads go into.
pub(super) struct Target<'a> {
    pub game: &'a str,
    /// The entry's recipe, then its `versionRecipes`.
    pub recipes: Vec<&'a Recipe>,
    pub standalone: bool,
    /// Its downloads list `programs` (a source mod's do).
    pub programs: bool,
    pub cover: Option<&'a str>,
    pub root: Option<&'a str>,
    /// Game versions it works with; empty: any.
    pub requires: &'a [String],
    /// Its downloads can't start with a recipe of their own.
    pub variants: bool,
    /// The newest download's URL and version.
    pub newest_url: &'a str,
    pub newest_version: Option<&'a str>,
}

/// What became of the page's older downloads.
#[derive(Default)]
pub(super) struct Older {
    /// One YAML block per download taken, to go after the entry's own.
    pub blocks: Vec<String>,
    /// The versions taken, as they're listed.
    pub taken: Vec<String>,
    /// Why each of the others wasn't.
    pub left: Vec<String>,
}

/// The page's downloads after `target`'s newest one, without mirrors.
/// Where the page doesn't list the newest, all but its first.
pub(super) fn candidates<'a>(
    downloads: &'a [WikiDownload],
    newest_url: &str,
) -> Vec<&'a WikiDownload> {
    let from = downloads
        .iter()
        .position(|d| keenwiki::same_url(&d.url, newest_url))
        .map_or(1, |i| i + 1);
    downloads
        .iter()
        .skip(from)
        .filter(|d| !d.label.to_ascii_lowercase().contains("mirror"))
        .collect()
}

/// What the page says a download is when it's no release of the mod
/// itself: its source code, a demo of it, its soundtrack or a tool for it
/// (KeenWiki's files keep those two under `music/` and `tools/`).
fn other_kind(d: &WikiDownload) -> Option<&'static str> {
    let file = crate::downloads::url_file_name(&d.url);
    let said =
        format!("{} {} {file}", d.label, d.note.as_deref().unwrap_or("")).to_ascii_lowercase();
    if d.url.contains("/keenwiki/music/") {
        Some("its soundtrack")
    } else if d.url.contains("/keenwiki/tools/") {
        Some("a tool for it")
    } else if said.contains("source") {
        Some("its source code")
    } else if said.contains("demo") {
        Some("a demo")
    } else {
        None
    }
}

/// Downloads the page's older downloads and drafts the ones that fit
/// `target` into its YAML. `index` is each entry's id and text, to leave
/// out what any of them has already. Archives taken go into the check's
/// cache.
pub(super) async fn older(
    wiki: &WikiMod,
    target: &Target<'_>,
    index: &[(String, String)],
    tmp: &Path,
) -> Older {
    let mut out = Older::default();
    let cache = repo().join(".local/mods/index-cache");
    for d in candidates(&wiki.downloads, target.newest_url) {
        let what = d.version.as_deref().unwrap_or(&d.label);
        let mut leave = |why: String| out.left.push(format!("{what} ({}): {why}", d.url));
        if let Some((id, _)) = index.iter().find(|(_, yaml)| yaml.contains(&d.url)) {
            leave(format!("in the index already, as `{id}`"));
            continue;
        }
        if let Some(kind) = other_kind(d) {
            leave(format!("{kind}, not a version of the mod"));
            continue;
        }
        if let Some(ordering) = d
            .version
            .as_deref()
            .zip(target.newest_version)
            .and_then(|(v, newest)| keenwiki::compare_versions(v, newest))
            && ordering.is_ge()
        {
            leave("not older than the newest; another build?".into());
            continue;
        }
        eprintln!("downloading {}", d.url);
        let dir = tmp.join("older");
        let archive = match keenwiki::download(&dir, &d.url, &|_, _| {}).await {
            Ok(a) => a,
            Err(e) => {
                leave(format!("download failed: {e}"));
                continue;
            }
        };
        let block = fs::read(&archive)
            .map_err(|e| e.to_string())
            .and_then(|data| {
                let sha256 = sha256_hex(&data);
                if let Some((id, _)) = index.iter().find(|(_, yaml)| yaml.contains(&sha256)) {
                    return Err(format!("its archive is in the index already, as `{id}`"));
                }
                let block = draft(target, d, &archive, &sha256, data.len() as u64)?;
                fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
                fs::rename(&archive, cache.join(format!("{sha256}.zip")))
                    .map_err(|e| e.to_string())?;
                Ok(block)
            });
        let _ = fs::remove_dir_all(&dir);
        match block {
            Ok((block, version)) => {
                out.blocks.push(block);
                out.taken.push(version.unwrap_or_else(|| d.url.clone()));
            }
            Err(why) => leave(why),
        }
    }
    out
}

/// The YAML block for the download `d`, whose archive is at `path`, and
/// its version; why not, when it doesn't fit `target`.
fn draft(
    target: &Target,
    d: &WikiDownload,
    path: &Path,
    sha256: &str,
    size: u64,
) -> Result<(String, Option<String>), String> {
    let source = Source::open(path).map_err(|e| e.to_string())?;
    let analysis = analyze(&source, path, Some(target.game)).map_err(|e| e.to_string())?;
    let info = &analysis.info;
    if info.game_id != target.game {
        return Err(format!("a mod for {}, not {}", info.game_id, target.game));
    }
    // The entry plays it without a copy of the game: unless it's a source
    // mod, it has to bring all of the game's files.
    if target.standalone && !target.programs && !info.complete {
        return Err("lacks the game's files the newest brings".into());
    }
    // Where the entry names its root, the recipe's files are there.
    let root = match target.root {
        None => analysis.root.clone(),
        Some(r) => {
            let r = r.trim_end_matches('/');
            let inner = |dir: &str| {
                if analysis.root.is_empty() {
                    dir.to_string()
                } else {
                    format!("{}/{dir}", analysis.root)
                }
            };
            analysis
                .files
                .iter()
                .map(|f| split_dir(f).0)
                .find(|dir| dir.eq_ignore_ascii_case(r) || dir.eq_ignore_ascii_case(&inner(r)))
                .ok_or(if r.is_empty() {
                    "doesn't start from the archive's root (the entry's root)".to_string()
                } else {
                    format!("has no folder `{r}` (the entry's root)")
                })?
                .to_string()
        }
    };
    let names: Vec<&str> = analysis
        .files
        .iter()
        .filter(|f| split_dir(f).0 == root)
        .map(|f| split_dir(f).1)
        .collect();
    let lacks = |recipes: &[&Recipe]| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for f in recipes.iter().flat_map(|r| r.files()) {
            if !f.is_empty()
                && !names.iter().any(|n| n.eq_ignore_ascii_case(f))
                && !out.iter().any(|o| o.eq_ignore_ascii_case(f))
            {
                out.push(f.to_string());
            }
        }
        out
    };

    // Starts as the entry says, else as it's found. A standalone mod's
    // files hold its game, so levels alone don't run it.
    let missing = lacks(&target.recipes);
    let own = if missing.is_empty() {
        None
    } else {
        let found = info.recipes.first().map(|r| &r.recipe);
        match found {
            Some(r)
                if !target.variants
                    && !(target.standalone && matches!(r, Recipe::Episode))
                    && lacks(&[r]).is_empty() =>
            {
                Some(r.clone())
            }
            _ => {
                return Err(format!(
                    "starts unlike the newest: lacks {}{}",
                    missing.join(", "),
                    if target.variants {
                        "; a mod with variants has no recipes per download"
                    } else {
                        ""
                    }
                ));
            }
        }
    };
    let recipes: Vec<&Recipe> = match &own {
        Some(r) => vec![r],
        None => target.recipes.clone(),
    };
    if !target.requires.is_empty()
        && let Some(r) = recipes.first()
    {
        let (named, requires) = versions_named(&source, &root, r, info);
        let mut want: Vec<&String> = target.requires.iter().collect();
        let mut have: Vec<&String> = requires.iter().collect();
        want.sort();
        have.sort();
        if !requires.is_empty() && want != have {
            return Err(format!(
                "made for game version(s) {}, the entry for {}",
                named.join(", "),
                target.requires.join(", ")
            ));
        }
    }
    let fingerprint = fingerprint(&source, &analysis)
        .map_err(|e| e.to_string())?
        .ok_or("no files of its own in its root")?;

    let version = d.version.clone().or_else(|| info.version.clone());
    let mut y = String::new();
    let mut first = "  - ";
    if let Some(v) = &version {
        y += &format!("{first}version: {}\n", quoted(v));
        first = "    ";
    }
    y += &format!(
        "{first}url: {}\n    sha256: {sha256}\n    size: {size}\n",
        scalar(&d.url)
    );
    y += &fingerprint_yaml(&fingerprint);
    if let Some(r) = &own {
        y += "    # Starts unlike the newest.\n";
        for line in recipe_yaml(r).lines() {
            y += &format!("    {line}\n");
        }
    }
    if target.programs {
        let mut files: Vec<&str> = Vec::new();
        for f in recipes
            .iter()
            .flat_map(|r| r.files())
            .chain(target.cover)
            .filter(|f| !f.is_empty())
        {
            if !files.iter().any(|o| o.eq_ignore_ascii_case(f)) {
                files.push(f);
            }
        }
        y += "    programs:\n";
        for f in files {
            let name = names
                .iter()
                .find(|n| n.eq_ignore_ascii_case(f))
                .ok_or(format!("lacks `{f}`"))?;
            let rel = if root.is_empty() {
                name.to_string()
            } else {
                format!("{root}/{name}")
            };
            let bytes = source.read(&rel).map_err(|e| e.to_string())?;
            y += &format!("      {}: {}\n", scalar(f), sha256_hex(&bytes));
        }
    }
    Ok((y, version))
}

/// `yaml` with `blocks` added at the end of its `downloads`, before the
/// next field and the comments above it.
pub(super) fn insert(yaml: &str, blocks: &[String]) -> Result<String, String> {
    let lines: Vec<&str> = yaml.split_inclusive('\n').collect();
    let start = lines
        .iter()
        .position(|l| l.trim_end() == "downloads:")
        .ok_or("the entry has no `downloads:`")?;
    let end = lines[start + 1..]
        .iter()
        .position(|l| !l.trim().is_empty() && !l.starts_with(' '))
        .map_or(lines.len(), |i| start + 1 + i);
    let mut out: String = lines[..end].concat();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    for b in blocks {
        out += b;
    }
    out += &lines[end..].concat();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn download(url: &str, label: &str, version: Option<&str>) -> WikiDownload {
        WikiDownload {
            url: url.into(),
            label: label.into(),
            note: None,
            version: version.map(Into::into),
        }
    }

    #[test]
    fn candidates_follow_the_newest_and_leave_out_mirrors() {
        let page = [
            download("https://a/2.zip", "newest", Some("2.0")),
            download("https://b/2.zip", "mirror", Some("2.0")),
            download("https://a/1.zip", "v.1.0", Some("1.0")),
        ];
        let urls = |n: &str| -> Vec<String> {
            candidates(&page, n).iter().map(|d| d.url.clone()).collect()
        };
        assert_eq!(urls("http://a/2.zip"), ["https://a/1.zip"]);
        assert_eq!(urls("https://a/1.zip"), Vec::<String>::new());
        // Not on the page: all but its first.
        assert_eq!(urls("https://c/2.zip"), ["https://a/1.zip"]);
    }

    #[test]
    fn source_code_demos_soundtracks_and_tools_are_no_versions() {
        fn kind(url: &str, label: &str) -> Option<&'static str> {
            other_kind(&download(url, label, None))
        }
        let at = "https://files.shikadi.net/keenwiki/mods/SourceCode/";
        assert_eq!(kind(&format!("{at}m.x_v.1.0.sc.zip"), "v1.0"), None);
        assert_eq!(
            kind(&format!("{at}m.x_v.1.0_source_code.sc.zip"), "v1.0"),
            Some("its source code")
        );
        assert_eq!(kind(&format!("{at}m.x.zip"), "v0.2 (demo)"), Some("a demo"));
        let files = "https://files.shikadi.net/keenwiki/";
        assert_eq!(
            kind(&format!("{files}music/ost.x_v.1.1.soundtrack.zip"), "1.1"),
            Some("its soundtrack")
        );
        assert_eq!(
            kind(
                &format!("{files}tools/t.x_savegame_converter.zip"),
                "savegame converter"
            ),
            Some("a tool for it")
        );
    }

    fn patch() -> Recipe {
        Recipe::Patch {
            patcher: "CK4PATCH.EXE".into(),
            patch: "abiathar.pat".into(),
            args: Vec::new(),
        }
    }

    fn target<'a>(recipe: &'a Recipe, requires: &'a [String]) -> Target<'a> {
        Target {
            game: "keen4",
            recipes: vec![recipe],
            standalone: false,
            programs: false,
            cover: None,
            root: None,
            requires,
            variants: false,
            newest_url: "https://a/1.2.zip",
            newest_version: Some("1.2"),
        }
    }

    /// The block for `files` as an older download 1.0, or why not.
    fn block(target: &Target, files: &[(&str, &[u8])]) -> Result<(String, Option<String>), String> {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("m.a.aurora_v1.0.k4.zip");
        crate::source::testutil::write_zip(&path, files);
        let d = download("https://a/1.0.zip", "v1.0", Some("1.0"));
        draft(target, &d, &path, &"cd".repeat(32), 7)
    }

    #[test]
    fn an_older_download_that_starts_alike_is_drafted() {
        let recipe = patch();
        let requires = vec!["keen4-1.4-ega".to_string()];
        let files: &[(&str, &[u8])] = &[
            ("Aurora/CK4PATCH.EXE", b"patcher"),
            (
                "Aurora/abiathar.pat",
                b"%ext ck4
%version 1.4
",
            ),
            ("Aurora/GAMEMAPS.CK4", b"old maps"),
            ("Aurora/README.TXT", b"read me"),
        ];
        let (y, version) = block(&target(&recipe, &requires), files).unwrap();
        assert_eq!(version.as_deref(), Some("1.0"));
        assert!(
            y.starts_with(
                "  - version: \"1.0\"
    url: https://a/1.0.zip
"
            ),
            "{y}"
        );
        assert!(y.contains(&format!(
            "    sha256: {}
    size: 7
",
            "cd".repeat(32)
        )));
        // The readme isn't part of the version.
        assert!(
            y.contains(
                "      files: [abiathar.pat, CK4PATCH.EXE, GAMEMAPS.CK4]
"
            ),
            "{y}"
        );
        assert!(!y.contains("recipe:") && !y.contains("programs:"), "{y}");

        // An entry that brings the game's files wants them in every version.
        let mut standalone = target(&recipe, &[]);
        standalone.standalone = true;
        let why = block(&standalone, files).unwrap_err();
        assert_eq!(why, "lacks the game's files the newest brings");
    }

    #[test]
    fn an_older_download_that_starts_otherwise_gets_its_own_recipe() {
        let recipe = patch();
        let requires = vec!["keen4-1.4-ega".to_string()];
        let other_patch: &[(&str, &[u8])] = &[
            ("CK4PATCH.EXE", b"patcher"),
            (
                "old.pat",
                b"%ext ck4
%version 1.4
",
            ),
            ("GAMEMAPS.CK4", b"maps"),
        ];
        let (y, _) = block(&target(&recipe, &requires), other_patch).unwrap();
        assert!(
            y.contains(
                "    # Starts unlike the newest.
    recipe:
      type: patch
      patcher: CK4PATCH.EXE
      patch: old.pat
"
            ),
            "{y}"
        );
        // Not where the entry has variants, whose downloads have none.
        let mut with_variants = target(&recipe, &requires);
        with_variants.variants = true;
        let why = block(&with_variants, other_patch).unwrap_err();
        assert!(
            why.starts_with("starts unlike the newest: lacks abiathar.pat;"),
            "{why}"
        );
    }

    #[test]
    fn an_older_download_for_other_game_versions_is_left_out() {
        let recipe = patch();
        // Made for another game version than the entry.
        let requires = vec!["keen4-1.4-ega".to_string()];
        let other_version: &[(&str, &[u8])] = &[
            ("CK4PATCH.EXE", b"patcher"),
            (
                "abiathar.pat",
                b"%ext ck4
%version 1.1
",
            ),
            ("GAMEMAPS.CK4", b"maps"),
        ];
        let why = block(&target(&recipe, &requires), other_version).unwrap_err();
        assert!(why.starts_with("made for game version(s) 1.1"), "{why}");
    }

    #[test]
    fn blocks_go_after_the_last_download() {
        let yaml = "id: x\ndownloads:\n  - url: a\n    sha256: b\n# A note.\nstandalone: true\n";
        let out = insert(yaml, &["  - url: c\n".into()]).unwrap();
        assert_eq!(
            out,
            "id: x\ndownloads:\n  - url: a\n    sha256: b\n  - url: c\n# A note.\nstandalone: true\n"
        );
        let last = insert("downloads:\n  - url: a", &["  - url: c\n".into()]).unwrap();
        assert_eq!(last, "downloads:\n  - url: a\n  - url: c\n");
    }
}
