//! Downloads an entry's archive (once, into a cache) and checks it holds
//! what the entry promises.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use std::collections::BTreeMap;

use crate::entry::{Download, Entry, Part, Recipe, Variant};

const USER_AGENT: &str = concat!(
    "BloogBase-index/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/transporthummel/BloogBase)"
);

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The SHA-256 of a fingerprint, as the app computes it
/// (`mod_index::fingerprint_sha256`): over a line `NAME sha256` for each
/// file (name upper case, SHA-256 lower case), sorted by name.
pub fn fingerprint_sha256(files: &[(String, String)]) -> String {
    let mut lines: Vec<String> = files
        .iter()
        .map(|(name, sha)| {
            format!(
                "{} {}\n",
                name.to_ascii_uppercase(),
                sha.to_ascii_lowercase()
            )
        })
        .collect();
    lines.sort();
    sha256_hex(lines.concat().as_bytes())
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())
}

/// Whether the server still has the file, without downloading it.
fn reachable(url: &str) -> Result<(), String> {
    let client = client()?;
    let mut resp = client.head(url).send();
    // Some servers don't do HEAD; one byte is just as good.
    if resp.as_ref().is_ok_and(|r| !r.status().is_success()) {
        resp = client
            .get(url)
            .header(reqwest::header::RANGE, "bytes=0-0")
            .send();
    }
    let resp = resp.map_err(|e| format!("{url}: {e}"))?;
    std::thread::sleep(Duration::from_secs(1));
    match resp.status().is_success() {
        true => Ok(()),
        false => Err(format!("{url}: HTTP {}", resp.status())),
    }
}

/// KeenWiki's file server. It names files by version and doesn't replace them.
const KEENWIKI_FILES: &str = "https://files.shikadi.net/";

/// Whether the server still has the file at `url`, and the same one: outside
/// KeenWiki's server another version may have taken its place (Dropbox keeps
/// the link), so those files are downloaded and compared.
pub fn link_problem(url: &str, sha256: &str) -> Result<(), String> {
    if url.starts_with(KEENWIKI_FILES) {
        reachable(url)
    } else {
        unchanged(url, sha256)
    }
}

