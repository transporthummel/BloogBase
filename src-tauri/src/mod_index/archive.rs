//! Downloading an entry's archives into the cache for an install.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::detect::sha256_hex;
use crate::downloads;
use crate::error::{Error, Result};

use super::IndexEntry;

/// The archive an index entry installs from. A download goes again when
/// this is dropped; the player's own copy stays.
pub struct Archive {
    pub path: PathBuf,
    /// In bytes, as the index tells, with its parts.
    pub size: u64,
    /// Key → the further archives of the download, which variants come
    /// from.
    pub parts: BTreeMap<String, PathBuf>,
    downloaded: bool,
}

impl Drop for Archive {
    fn drop(&mut self) {
        if self.downloaded {
            let _ = std::fs::remove_file(&self.path);
        }
        for path in self.parts.values() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Downloads the `parts` of `entry`'s newest download into `cache`, which
/// its variants come from: key → file. Deleted when the archive is dropped.
/// One `own` has (by lower-case SHA-256) is copied instead.
pub async fn parts(
    cache: &Path,
    entry: &IndexEntry,
    own: &BTreeMap<String, PathBuf>,
    progress: &impl Fn(u64, u64),
) -> Result<BTreeMap<String, PathBuf>> {
    let Some(download) = entry.downloads.first() else {
        return Ok(BTreeMap::new());
    };
    let total: u64 = download.parts.values().map(|p| u64::from(p.size)).sum();
    let mut done = 0;
    let mut out = BTreeMap::new();
    for (key, part) in &download.parts {
        let path = cache
            .join("downloads")
            .join(format!("index-{}-{key}.zip", entry.id));
        let fetched = match own.get(&part.sha256.to_ascii_lowercase()) {
            Some(copy) => {
                async {
                    tokio::fs::create_dir_all(cache.join("downloads")).await?;
                    tokio::fs::copy(copy, &path).await?;
                    Ok(())
                }
                .await
            }
            None => {
                downloads::fetch(
                    &part.url,
                    &part.sha256,
                    u64::from(part.size),
                    &path,
                    &|r, _| progress(done + r, total),
                )
                .await
            }
        };
        if let Err(e) = fetched {
            for path in out.values() {
                let _ = std::fs::remove_file(path);
            }
            return Err(e);
        }
        done += u64::from(part.size);
        out.insert(key.clone(), path);
    }
    Ok(out)
}

/// The player's own copy of `entry`'s download if they picked one (it must
/// be that file), else the download, fetched into `cache`.
pub async fn archive(
    cache: &Path,
    entry: &IndexEntry,
    own: Option<PathBuf>,
    progress: &impl Fn(u64, u64),
) -> Result<Archive> {
    let download = &entry.downloads[0];
    if let Some(path) = own {
        let hash = sha256_hex(&tokio::fs::read(&path).await?);
        if !hash.eq_ignore_ascii_case(&download.sha256) {
            return Err(Error::UnexpectedContent(format!(
                "{} is not the download of {}",
                path.display(),
                entry.id
            )));
        }
        return Ok(Archive {
            path,
            size: u64::from(download.size),
            downloaded: false,
            parts: BTreeMap::new(),
        });
    }
    let path = cache
        .join("downloads")
        .join(format!("index-{}.zip", entry.id));
    downloads::fetch(
        &download.url,
        &download.sha256,
        u64::from(download.size),
        &path,
        progress,
    )
    .await?;
    Ok(Archive {
        path,
        size: u64::from(download.size),
        downloaded: true,
        parts: BTreeMap::new(),
    })
}
