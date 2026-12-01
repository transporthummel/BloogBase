//! Hash-verified downloads with progress (PLAN.md §3).

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::detect::hex;
use crate::error::{Error, Result};

pub const USER_AGENT: &str = concat!(
    "BloogBase/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/transporthummel/BloogBase)"
);

/// Streams `url` to `dest`, hashing on the fly. `dest` only appears once the
/// SHA-256 matched. `progress` gets (received, total) bytes every ~100 ms;
/// `size` is the expected total when the server doesn't send one (0 when
/// unknown). Past twice that the download stops, so a server sending
/// without end can't fill the disk before the hash fails.
pub async fn fetch(
    url: &str,
    sha256: &str,
    size: u64,
    dest: &Path,
    progress: &impl Fn(u64, u64),
) -> Result<()> {
    let max_size = match size {
        0 => u64::MAX,
        n => n.saturating_mul(2),
    };
    let too_large = || {
        Error::UnexpectedContent(format!(
            "{url} sent more than twice the expected {size} bytes"
        ))
    };
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(Error::HttpStatus(resp.status().as_u16()));
    }
    if resp.content_length().is_some_and(|n| n > max_size) {
        return Err(too_large());
    }
    stream(resp, size, max_size, dest, progress, |actual| {
        verify(actual, sha256)
    })
    .await
    .map(drop)
    .map_err(|e| match e {
        Error::TooLarge(_) => too_large(),
        e => e,
    })
}

/// A download whose hash nobody knows yet, e.g. a link from a KeenWiki page.
pub struct Unverified {
    /// The URL after redirects.
    pub final_url: String,
    /// From `Content-Disposition`, when the server sends one.
    pub file_name: Option<String>,
    pub sha256: String,
    pub size: u64,
}

/// Streams `url` to `dest` without a known hash, refusing anything bigger
/// than `max_size`. Dead links are reported as [`Error::DeadLink`].
/// `progress` as for [`fetch`]; the total is 0 when the server doesn't say.
pub async fn fetch_unverified(
    url: &str,
    max_size: u64,
    dest: &Path,
    progress: &impl Fn(u64, u64),
) -> Result<Unverified> {
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let resp = client.get(url).send().await?;
    let status = resp.status().as_u16();
    if is_dead(url, status) {
        return Err(Error::DeadLink(status));
    }
    if !resp.status().is_success() {
        return Err(Error::HttpStatus(status));
    }
    if resp.content_length().is_some_and(|n| n > max_size) {
        return Err(Error::TooLarge(max_size));
    }
    let final_url = resp.url().to_string();
    let file_name = resp
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .and_then(disposition_file_name);
    let (sha256, size) = stream(resp, 0, max_size, dest, progress, |_| Ok(())).await?;
    Ok(Unverified {
        final_url,
        file_name,
        sha256,
        size,
    })
}

/// Writes the body to `dest` via a `.part` file; `check` sees the SHA-256
/// before `dest` appears. Returns the hash and the size.
async fn stream(
    mut resp: reqwest::Response,
    size: u64,
    max_size: u64,
    dest: &Path,
    progress: &impl Fn(u64, u64),
    check: impl FnOnce(&str) -> Result<()>,
) -> Result<(String, u64)> {
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir)?;
    }
    let part = dest.with_extension("part");
    let total = resp.content_length().unwrap_or(size);
    let mut file = tokio::fs::File::create(&part).await?;
    let mut hasher = Sha256::new();
    let mut received = 0u64;
    let mut last_report = Instant::now();

    let result: Result<()> = async {
        while let Some(chunk) = resp.chunk().await? {
            received += chunk.len() as u64;
            if received > max_size {
                return Err(Error::TooLarge(max_size));
            }
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
            if last_report.elapsed() > Duration::from_millis(100) {
                last_report = Instant::now();
                progress(received, total);
            }
        }
        file.flush().await?;
        Ok(())
    }
    .await;
    drop(file);

    let sha256 = hex(&hasher.finalize());
    match result.and_then(|()| check(&sha256)) {
        Ok(()) => {
            progress(received, total);
            crate::fs_retry::rename(&part, dest)?;
            Ok((sha256, received))
        }
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(e)
        }
    }
}

pub fn verify(actual: &str, expected: &str) -> Result<()> {
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(Error::ChecksumMismatch {
            expected: expected.into(),
            actual: actual.into(),
        })
    }
}