fn unchanged(url: &str, sha256: &str) -> Result<(), String> {
    let resp = client()?
        .get(url)
        .send()
        .map_err(|e| format!("{url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("{url}: HTTP {}", resp.status()));
    }
    let hash = sha256_hex(&resp.bytes().map_err(|e| format!("{url}: {e}"))?);
    std::thread::sleep(Duration::from_secs(1));
    if hash.eq_ignore_ascii_case(sha256) {
        Ok(())
    } else {
        Err(format!(
            "{url}: the file was replaced, its sha256 is {hash} now"
        ))
    }
}

/// Whether the link of the `i`th download is that of a newer one too: its
/// file was replaced there and can't be had any more. It stays in the entry
/// so the app knows copies of it.
pub fn superseded(entry: &Entry, i: usize) -> bool {
    entry.downloads[..i]
        .iter()
        .any(|d| d.url == entry.downloads[i].url)
}

/// Whether `download` is in the cache.
pub fn is_cached(download: &Download, cache: &Path) -> bool {
    cached_path(&download.sha256, cache).is_file()
}

fn cached_path(sha256: &str, cache: &Path) -> PathBuf {
    cache.join(format!("{}.zip", sha256.to_ascii_lowercase()))
}

/// The cached file for `download`, fetched first if missing. Cached files
/// are named by their hash, so a changed URL with the same file is free.
pub fn fetch(download: &Download, cache: &Path) -> Result<PathBuf, String> {
    fetch_file(&download.url, &download.sha256, cache)
}

/// [`fetch`] for a further archive of a download.
pub fn fetch_part(part: &Part, cache: &Path) -> Result<PathBuf, String> {
    fetch_file(&part.url, &part.sha256, cache)
}

fn fetch_file(url: &str, sha256: &str, cache: &Path) -> Result<PathBuf, String> {
    let path = cached_path(sha256, cache);
    if path.is_file() {
        return Ok(path);
    }
    fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    eprintln!("  downloading {url}");
    let client = client()?;
    let resp = client.get(url).send().map_err(|e| format!("{url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("{url}: HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().map_err(|e| e.to_string())?;
    let part = path.with_extension("part");
    fs::write(&part, &bytes).map_err(|e| e.to_string())?;
    fs::rename(&part, &path).map_err(|e| e.to_string())?;
    // Be gentle with the community's file servers.
    std::thread::sleep(Duration::from_secs(1));
    Ok(path)
}

/// The names of the files in an archive, without their folders.
pub fn file_names(data: &[u8]) -> Result<Vec<String>, String> {
    Ok(zip_files(data)
        .map_err(|e| e.to_string())?
        .iter()
        .map(|n| file_of(n).to_string())
        .collect())
}

/// Problems with the downloaded archive of `entry`. Recipe files named in
/// `inherited` come from the mod it's played over.
pub fn problems(
    entry: &Entry,
    download: &Download,
    data: &[u8],
    inherited: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    let hash = sha256_hex(data);
    if !hash.eq_ignore_ascii_case(&download.sha256) {
        out.push(format!("{}: sha256 is {hash}", download.url));
        return out;
    }
    if data.len() as u64 != download.size {
        out.push(format!("{}: size is {}", download.url, data.len()));
    }
    let names = match zip_files(data) {
        Ok(n) => n,
        Err(e) => {
            out.push(format!("{}: not a readable ZIP file ({e})", download.url));
            return out;
        }
    };
    let wanted: Vec<&str> = entry
        .recipes_of(download)
        .into_iter()
        .flat_map(Recipe::files)
        .chain(entry.cover.as_deref())
        // What a world plays, but for what the generator writes.
        .chain(entry.worlds.iter().flat_map(|w| {
            [&w.new, &w.play]
                .into_iter()
                .flat_map(Recipe::files)
                .filter(|f| !w.holds(f))
        }))
        .filter(|w| !inherited.iter().any(|n| n.eq_ignore_ascii_case(w)))
        .collect();
    // All recipe files have to sit together in one folder, the mod's root,
    // and the folders to copy from have to be right in it.
    let holds_all = |dir: &str| {
        wanted.iter().all(|w| {
            names
                .iter()
                .any(|n| dir_of(n) == dir && file_of(n).eq_ignore_ascii_case(w))
        }) && entry.copy_to_root.iter().all(|folder| {
            names.iter().any(|n| {
                let sub = dir_of(n);
                let inner = if dir.is_empty() {
                    Some(sub)
                } else {
                    sub.strip_prefix(dir).and_then(|s| s.strip_prefix('/'))
                };
                inner.is_some_and(|i| i.eq_ignore_ascii_case(folder))
            })
        })
    };
    // The entry may name it; else the first folder holding them all.
    let root = match &entry.root {
        Some(r) => match folder(&names, r) {
            Some(dir) => holds_all(dir).then_some(dir),
            None => {
                out.push(format!("{}: has no folder `{r}` (root)", download.url));
                return out;
            }
        },
        None => names.iter().map(|n| dir_of(n)).find(|d| holds_all(d)),
    };
    let found = root.is_some();
    if let Some(root) = root {
        out.extend(folder_problems(entry, &download.url, &names, root));
    }
    for (file, hash) in &download.programs {
        let path = root.and_then(|dir| {
            names
                .iter()
                .find(|n| dir_of(n) == dir && file_of(n).eq_ignore_ascii_case(file))
        });
        let Some(path) = path else {
            out.push(format!("{}: lacks program `{file}`", download.url));
            continue;
        };
        match zip_read(data, path) {
            Ok(bytes) if sha256_hex(&bytes).eq_ignore_ascii_case(hash) => {}
            Ok(bytes) => out.push(format!(
                "{}: sha256 of `{file}` is {}",
                download.url,
                sha256_hex(&bytes)
            )),
            Err(e) => out.push(format!("{}: {path}: {e}", download.url)),
        }
    }
    if !(wanted.is_empty() && entry.copy_to_root.is_empty()) && !found {
        let all: Vec<String> = wanted
            .iter()
            .map(|w| w.to_string())
            .chain(entry.copy_to_root.iter().map(|f| format!("{f}/")))
            .collect();
        out.push(match &entry.root {
            Some(r) => format!(
                "{}: the root `{r}` doesn't hold all of {}",
                download.url,
                all.join(", ")
            ),
            None => format!(
                "{}: no folder holds all of {}",
                download.url,
                all.join(", ")
            ),
        });
    }
    if let Some(f) = &download.fingerprint {
        out.extend(fingerprint_problems(&download.url, f, data, &names));
    }
    for file in &entry.provides {
        if !names.iter().any(|n| file_of(n).eq_ignore_ascii_case(file)) {
            out.push(format!(
                "{}: provides `{file}`, which it lacks",
                download.url
            ));
        }
    }
    out
}

/// The folder `path` of the archive (`names`), as spelled there; `""` is
/// the archive's root.
fn folder<'a, S: AsRef<str> + 'a>(names: &'a [S], path: &str) -> Option<&'a str> {
    if path.is_empty() {
        return Some("");
    }
    names.iter().map(AsRef::as_ref).find_map(|n| {
        let dir = n.get(..path.len())?;
        (dir.eq_ignore_ascii_case(path) && n[path.len()..].starts_with('/')).then_some(dir)
    })
}

/// What's missing of the entry's `saveDirs` and `coverFrom` below `root`.
fn folder_problems(entry: &Entry, url: &str, names: &[String], root: &str) -> Vec<String> {
    let inner: Vec<&str> = names
        .iter()
        .filter_map(|n| {
            if root.is_empty() {
                Some(n.as_str())
            } else {
                n.strip_prefix(root)?.strip_prefix('/')
            }
        })
        .collect();
    let mut out = Vec::new();
    for d in &entry.save_dirs {
        if folder(&inner, &d.dir).is_none() {
            out.push(format!("{url}: lacks the folder `{}` (saveDirs)", d.dir));
        }
    }
    if let Some(c) = &entry.cover_from {
        let path = format!("{}/{}", c.dir, c.patch);
        if !inner.iter().any(|n| n.eq_ignore_ascii_case(&path)) {
            out.push(format!("{url}: lacks `{path}` (coverFrom)"));
        }
    }
    out
}

/// Problems with the archives the variants of `entry` are installed from:
/// `main`, its newest download, and `parts` (key → data), checked already.
pub fn variant_problems(
    entry: &Entry,
    main: &[u8],
    parts: &BTreeMap<String, Vec<u8>>,
) -> Vec<String> {
    let mut out = Vec::new();
    for v in &entry.variants {
        let at = format!("variants.{}", v.id);
        let data = match &v.archive {
            None => main,
            Some(key) => match parts.get(key) {
                Some(d) => d.as_slice(),
                // Reported with the part.
                None => continue,
            },
        };
        let names = match zip_files(data) {
            Ok(n) => n,
            Err(e) => {
                out.push(format!("{at}: not a readable ZIP file ({e})"));
                continue;
            }
        };
        match variant_view(entry, v, &names) {
            Ok(view) => out.extend(view_problems(entry, v, &at, data, &view)),
            Err(e) => out.push(format!("{at}: {e}")),
        }
    }
    out
}

/// The files right in a variant's root as the app installs it: name →
/// path in its archive (`names`).
fn variant_view(
    entry: &Entry,
    v: &Variant,
    names: &[String],
) -> Result<BTreeMap<String, String>, String> {
    let root = match v
        .root
        .as_ref()
        .or(entry.root.as_ref().filter(|_| v.archive.is_none()))
    {
        Some(r) => folder(names, r)
            .ok_or_else(|| format!("its archive has no folder `{r}` (root)"))?
            .to_string(),
        None => {
            let wanted = variant_recipes(entry, v)
                .into_iter()
                .flat_map(Recipe::files)
                .collect::<Vec<_>>();
            names
                .iter()
                .map(|n| dir_of(n))
                .find(|d| {
                    wanted.iter().all(|w| {
                        names
                            .iter()
                            .any(|n| dir_of(n) == *d && file_of(n).eq_ignore_ascii_case(w))
                    })
                })
                .ok_or_else(|| format!("no folder holds all of {}", wanted.join(", ")))?
                .to_string()
        }
    };
    let below = |dir: &str| -> String {
        if root.is_empty() {
            dir.to_string()
        } else if dir.is_empty() {
            root.clone()
        } else {
            format!("{root}/{dir}")
        }
    };
    let mut view: BTreeMap<String, String> = BTreeMap::new();
    let mut put = |name: &str, path: &str| {
        view.retain(|k, _| !k.eq_ignore_ascii_case(name));
        view.insert(name.to_string(), path.to_string());
    };
    for n in names.iter().filter(|n| dir_of(n) == root) {
        put(file_of(n), n);
    }
    let copies = v.copy_to_root.as_ref().unwrap_or(&entry.copy_to_root);
    for f in copies {
        let dir = below(f);
        let inside: Vec<&String> = names
            .iter()
            .filter(|n| dir_of(n).eq_ignore_ascii_case(&dir))
            .collect();
        if inside.is_empty() {
            return Err(format!("lacks the folder `{f}` (copyToRoot)"));
        }
        for n in inside {
            put(file_of(n), n);
        }
    }
    for (name, from) in &v.files {
        let path = below(from);
        let found = names
            .iter()
            .find(|n| n.eq_ignore_ascii_case(&path))
            .ok_or_else(|| format!("lacks `{from}` (files.{name})"))?;
        put(name, found);
    }
    Ok(view)
}

/// The recipes a variant starts with: its own, else the entry's.
fn variant_recipes<'a>(entry: &'a Entry, v: &'a Variant) -> Vec<&'a Recipe> {
    match &v.recipe {
        Some(r) => vec![r],
        None => entry.recipes().collect(),
    }
}

/// What a variant's root (`view`, in `data`) lacks of its recipe and cover,
/// and whether its files hash to its fingerprint.
fn view_problems(
    entry: &Entry,
    v: &Variant,
    at: &str,
    data: &[u8],
    view: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut out = Vec::new();
    let path = |name: &str| {
        view.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, p)| p.as_str())
    };
    let wanted = variant_recipes(entry, v)
        .into_iter()
        .flat_map(Recipe::files)
        .chain(v.cover.as_deref().or(entry.cover.as_deref()));
    for file in wanted {
        if path(file).is_none() {
            out.push(format!("{at}: its root lacks `{file}`"));
        }
    }
    if let Some(f) = &v.fingerprint {
        let hashes: Result<Vec<(String, String)>, String> = f
            .files
            .iter()
            .map(|file| {
                let p = path(file)
                    .ok_or_else(|| format!("{at}: fingerprint file `{file}` isn't in its root"))?;
                let bytes = zip_read(data, p).map_err(|e| format!("{at}: {p}: {e}"))?;
                Ok((file.clone(), sha256_hex(&bytes)))
            })
            .collect();
        match hashes {
            Ok(h) => {
                let sha = fingerprint_sha256(&h);
                if !sha.eq_ignore_ascii_case(&f.sha256) {
                    out.push(format!("{at}: fingerprint sha256 is {sha}"));
                }
            }
            Err(e) => out.push(e),
        }
    }
    out
}

/// Whether one folder of the archive (`names`) holds all files of the
/// fingerprint `f`, which hash to its SHA-256.
fn fingerprint_problems(
    url: &str,
    f: &crate::entry::Fingerprint,
    data: &[u8],
    names: &[String],
) -> Vec<String> {
    let Some(first) = f.files.first() else {
        return Vec::new();
    };
    let dirs: Vec<&str> = names
        .iter()
        .filter(|n| file_of(n).eq_ignore_ascii_case(first))
        .map(|n| dir_of(n))
        .collect();
    let mut found = Vec::new();
    for dir in dirs {
        let hashes: Option<Vec<(String, String)>> = f
            .files
            .iter()
            .map(|file| {
                let path = names
                    .iter()
                    .find(|n| dir_of(n) == dir && file_of(n).eq_ignore_ascii_case(file))?;
                Some((file.clone(), sha256_hex(&zip_read(data, path).ok()?)))
            })
            .collect();
        if let Some(h) = hashes {
            let sha = fingerprint_sha256(&h);
            if sha.eq_ignore_ascii_case(&f.sha256) {
                return Vec::new();
            }
            found.push(sha);
        }
    }
    vec![match found.first() {
        Some(sha) => format!("{url}: fingerprint sha256 is {sha}"),
        None => format!("{url}: no folder holds all files of its fingerprint"),
    }]
}

fn zip_files(data: &[u8]) -> Result<Vec<String>, zip::result::ZipError> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data))?;
    let mut names = Vec::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        if file.is_dir() {
            continue;
        }
        // Reading proves the entry can be extracted (e.g. no unknown method).
        std::io::copy(&mut file.by_ref().take(u64::MAX), &mut std::io::sink())?;
        if let Some(name) = file.enclosed_name() {
            names.push(name.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(names)
}

fn zip_read(data: &[u8], name: &str) -> Result<Vec<u8>, zip::result::ZipError> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data))?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        let same = file
            .enclosed_name()
            .is_some_and(|n| n.to_string_lossy().replace('\\', "/") == name);
        if same {
            let mut out = Vec::new();
            file.read_to_end(&mut out)?;
            return Ok(out);
        }
    }
    Err(zip::result::ZipError::FileNotFound)
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

