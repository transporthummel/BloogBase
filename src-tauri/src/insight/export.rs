//! Exporting from the "What's inside" page: each time into a new folder.

use std::fs;
use std::path::Path;

use serde::Serialize;
use specta::Type;

use crate::error::Result;
use crate::paths::free_folder_name;

/// What was exported, and where to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportedFiles {
    pub folder: String,
    pub files: u32,
}

/// Has `write` fill a new folder `folder` in `dest`; returns where it is, and
/// what `write` does. A folder of that name that is there already stays as it
/// is; the new one gets a number. Should `write` fail, nothing stays.
pub(super) fn into_new_folder<T>(
    dest: &Path,
    folder: &str,
    write: impl FnOnce(&Path) -> Result<T>,
) -> Result<(String, T)> {
    let dir = dest.join(free_folder_name(folder, |n| dest.join(n).exists()));
    fs::create_dir(&dir)?;
    match write(&dir) {
        Ok(done) => Ok((dir.display().to_string(), done)),
        Err(e) => {
            // Half an export is of no use, e.g. on a full disk.
            let _ = fs::remove_dir_all(&dir);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;

    #[test]
    fn a_failed_export_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join("Keen 1")).unwrap();
        let failed = into_new_folder(tmp.path(), "Keen 1", |dir| -> Result<()> {
            fs::write(dir.join("half"), "")?;
            Err(Error::NotFound("the rest".into()))
        });
        assert!(failed.is_err());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
}
