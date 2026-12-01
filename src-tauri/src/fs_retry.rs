//! File operations Windows refuses for a moment now and then. A virus
//! scanner or the search indexer opens files just written, and while one is
//! open, it can't be moved, nor can the folder it's in ("Zugriff
//! verweigert", os error 5). Tests failed so about once in 30 runs.

use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// How long a refusal may last before it counts.
const PATIENCE: Duration = Duration::from_secs(2);

/// `fs::rename`, tried again while Windows refuses it, for up to
/// [`PATIENCE`].
pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    rename_within(from.as_ref(), to.as_ref(), PATIENCE)
}

fn rename_within(from: &Path, to: &Path, patience: Duration) -> io::Result<()> {
    let until = Instant::now() + patience;
    let mut wait = Duration::from_millis(10);
    loop {
        match std::fs::rename(from, to) {
            Err(e) if refused_for_now(&e) && Instant::now() < until => {
                std::thread::sleep(wait);
                wait = (wait * 2).min(Duration::from_millis(200));
            }
            result => return result,
        }
    }
}

/// Access denied, or a sharing violation (os error 32).
fn refused_for_now(e: &io::Error) -> bool {
    cfg!(windows) && (e.kind() == io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32))
}

#[cfg(all(test, windows))]
mod tests {
    use std::fs::{self, File};
    use std::os::windows::fs::OpenOptionsExt;

    use super::*;

    /// A file in `dir` held open as a scanner does: others may read it, but
    /// not delete or move it.
    fn hold(dir: &Path) -> File {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("KEEN4E.EXE"), b"MZ").unwrap();
        File::options()
            .read(true)
            // FILE_SHARE_READ
            .share_mode(1)
            .open(dir.join("KEEN4E.EXE"))
            .unwrap()
    }

    #[test]
    fn moves_a_folder_once_its_file_is_let_go() {
        let tmp = tempfile::tempdir().unwrap();
        let (from, to) = (tmp.path().join("staging"), tmp.path().join("base"));
        let held = hold(&from);
        assert_eq!(
            fs::rename(&from, &to).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        let scanner = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            drop(held);
        });
        rename(&from, &to).unwrap();
        scanner.join().unwrap();
        assert!(to.join("KEEN4E.EXE").is_file());
    }

    #[test]
    fn gives_up_on_a_lasting_refusal() {
        let tmp = tempfile::tempdir().unwrap();
        let (from, to) = (tmp.path().join("staging"), tmp.path().join("base"));
        let _held = hold(&from);
        let err = rename_within(&from, &to, Duration::from_millis(100)).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    }
}