fn file_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, f)| f)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::entry::parse;

    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in files {
            w.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    fn entry_for(data: &[u8]) -> Entry {
        parse(&format!(
            "id: x\nname: X\ngame: keen4\nauthors: [a]\nadded: 2026-01-01\ntype: episode\n\
             downloads:\n  - url: https://example.com/x.zip\n    sha256: {}\n    size: {}\n\
             recipe: {{type: patch, patcher: CK4PATCH.EXE, patch: x.pat}}\n",
            sha256_hex(data),
            data.len()
        ))
        .unwrap()
    }

    /// A server that answers one request with `status` and `body`.
    fn serve(status: &'static str, body: &'static [u8]) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/X.ZIP?dl=1", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let _ = s.read(&mut [0; 4096]);
            write!(
                s,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            s.write_all(body).unwrap();
        });
        url
    }

    #[test]
    fn a_file_replaced_under_the_same_link_is_a_problem() {
        let hash = sha256_hex(b"old");
        assert_eq!(link_problem(&serve("200 OK", b"old"), &hash), Ok(()));

        let err = link_problem(&serve("200 OK", b"new"), &hash).unwrap_err();
        assert!(err.contains("was replaced"), "{err}");
        assert!(err.contains(&sha256_hex(b"new")), "{err}");

        let err = link_problem(&serve("404 Not Found", b"old"), &hash).unwrap_err();
        assert!(err.contains("HTTP 404"), "{err}");
    }

    #[test]
    fn an_older_download_with_a_newer_ones_link_is_superseded() {
        let mut e = entry_for(b"new");
        e.downloads.push(e.downloads[0].clone());
        let mut other = e.downloads[0].clone();
        other.url = "https://example.com/other.zip".into();
        e.downloads.push(other);
        let found: Vec<bool> = (0..3).map(|i| superseded(&e, i)).collect();
        assert_eq!(found, [false, true, false]);
    }

    #[test]
    fn recipe_files_must_share_a_folder() {
        let good = zip(&[("Mod/ck4patch.exe", b"p"), ("Mod/X.PAT", b"x")]);
        let e = entry_for(&good);
        assert_eq!(
            problems(&e, &e.downloads[0], &good, &[]),
            Vec::<String>::new()
        );

        let split = zip(&[("a/CK4PATCH.EXE", b"p"), ("b/x.pat", b"x")]);
        let e = entry_for(&split);
        assert_eq!(problems(&e, &e.downloads[0], &split, &[]).len(), 1);

        // Levels only, played over a mod that has the patcher and patch.
        let levels = zip(&[("LEVEL01.CK4", b"l")]);
        let e = entry_for(&levels);
        let below = ["ck4patch.exe".to_string(), "X.PAT".to_string()];
        assert_eq!(
            problems(&e, &e.downloads[0], &levels, &below),
            Vec::<String>::new()
        );
        assert_eq!(problems(&e, &e.downloads[0], &levels, &below[..1]).len(), 1);
    }

    #[test]
    fn world_recipes_must_be_in_it_but_for_generated_files() {
        let data = zip(&[
            ("Mod/CK4PATCH.EXE", b"p"),
            ("Mod/x.pat", b"x"),
            ("Mod/GEN.BAT", b"g"),
        ]);
        let mut e = entry_for(&data);
        e.worlds = Some(
            serde_yaml_ng::from_str(
                "new: {type: batch, file: GEN.BAT}\n\
                 play: {type: patch, patcher: CK4PATCH.EXE, patch: OUT.PAT}\n\
                 files: [LVL*.CK4, OUT.PAT]\n",
            )
            .unwrap(),
        );
        assert_eq!(
            problems(&e, &e.downloads[0], &data, &[]),
            Vec::<String>::new()
        );
        if let Some(w) = &mut e.worlds {
            w.new = Recipe::Batch {
                file: "MISSING.BAT".into(),
            };
        }
        assert_eq!(problems(&e, &e.downloads[0], &data, &[]).len(), 1);
    }

    #[test]
    fn folders_to_copy_must_be_in_the_root() {
        let data = zip(&[
            ("Mod/CK4PATCH.EXE", b"p"),
            ("Mod/x.pat", b"x"),
            ("Mod/1/A.CK4", b"a"),
        ]);
        let mut e = entry_for(&data);
        e.copy_to_root = vec!["1".into()];
        assert_eq!(
            problems(&e, &e.downloads[0], &data, &[]),
            Vec::<String>::new()
        );
        e.copy_to_root = vec!["2".into()];
        assert_eq!(problems(&e, &e.downloads[0], &data, &[]).len(), 1);
    }

    #[test]
    fn provided_files_must_be_in_it() {
        let data = zip(&[
            ("Mod/CK4PATCH.EXE", b"p"),
            ("Mod/x.pat", b"x"),
            ("Mod/GO.BAT", b"g"),
        ]);
        let mut e = entry_for(&data);
        e.provides = vec!["go.bat".into()];
        assert_eq!(
            problems(&e, &e.downloads[0], &data, &[]),
            Vec::<String>::new()
        );
        e.provides.push("gone.bat".into());
        assert_eq!(problems(&e, &e.downloads[0], &data, &[]).len(), 1);
    }

    #[test]
    fn the_cover_program_must_be_next_to_the_recipe() {
        let data = zip(&[
            ("Mod/CK4PATCH.EXE", b"p"),
            ("Mod/x.pat", b"x"),
            ("Mod/GAME.EXE", b"g"),
            ("Other/MENU.EXE", b"m"),
        ]);
        let mut e = entry_for(&data);
        e.cover = Some("game.exe".into());
        assert_eq!(
            problems(&e, &e.downloads[0], &data, &[]),
            Vec::<String>::new()
        );
        e.cover = Some("MENU.EXE".into());
        assert_eq!(problems(&e, &e.downloads[0], &data, &[]).len(), 1);
    }

    #[test]
    fn a_named_root_holds_the_recipe_save_folders_and_cover() {
        let data = zip(&[
            ("play.bat", b"p"),
            ("CRAIG/CK4PATCH.EXE", b"p"),
            ("CRAIG/abiathar.pat", b"x"),
            ("KEEN/abiathar.pat", b"x"),
            ("FUTURE/WRAPPER.COM", b"w"),
        ]);
        let mut e = entry_for(&data);
        e.root = Some(String::new());
        e.recipe = Recipe::Batch {
            file: "PLAY.BAT".into(),
        };
        e.save_dirs = serde_yaml_ng::from_str(
            "[{dir: keen, name: Keen}, {dir: CRAIG, name: Craig}, {dir: FUTURE, name: E}]",
        )
        .unwrap();
        e.cover_from = Some(serde_yaml_ng::from_str("{dir: Craig, patch: ABIATHAR.PAT}").unwrap());
        assert_eq!(
            problems(&e, &e.downloads[0], &data, &[]),
            Vec::<String>::new()
        );

        let mut bad = e.clone();
        bad.save_dirs[2].dir = "PAST".into();
        bad.cover_from.as_mut().unwrap().patch = "other.pat".into();
        assert_eq!(problems(&bad, &bad.downloads[0], &data, &[]).len(), 2);

        // The recipe isn't in the named root, or it's not there at all.
        let mut bad = e.clone();
        bad.root = Some("craig".into());
        let p = problems(&bad, &bad.downloads[0], &data, &[]);
        assert!(p.len() == 1 && p[0].contains("root `craig`"), "{p:?}");
        bad.root = Some("Revival".into());
        let p = problems(&bad, &bad.downloads[0], &data, &[]);
        assert!(
            p.len() == 1 && p[0].contains("no folder `Revival`"),
            "{p:?}"
        );
    }

    #[test]
    fn variants_are_checked_in_their_archive_and_root() {
        let main = zip(&[
            ("EASY/CK4PATCH.EXE", b"p"),
            ("EASY/x.pat", b"x"),
            ("EASY/LEVEL01.CK4", b"easy"),
            ("HARD/CK4PATCH.EXE", b"p"),
            ("HARD/x.pat", b"x"),
            ("HARD/LEVEL01.CK4", b"hard"),
            ("HARD/LE.COG", b"swapped"),
            ("sf/KEEN4E.EXE", b"k"),
        ]);
        let green = zip(&[
            ("CK4PATCH.EXE", b"p"),
            ("x.pat", b"x"),
            ("LEVEL01.CK4", b"g"),
        ]);
        let fp = |files: &[(&str, &[u8])]| {
            let h: Vec<(String, String)> = files
                .iter()
                .map(|(n, d)| (n.to_string(), sha256_hex(d)))
                .collect();
            crate::entry::Fingerprint {
                sha256: fingerprint_sha256(&h),
                files: files.iter().map(|(n, _)| n.to_string()).collect(),
            }
        };
        let mut e = entry_for(&main);
        e.variants = serde_yaml_ng::from_str(
            "[{id: hard, default: true, name: Hard, root: HARD},
              {id: easy, name: Easy},
              {id: green, name: Green, archive: green},
              {id: swap, name: Swap, root: \"\", copyToRoot: [sf, HARD],
               files: {LEVEL01.CK4: HARD/LE.COG}}]",
        )
        .unwrap();
        e.variants[0].fingerprint = Some(fp(&[("LEVEL01.CK4", b"hard")]));
        // Without a root: the first folder holding the recipe's files.
        e.variants[1].fingerprint = Some(fp(&[("LEVEL01.CK4", b"easy"), ("x.pat", b"x")]));
        e.variants[2].fingerprint = Some(fp(&[("LEVEL01.CK4", b"g")]));
        e.variants[3].fingerprint = Some(fp(&[("LEVEL01.CK4", b"swapped"), ("KEEN4E.EXE", b"k")]));
        let parts = BTreeMap::from([("green".to_string(), green)]);
        assert_eq!(variant_problems(&e, &main, &parts), Vec::<String>::new());

        let mut bad = e.clone();
        bad.variants[0].root = Some("MEDIUM".into());
        bad.variants[1].fingerprint = Some(fp(&[("LEVEL01.CK4", b"hard")]));
        bad.variants[2].recipe =
            serde_yaml_ng::from_str("{type: patch, patcher: CK4PATCH.EXE, patch: other.pat}")
                .unwrap();
        bad.variants[3]
            .files
            .insert("A.CK4".into(), "NONE.COG".into());
        let p = variant_problems(&bad, &main, &parts);
        assert_eq!(p.len(), 4, "{p:#?}");
        assert!(p[0].contains("no folder `MEDIUM`"), "{p:?}");
        assert!(p[1].contains("fingerprint sha256"), "{p:?}");
        assert!(p[2].contains("other.pat"), "{p:?}");
        assert!(p[3].contains("lacks `NONE.COG`"), "{p:?}");
    }

    #[test]
    fn programs_are_checked_in_the_mod_root() {
        let data = zip(&[("v1/OSIDOS32.EXE", b"old"), ("v1/TITLE.EXE", b"t")]);
        let mut e = entry_for(&data);
        e.standalone = true;
        e.requires.clear();
        e.recipe = Recipe::Program {
            program: "OSI.EXE".into(),
            args: vec![],
        };
        e.cover = Some("title.exe".into());
        let d = &mut e.downloads[0];
        d.recipe = Some(Recipe::Program {
            program: "osidos32.exe".into(),
            args: vec![],
        });
        d.programs = [
            ("osidos32.exe", sha256_hex(b"old")),
            ("TITLE.EXE", sha256_hex(b"t")),
        ]
        .map(|(n, h)| (n.to_string(), h))
        .into();
        let d = e.downloads[0].clone();
        assert_eq!(problems(&e, &d, &data, &[]), Vec::<String>::new());

        let mut wrong = d.clone();
        wrong
            .programs
            .insert("TITLE.EXE".into(), sha256_hex(b"other"));
        let p = problems(&e, &wrong, &data, &[]);
        assert!(p.len() == 1 && p[0].contains(&sha256_hex(b"t")), "{p:?}");
    }

    #[test]
    fn fingerprints_are_checked_in_one_folder() {
        let data = zip(&[
            ("mod/CK4PATCH.EXE", b"p"),
            ("mod/x.pat", b"x"),
            ("mod/LEVEL01.CK4", b"l"),
            ("other/LEVEL01.CK4", b"o"),
        ]);
        let mut e = entry_for(&data);
        let files = [("level01.ck4", b"l"), ("X.PAT", b"x")];
        // The app's way: upper case names, sorted, each with its SHA-256.
        let lines = format!(
            "LEVEL01.CK4 {}\nX.PAT {}\n",
            sha256_hex(b"l"),
            sha256_hex(b"x")
        );
        let sha = sha256_hex(lines.as_bytes());
        assert_eq!(
            fingerprint_sha256(&files.map(|(n, d)| (n.to_string(), sha256_hex(d)))),
            sha
        );
        e.downloads[0].fingerprint = Some(crate::entry::Fingerprint {
            sha256: sha.clone(),
            files: files.map(|(n, _)| n.to_string()).into(),
        });
        let d = e.downloads[0].clone();
        assert_eq!(problems(&e, &d, &data, &[]), Vec::<String>::new());

        let mut wrong = d.clone();
        wrong.fingerprint.as_mut().unwrap().sha256 = "00".repeat(32);
        let p = problems(&e, &wrong, &data, &[]);
        assert!(p.len() == 1 && p[0].contains(&sha), "{p:?}");
        let mut missing = d;
        missing
            .fingerprint
            .as_mut()
            .unwrap()
            .files
            .push("GONE.CK4".into());
        let p = problems(&e, &missing, &data, &[]);
        assert!(p.len() == 1 && p[0].contains("no folder"), "{p:?}");
    }

    #[test]
    fn hash_and_size_are_checked() {
        let data = zip(&[("CK4PATCH.EXE", b"p"), ("x.pat", b"x")]);
        let mut e = entry_for(&data);
        e.downloads[0].size += 1;
        assert_eq!(problems(&e, &e.downloads[0], &data, &[]).len(), 1);
        e.downloads[0].sha256 = "00".repeat(32);
        let p = problems(&e, &e.downloads[0], &data, &[]);
        assert!(p[0].contains("sha256"), "{p:?}");
        let e = entry_for(b"not a zip");
        assert!(problems(&e, &e.downloads[0], b"not a zip", &[])[0].contains("ZIP"));
    }
}
