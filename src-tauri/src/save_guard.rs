//! Watches a game's saves for ones it couldn't write completely, as on a
//! full disk: Keen 1-3 and QuickSave leave a part of the file behind and say
//! nothing, and loading it ends the running game (Keen 4-6). Such a file gets
//! its last complete version back, or is moved out of the game's way if there
//! is none (docs/saves.md).
//!
//! Only saves whose layout is known from the executable are judged
//! (`quicksave::save_layout`); all others are left alone.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use keen_saves::{SaveLayout, is_complete};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::catalog::Game;
use crate::saves;

/// An incomplete save that was taken care of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Repair {
    /// Its path from the drive root.
    pub file: String,
    /// Its last complete version is back; else it was moved away.
    pub restored: bool,
}

/// What a look at the saves found.
#[derive(Debug, PartialEq, Eq)]
pub enum Seen {
    /// The game wrote a save.
    Saved,
    /// The game couldn't write one completely.
    Failed(Repair),
}

/// Watches the saves of one profile, by path from the drive root.
pub struct Guard {
    game: &'static Game,
    layout: Option<SaveLayout>,
    state: PathBuf,
    /// Where incomplete saves go.
    incomplete: PathBuf,
    /// When each save last changed, as of the last look.
    known: HashMap<String, SystemTime>,
    /// The last complete version of each. Kept here, as the disk may be full.
    last: HashMap<String, Vec<u8>>,
    /// Incomplete ones as the last look saw them: the game may not be done.
    pending: HashMap<String, Vec<u8>>,
    /// Saves reported at the last look: a change right after is the same one
    /// still being written.
    reported: HashSet<String>,
    repaired: Vec<Repair>,
}

impl Guard {
    /// Takes the saves there are now as known, complete or not.
    pub fn new(
        game: &'static Game,
        layout: Option<SaveLayout>,
        state: PathBuf,
        incomplete: PathBuf,
    ) -> Guard {
        let known = saves::written_in(game, &state);
        let mut last = HashMap::new();
        if let Some(layout) = layout {
            for file in known.keys() {
                if let Ok(data) = fs::read(state.join(file))
                    && is_complete(layout, &data)
                {
                    last.insert(file.clone(), data);
                }
            }
        }
        Guard {
            game,
            layout,
            state,
            incomplete,
            known,
            last,
            pending: HashMap::new(),
            reported: HashSet::new(),
            repaired: Vec::new(),
        }
    }

    /// The saves taken care of so far, each once, as it went last.
    pub fn repaired(&self) -> &[Repair] {
        &self.repaired
    }

    /// Looks at the saves while the game runs. An incomplete one is taken
    /// care of once a second look finds it unchanged; if that fails, the
    /// next look tries again.
    pub fn look(&mut self) -> Vec<Seen> {
        let mut seen = Vec::new();
        let mut reported = HashSet::new();
        let now = saves::written_in(self.game, &self.state);
        self.known.retain(|file, _| now.contains_key(file));
        self.pending.retain(|file, _| now.contains_key(file));
        for (file, at) in now {
            let changed = self.known.get(&file) != Some(&at);
            if !changed && !self.pending.contains_key(&file) {
                continue;
            }
            if let Some(layout) = self.layout {
                // The game may have it open; the next look reads it.
                let Ok(data) = fs::read(self.state.join(&file)) else {
                    continue;
                };
                if !is_complete(layout, &data) {
                    self.known.insert(file.clone(), at);
                    if self.pending.get(&file) != Some(&data) {
                        self.pending.insert(file, data);
                    } else if let Some(repair) = self.repair(&file) {
                        seen.push(Seen::Failed(repair));
                    }
                    continue;
                }
                self.pending.remove(&file);
                self.last.insert(file.clone(), data);
            }
            self.known.insert(file.clone(), at);
            if !self.reported.contains(&file) {
                seen.push(Seen::Saved);
            }
            reported.insert(file);
        }
        self.reported = reported;
        seen
    }