/// The file name that ends `url`'s path, without its query or fragment:
/// `…/KDGOLD.ZIP?rlkey=…&dl=1` (Dropbox) → `KDGOLD.ZIP`. Empty when the path
/// ends in `/`.
pub fn url_file_name(url: &str) -> &str {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.rsplit('/').next().unwrap_or(path)
}

/// `attachment; filename="mod.zip"` → `mod.zip`.
fn disposition_file_name(value: &str) -> Option<String> {
    value.split(';').find_map(|part| {
        let (key, name) = part.trim().split_once('=')?;
        key.eq_ignore_ascii_case("filename")
            .then(|| name.trim().trim_matches('"').to_string())
            .filter(|n| !n.is_empty())
    })
}

/// Whether `status` says nothing is at `url`. The community's file server
/// answers 403 for files it doesn't have (a KeenWiki link to
/// `…/Keen3/m.ally_fleexy.allys_mod_iii.k2.…`, which is `.k3`).
fn is_dead(url: &str, status: u16) -> bool {
    matches!(status, 404 | 410)
        || (status == 403
            && reqwest::Url::parse(url).is_ok_and(|u| u.host_str() == Some("files.shikadi.net")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn file_names_in_urls_leave_out_the_query_and_fragment() {
        let dropbox = "https://www.dropbox.com/scl/fi/9w5j/KDGOLD.ZIP?rlkey=2fjk&dl=1";
        assert_eq!(url_file_name(dropbox), "KDGOLD.ZIP");
        assert_eq!(url_file_name("https://example.com/a/m.zip#top"), "m.zip");
        assert_eq!(url_file_name("https://example.com/a/m.zip"), "m.zip");
        assert_eq!(url_file_name("https://example.com/a/"), "");
    }

    #[test]
    fn missing_files_on_the_file_server_are_dead_links() {
        let shikadi = "https://files.shikadi.net/keenwiki/mods/Keen3/m.x.k2.2009-08-12.zip";
        assert!(is_dead(shikadi, 403));
        assert!(is_dead("https://example.com/m.zip", 404));
        assert!(!is_dead("https://example.com/m.zip", 403));
        assert!(!is_dead(shikadi, 500));
    }

    /// Serves each response once, closing the connection after it.
    pub(crate) fn serve(responses: Vec<Vec<u8>>) -> String {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/mod.zip", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for (stream, response) in listener.incoming().zip(responses) {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap() > 2 {
                    line.clear();
                }
                // The client may hang up early, refusing the rest.
                let _ = stream.write_all(&response);
            }
        });
        url
    }

    #[tokio::test]
    async fn downloads_stop_past_twice_the_expected_size() {
        let body = vec![b'k'; 1000];
        let sha = hex(&Sha256::digest(&body));
        let head = |len: Option<usize>| {
            let len = len.map_or(String::new(), |n| format!("Content-Length: {n}\r\n"));
            format!("HTTP/1.1 200 OK\r\n{len}Connection: close\r\n\r\n").into_bytes()
        };
        let url = serve(vec![
            [head(None), body.clone()].concat(),
            [head(Some(body.len())), body.clone()].concat(),
            [head(None), body.clone()].concat(),
        ]);
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("mod.zip");

        // Sent without a length, and with one: both too much for 400 bytes.
        for _ in 0..2 {
            let err = fetch(&url, &sha, 400, &dest, &|_, _| {}).await.unwrap_err();
            assert!(matches!(err, Error::UnexpectedContent(_)), "{err}");
            assert!(!dest.exists() && !dest.with_extension("part").exists());
        }
        // Up to twice the size, the hash decides.
        fetch(&url, &sha, 500, &dest, &|_, _| {}).await.unwrap();
        assert_eq!(fs::read(&dest).unwrap(), body);
    }

    #[test]
    fn checksum_is_enforced() {
        assert!(verify("ABCD", "abcd").is_ok());
        assert!(matches!(
            verify("abcd", "beef"),
            Err(Error::ChecksumMismatch { .. })
        ));
    }

    #[test]
    fn file_name_from_content_disposition() {
        assert_eq!(
            disposition_file_name(r#"attachment; filename="KEEN.ZIP""#).as_deref(),
            Some("KEEN.ZIP")
        );
        assert_eq!(
            disposition_file_name("inline; filename=mod.zip").as_deref(),
            Some("mod.zip")
        );
        assert_eq!(disposition_file_name("attachment"), None);
    }
}