    /// Takes care of every incomplete save at once, while no game writes.
    /// `backup` gives the version of one to put back if none was seen.
    pub fn settle(&mut self, backup: impl Fn(&str) -> Option<Vec<u8>>) -> Vec<Repair> {
        let Some(layout) = self.layout else {
            return Vec::new();
        };
        let mut files: Vec<String> = saves::written_in(self.game, &self.state)
            .into_keys()
            .collect();
        files.sort();
        let mut repairs = Vec::new();
        for file in files {
            let Ok(data) = fs::read(self.state.join(&file)) else {
                continue;
            };
            if is_complete(layout, &data) {
                continue;
            }
            if !self.last.contains_key(&file)
                && let Some(data) = backup(&file)
            {
                self.last.insert(file.clone(), data);
            }
            repairs.extend(self.repair(&file));
        }
        repairs
    }

    /// Puts the last complete version of `file` back, or moves the file away.
    /// `None` if that failed.
    fn repair(&mut self, file: &str) -> Option<Repair> {
        let path = self.state.join(file);
        let last = self.last.get(file);
        let done = match last {
            Some(data) => write_back(&path, data),
            None => move_away(&path, &self.incomplete.join(file)),
        };
        if let Err(e) = done {
            tracing::warn!("couldn't take care of the incomplete save {file}: {e}");
            return None;
        }
        let restored = last.is_some();
        tracing::warn!("{file} was incomplete; last version put back: {restored}");
        self.pending.remove(file);
        match fs::metadata(&path).and_then(|m| m.modified()) {
            Ok(at) => self.known.insert(file.to_string(), at),
            Err(_) => self.known.remove(file),
        };
        let repair = Repair {
            file: file.to_string(),
            restored,
        };
        self.repaired.retain(|r| r.file != file);
        self.repaired.push(repair.clone());
        Some(repair)
    }
}

/// Writes `data` over the file in place: on a full disk there may be no room
/// for a second one, nor for this one again once it's emptied.
fn write_back(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = fs::File::options().write(true).open(path)?;
    file.write_all(data)?;
    file.set_len(data.len() as u64)?;
    file.sync_all()?;
    drop(file);
    if fs::read(path)? != data {
        return Err(io::Error::other("it reads back differently"));
    }
    Ok(())
}

/// Moves a file to `to`, over an older one there.
fn move_away(path: &Path, to: &Path) -> io::Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::rename(path, to)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::catalog;

    const SLOT: &str = "SAVEGAM5.CK4";

    fn whole(fill: u8) -> Vec<u8> {
        whole_at(4, fill)
    }

    /// A complete save whose levels start at `at`, `fill` all over.
    pub fn whole_at(at: usize, fill: u8) -> Vec<u8> {
        let mut data = vec![fill; at];
        for _ in 0..3 {
            data.extend([4, 0, fill, fill, fill, fill]);
        }
        for next in [1, 1, 0] {
            data.extend([fill; 72]);
            data.extend([next, 0, 0, 0]);
        }
        data
    }

    struct Profile {
        tmp: tempfile::TempDir,
        guard: Guard,
    }

    impl Profile {
        fn new(layout: Option<SaveLayout>, files: &[(&str, &[u8])]) -> Profile {
            let tmp = tempfile::tempdir().unwrap();
            fs::create_dir(tmp.path().join("state")).unwrap();
            for (name, data) in files {
                fs::write(tmp.path().join("state").join(name), data).unwrap();
            }
            let guard = Guard::new(
                catalog::game("keen4").unwrap(),
                layout,
                tmp.path().join("state"),
                tmp.path().join("incomplete"),
            );
            Profile { tmp, guard }
        }

        fn known(files: &[(&str, &[u8])]) -> Profile {
            Profile::new(Some(SaveLayout::Levels { at: 4 }), files)
        }

        fn file(&self) -> PathBuf {
            self.tmp.path().join("state").join(SLOT)
        }

        /// The game writes the slot, at a time of its own.
        fn write(&self, data: &[u8]) {
            let before = fs::metadata(self.file()).and_then(|m| m.modified()).ok();
            fs::write(self.file(), data).unwrap();
            if let Some(before) = before {
                let file = fs::File::options().write(true).open(self.file()).unwrap();
                file.set_modified(before + std::time::Duration::from_secs(2))
                    .unwrap();
            }
        }

        fn read(&self) -> Vec<u8> {
            fs::read(self.file()).unwrap()
        }
    }

    fn failed(restored: bool) -> Seen {
        Seen::Failed(Repair {
            file: SLOT.into(),
            restored,
        })
    }

    #[test]
    fn a_complete_save_is_saved() {
        let mut p = Profile::known(&[]);
        assert_eq!(p.guard.look(), []);
        p.write(&whole(1));
        assert_eq!(p.guard.look(), [Seen::Saved]);
        assert_eq!(p.guard.look(), []);
        p.write(&whole(2));
        assert_eq!(p.guard.look(), [Seen::Saved]);
        assert_eq!(p.guard.look(), []);
    }

    #[test]
    fn a_partial_save_gets_its_last_version_back() {
        let mut p = Profile::known(&[(SLOT, &whole(1))]);
        assert_eq!(p.guard.look(), []);
        p.write(&whole(2)[..100]);
        assert_eq!(p.guard.look(), []);
        assert_eq!(p.guard.look(), [failed(true)]);
        assert_eq!(p.read(), whole(1));
        assert_eq!(p.guard.look(), []);
        assert_eq!(p.guard.look(), []);
        // A longer partial file is cut to the old length.
        let mut partial = vec![9, 9, 9, 9, 0xFF, 0xFF];
        partial.extend([9; 2000]);
        p.write(&partial);
        p.guard.look();
        assert_eq!(p.guard.look(), [failed(true)]);
        assert_eq!(p.read(), whole(1));
    }

    #[test]
    fn the_last_version_is_the_one_saved_last() {
        let mut p = Profile::known(&[(SLOT, &whole(1))]);
        p.write(&whole(2));
        p.guard.look();
        p.write(&whole(3)[..50]);
        p.guard.look();
        assert_eq!(p.guard.look(), [failed(true)]);
        assert_eq!(p.read(), whole(2));
    }

    #[test]
    fn a_first_partial_save_is_moved_away() {
        let mut p = Profile::known(&[]);
        let partial = &whole(1)[..100];
        p.write(partial);
        assert_eq!(p.guard.look(), []);
        assert_eq!(p.guard.look(), [failed(false)]);
        assert!(!p.file().exists());
        let kept = p.tmp.path().join("incomplete").join(SLOT);
        assert_eq!(fs::read(&kept).unwrap(), partial);
        assert_eq!(p.guard.look(), []);
        // The next one takes its place.
        p.write(b"");
        p.guard.look();
        assert_eq!(p.guard.look(), [failed(false)]);
        assert_eq!(fs::read(&kept).unwrap(), b"");
    }

    #[test]
    fn a_save_still_being_written_is_left_alone() {
        let mut p = Profile::known(&[(SLOT, &whole(1))]);
        let new = whole(2);
        for end in [0, 10, 100, 200] {
            p.write(&new[..end]);
            assert_eq!(p.guard.look(), [], "{end}");
            assert_eq!(p.read(), &new[..end]);
        }
        p.write(&new);
        assert_eq!(p.guard.look(), [Seen::Saved]);
        assert_eq!(p.guard.look(), []);
        assert_eq!(p.read(), new);
    }

    #[test]
    fn without_a_layout_nothing_is_touched() {
        let mut p = Profile::new(None, &[(SLOT, &whole(1))]);
        p.write(b"cut");
        assert_eq!(p.guard.look(), [Seen::Saved]);
        assert_eq!(p.guard.look(), []);
        assert_eq!(p.guard.look(), []);
        assert_eq!(p.guard.settle(|_| Some(whole(1))), []);
        assert_eq!(p.read(), b"cut");
    }

    #[test]
    fn a_failed_repair_is_tried_again() {
        let mut p = Profile::known(&[(SLOT, &whole(1))]);
        let partial = &whole(2)[..100];
        p.write(partial);
        let read_only = |on| {
            let mut permissions = fs::metadata(p.file()).unwrap().permissions();
            permissions.set_readonly(on);
            fs::set_permissions(p.file(), permissions).unwrap();
        };
        read_only(true);
        let file = p.file();
        for _ in 0..3 {
            assert_eq!(p.guard.look(), []);
        }
        assert_eq!(fs::read(&file).unwrap(), partial);
        #[allow(clippy::permissions_set_readonly_false)]
        {
            let mut permissions = fs::metadata(&file).unwrap().permissions();
            permissions.set_readonly(false);
            fs::set_permissions(&file, permissions).unwrap();
        }
        assert_eq!(p.guard.look(), [failed(true)]);
        assert_eq!(p.read(), whole(1));
    }

    #[test]
    fn settling_takes_the_backups_at_once() {
        let mut p = Profile::known(&[(SLOT, &whole(1)[..100]), ("SAVEGAM0.CK4", &whole(7))]);
        // Left from before, so it's no news while the game runs.
        assert_eq!(p.guard.look(), []);
        assert_eq!(p.guard.look(), []);
        let repairs = p.guard.settle(|file| {
            assert_eq!(file, SLOT);
            Some(whole(3))
        });
        assert_eq!(
            repairs,
            [Repair {
                file: SLOT.into(),
                restored: true
            }]
        );
        assert_eq!(p.read(), whole(3));
        assert_eq!(p.guard.look(), []);
        // It's the last version from now on.
        p.write(b"");
        assert_eq!(p.guard.settle(|_| None).len(), 1);
        assert_eq!(p.read(), whole(3));
    }

    #[test]
    fn each_repaired_save_is_listed_once() {
        let mut p = Profile::known(&[]);
        for _ in 0..2 {
            p.write(b"cut");
            p.guard.look();
            assert_eq!(p.guard.look(), [failed(false)]);
        }
        p.write(&whole(1));
        p.guard.look();
        p.write(b"cut");
        p.guard.settle(|_| None);
        let repaired = Repair {
            file: SLOT.into(),
            restored: true,
        };
        assert_eq!(p.guard.repaired(), [repaired]);
    }

    /// On a really full disk, a save stops at a clean cut and is taken care
    /// of all the same. Fills the drive of `$KEEN_FULL_DISK`, a folder on a
    /// small one of its own (docs/testing.md), and empties it again.
    ///
    /// `KEEN_FULL_DISK=<folder> cargo test save_guard::tests::a_full_disk -- --ignored`
    #[test]
    #[ignore = "fills a drive"]
    fn a_full_disk() {
        let root = PathBuf::from(std::env::var_os("KEEN_FULL_DISK").expect("KEEN_FULL_DISK"));
        let free = crate::storage::free_space(&root).unwrap();
        assert!(free < 100 << 20, "{free} bytes free: not a small drive");
        let tmp = tempfile::tempdir_in(&root).unwrap();
        let state = tmp.path().join("state");
        fs::create_dir(&state).unwrap();
        let (old, new) = (whole_at(9000, 1), whole_at(60_000, 2));
        fs::write(state.join(SLOT), &old).unwrap();
        let layout = Some(SaveLayout::Levels { at: 9000 });
        let mut guard = Guard::new(
            catalog::game("keen4").unwrap(),
            layout,
            state.clone(),
            tmp.path().join("incomplete"),
        );

        let mut filler = fs::File::create(tmp.path().join("filler")).unwrap();
        for size in [1 << 20, 4096, 1] {
            while filler.write_all(&vec![0; size]).is_ok() {}
        }
        filler.sync_all().unwrap();

        for file in [SLOT, "SAVEGAM0.CK4"] {
            // As the games open it: made if it's missing, never emptied.
            let mut save = fs::File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(state.join(file))
                .unwrap();
            assert!(save.write_all(&new).is_err(), "{file}: the disk isn't full");
            drop(save);
            let cut = fs::read(state.join(file)).unwrap();
            println!("{file}: {} of {} bytes", cut.len(), new.len());
            assert!(new.starts_with(&cut), "{file}: new data before old");
        }
        guard.look();
        assert_eq!(guard.look().len(), 2);
        assert_eq!(fs::read(state.join(SLOT)).unwrap(), old);
        assert!(!state.join("SAVEGAM0.CK4").exists());
        assert!(tmp.path().join("incomplete/SAVEGAM0.CK4").is_file());
    }

    #[test]
    fn a_save_in_a_folder_keeps_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state");
        fs::create_dir_all(state.join("KEEN")).unwrap();
        fs::write(state.join("KEEN").join(SLOT), b"cut").unwrap();
        let mut game = catalog::game("keen4").unwrap().clone();
        game.save_dirs = vec!["KEEN".into()];
        let incomplete = tmp.path().join("incomplete");
        let layout = Some(SaveLayout::Levels { at: 4 });
        let mut guard = Guard::new(Box::leak(Box::new(game)), layout, state, incomplete);
        let repairs = guard.settle(|_| None);
        assert_eq!(repairs[0].file, format!("KEEN/{SLOT}"));
        let kept = tmp.path().join("incomplete/KEEN").join(SLOT);
        assert_eq!(fs::read(kept).unwrap(), b"cut");
    }
}
