//! Watches a game's saves for ones it couldn't write completely, as on a
//! full disk: Keen 1-3 and QuickSave leave a part of the file behind and say
//! nothing, and loading it ends the running game (Keen 4-6). Such a file gets
//! its last complete version back, or is moved out of the game's way if there
//! is none (docs/saves.md).
//!
//! Only saves whose layout is known from the executable are judged
//! (`quicksave::save_layout`); all others are left alone.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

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
    /// The slot as the game numbers it.
    pub slot: Option<u32>,
    pub outcome: Outcome,
}

/// What became of an incomplete save.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// Its last complete version is back.
    Restored,
    /// There was none, so it was moved away.
    Removed,
    /// Neither worked; it's still there.
    Failed,
}

/// How many looks in a row have to find a save unchanged before it counts as
/// written to its end: the game may pause between two parts of it.
const QUIET: u32 = 4;

/// How often [`Guard::settle`] tries, and how long it waits in between.
const TRIES: u32 = 3;
const RETRY: Duration = Duration::from_millis(200);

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
    /// Saves that changed a moment ago: the game may not be done.
    fresh: HashMap<String, Fresh>,
    repaired: Vec<Repair>,
}

/// A save as the last look saw it, not yet known to be finished.
struct Fresh {
    data: Vec<u8>,
    /// The looks in a row that found it unchanged.
    quiet: u32,
    /// Reported as saved since it changed last.
    reported: bool,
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
            fresh: HashMap::new(),
            repaired: Vec::new(),
        }
    }

    /// The incomplete saves so far, each once, as it went last.
    pub fn repaired(&self) -> &[Repair] {
        &self.repaired
    }

    /// Looks at the saves while the game runs. One counts as finished once
    /// [`QUIET`] more looks found it unchanged: a complete one is then the
    /// last version, an incomplete one is taken care of. If that fails, the
    /// next look tries again.
    pub fn look(&mut self) -> Vec<Seen> {
        let mut seen = Vec::new();
        let now = saves::written_in(self.game, &self.state);
        self.known.retain(|file, _| now.contains_key(file));
        self.fresh.retain(|file, _| now.contains_key(file));
        for (file, at) in now {
            let mut changed = self.known.get(&file) != Some(&at);
            if !changed && !self.fresh.contains_key(&file) {
                continue;
            }
            // The game may have it open; the next look reads it.
            let Ok(data) = fs::read(self.state.join(&file)) else {
                continue;
            };
            self.known.insert(file.clone(), at);
            let before = self.fresh.get(&file);
            changed |= before.is_none_or(|b| b.data != data);
            let complete = self.layout.is_none_or(|l| is_complete(l, &data));
            let mut reported = before.is_some_and(|b| b.reported);
            let quiet = match before {
                Some(b) if !changed => b.quiet + 1,
                _ => 0,
            };
            if complete && changed {
                // A change right after the last one is the same save still
                // being written.
                if !(reported && before.is_some_and(|b| b.quiet == 0)) {
                    seen.push(Seen::Saved);
                }
                reported = true;
                self.forget_failed(&file);
            }
            let save = Fresh {
                data,
                quiet,
                reported,
            };
            if quiet < QUIET {
                self.fresh.insert(file, save);
            } else if complete {
                self.fresh.remove(&file);
                if self.layout.is_some() {
                    self.last.insert(file, save.data);
                }
            } else {
                match self.repair(&file, &save.data) {
                    Ok(repair) => {
                        self.fresh.remove(&file);
                        seen.push(Seen::Failed(repair));
                    }
                    Err(e) => {
                        if quiet == QUIET {
                            tracing::warn!("couldn't repair the incomplete save {file} yet: {e}");
                        }
                        self.fresh.insert(file, save);
                    }
                }
            }
        }
        seen
    }

    /// Takes care of every incomplete save at once, while no game of ours
    /// runs. One that changes within `wait` is left alone: a game that went
    /// on without BloogBase may be writing it. `backup` gives the version of
    /// one to put back if none was seen. What fails is in the result too, and
    /// the next look tries it again.
    pub fn settle(
        &mut self,
        wait: Duration,
        backup: impl Fn(&str) -> Option<Vec<u8>>,
    ) -> Vec<Repair> {
        let Some(layout) = self.layout else {
            return Vec::new();
        };
        let mut incomplete = Vec::new();
        for file in saves::written_in(self.game, &self.state).into_keys() {
            match fs::read(self.state.join(&file)) {
                Ok(data) if is_complete(layout, &data) => self.forget_failed(&file),
                Ok(data) => incomplete.push((file, data)),
                Err(e) => tracing::warn!("can't check the save {file}: {e}"),
            }
        }
        if !incomplete.is_empty() {
            std::thread::sleep(wait);
        }
        incomplete.sort();
        let mut repairs = Vec::new();
        for (file, data) in incomplete {
            if !fs::read(self.state.join(&file)).is_ok_and(|now| now == data) {
                continue;
            }
            if !self.last.contains_key(&file)
                && let Some(data) = backup(&file)
            {
                self.last.insert(file.clone(), data);
            }
            let mut result = self.repair(&file, &data);
            for _ in 1..TRIES {
                if result.is_ok() {
                    break;
                }
                std::thread::sleep(RETRY);
                result = self.repair(&file, &data);
            }
            repairs.push(result.unwrap_or_else(|e| {
                tracing::error!("couldn't repair the incomplete save {file}: {e}");
                let save = Fresh {
                    data,
                    quiet: QUIET,
                    reported: false,
                };
                self.fresh.insert(file.clone(), save);
                self.note(&file, Outcome::Failed)
            }));
        }
        repairs
    }

    /// Puts the last complete version of `file` back, or moves the file away.
    /// `data` is what's in it now.
    fn repair(&mut self, file: &str, data: &[u8]) -> io::Result<Repair> {
        let path = self.state.join(file);
        let aside = self.incomplete.join(file);
        let outcome = match self.last.get(file) {
            Some(last) => {
                write_back(&path, last)?;
                // Should it have been a good one after all. Only now, as
                // there may be no room for both.
                if let Err(e) = keep(&aside, data) {
                    tracing::warn!("couldn't keep the incomplete {file}: {e}");
                }
                Outcome::Restored
            }
            None => {
                move_away(&path, &aside)?;
                Outcome::Removed
            }
        };
        tracing::warn!("{file} was incomplete: {outcome:?}");
        match fs::metadata(&path).and_then(|m| m.modified()) {
            Ok(at) => self.known.insert(file.to_string(), at),
            Err(_) => self.known.remove(file),
        };
        Ok(self.note(file, outcome))
    }

    /// Lists what became of `file`, in place of what did before.
    fn note(&mut self, file: &str, outcome: Outcome) -> Repair {
        let repair = Repair {
            file: file.to_string(),
            slot: saves::slot(self.game, file),
            outcome,
        };
        self.repaired.retain(|r| r.file != file);
        self.repaired.push(repair.clone());
        repair
    }

    /// `file` is complete again, so a repair that failed doesn't matter.
    fn forget_failed(&mut self, file: &str) {
        self.repaired
            .retain(|r| r.file != file || r.outcome != Outcome::Failed);
    }
}

/// Opens a file to write to it, on Windows only if no one else has it open,
/// such as the game still writing it.
fn open_alone(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::File::options();
    options.write(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0);
    options.open(path)
}

/// Writes `data` over the file in place: on a full disk there may be no room
/// for a second one, nor for this one again once it's emptied.
fn write_back(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = open_alone(path)?;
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
    drop(open_alone(path)?);
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::rename(path, to)
}

/// Writes `data` to `to`, over an older one there.
fn keep(to: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(to, data)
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

    fn repair(outcome: Outcome) -> Repair {
        let file = SLOT.into();
        Repair {
            file,
            slot: Some(6),
            outcome,
        }
    }

    fn failed(outcome: Outcome) -> Seen {
        Seen::Failed(repair(outcome))
    }

    /// Looks until what was written last counts as finished.
    fn looks(guard: &mut Guard) -> Vec<Seen> {
        (0..=QUIET).flat_map(|_| guard.look()).collect()
    }

    const AT_ONCE: Duration = Duration::ZERO;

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
        let partial = &whole(2)[..100];
        p.write(partial);
        for _ in 0..QUIET {
            assert_eq!(p.guard.look(), []);
            assert_eq!(p.read(), partial);
        }
        assert_eq!(p.guard.look(), [failed(Outcome::Restored)]);
        assert_eq!(p.read(), whole(1));
        assert_eq!(looks(&mut p.guard), []);
        // What it replaced is kept, should the verdict be wrong.
        let kept = p.tmp.path().join("incomplete").join(SLOT);
        assert_eq!(fs::read(kept).unwrap(), partial);
        // A longer partial file is cut to the old length.
        let mut partial = vec![9, 9, 9, 9, 0xFF, 0xFF];
        partial.extend([9; 2000]);
        p.write(&partial);
        assert_eq!(looks(&mut p.guard), [failed(Outcome::Restored)]);
        assert_eq!(p.read(), whole(1));
    }

    #[test]
    fn the_last_version_is_the_one_saved_last() {
        let mut p = Profile::known(&[(SLOT, &whole(1))]);
        p.write(&whole(2));
        assert_eq!(looks(&mut p.guard), [Seen::Saved]);
        p.write(&whole(3)[..50]);
        assert_eq!(looks(&mut p.guard), [failed(Outcome::Restored)]);
        assert_eq!(p.read(), whole(2));
    }

    /// New data in front of old may pass as complete while the game writes.
    #[test]
    fn a_mixture_seen_while_writing_isnt_the_last_version() {
        let mut p = Profile::known(&[(SLOT, &whole(1))]);
        let mut mixture = whole(2);
        mixture[200..].copy_from_slice(&whole(1)[200..]);
        p.write(&mixture);
        assert_eq!(p.guard.look(), [Seen::Saved]);
        p.write(&whole(2)[..210]);
        assert_eq!(looks(&mut p.guard), [failed(Outcome::Restored)]);
        assert_eq!(p.read(), whole(1));
    }

    #[test]
    fn a_first_partial_save_is_moved_away() {
        let mut p = Profile::known(&[]);
        let partial = &whole(1)[..100];
        p.write(partial);
        assert_eq!(looks(&mut p.guard), [failed(Outcome::Removed)]);
        assert!(!p.file().exists());
        let kept = p.tmp.path().join("incomplete").join(SLOT);
        assert_eq!(fs::read(&kept).unwrap(), partial);
        assert_eq!(p.guard.look(), []);
        // The next one takes its place.
        p.write(b"");
        assert_eq!(looks(&mut p.guard), [failed(Outcome::Removed)]);
        assert_eq!(fs::read(&kept).unwrap(), b"");
    }

    #[test]
    fn a_save_still_being_written_is_left_alone() {
        let mut p = Profile::known(&[(SLOT, &whole(1))]);
        let new = whole(2);
        for end in [0, 10, 100, 200] {
            p.write(&new[..end]);
            // The game takes its time between two parts.
            for _ in 0..QUIET {
                assert_eq!(p.guard.look(), [], "{end}");
            }
            assert_eq!(p.read(), &new[..end]);
        }
        p.write(&new);
        assert_eq!(looks(&mut p.guard), [Seen::Saved]);
        assert_eq!(p.read(), new);
    }

    /// As DOSBox holds it, sharing it for reading and writing.
    #[cfg(windows)]
    #[test]
    fn a_save_the_game_has_open_is_left_alone() {
        for before in [vec![(SLOT, whole(1))], vec![]] {
            let before: Vec<(&str, &[u8])> = before.iter().map(|(n, d)| (*n, &d[..])).collect();
            let mut p = Profile::known(&before);
            p.write(b"cut");
            let held = fs::File::options().write(true).open(p.file()).unwrap();
            for _ in 0..3 {
                assert_eq!(looks(&mut p.guard), []);
            }
            assert_eq!(p.read(), b"cut");
            drop(held);
            assert_eq!(p.guard.look().len(), 1);
        }
    }

    #[test]
    fn without_a_layout_nothing_is_touched() {
        let mut p = Profile::new(None, &[(SLOT, &whole(1))]);
        p.write(b"cut");
        assert_eq!(p.guard.look(), [Seen::Saved]);
        assert_eq!(p.guard.look(), []);
        assert_eq!(p.guard.look(), []);
        assert_eq!(p.guard.settle(AT_ONCE, |_| Some(whole(1))), []);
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
            assert_eq!(looks(&mut p.guard), []);
        }
        assert_eq!(fs::read(&file).unwrap(), partial);
        #[allow(clippy::permissions_set_readonly_false)]
        {
            let mut permissions = fs::metadata(&file).unwrap().permissions();
            permissions.set_readonly(false);
            fs::set_permissions(&file, permissions).unwrap();
        }
        assert_eq!(p.guard.look(), [failed(Outcome::Restored)]);
        assert_eq!(p.read(), whole(1));
    }

    #[cfg(windows)]
    #[test]
    fn a_repair_that_fails_at_the_start_is_tried_while_playing() {
        let mut p = Profile::known(&[(SLOT, b"cut")]);
        let held = fs::File::options().write(true).open(p.file()).unwrap();
        let repairs = p.guard.settle(AT_ONCE, |_| Some(whole(1)));
        assert_eq!(repairs, [repair(Outcome::Failed)]);
        assert_eq!(p.guard.repaired(), [repair(Outcome::Failed)]);
        assert_eq!(p.guard.look(), []);
        drop(held);
        assert_eq!(p.guard.look(), [failed(Outcome::Restored)]);
        assert_eq!(p.guard.repaired(), [repair(Outcome::Restored)]);
        assert_eq!(p.read(), whole(1));
    }

    #[cfg(windows)]
    #[test]
    fn a_failed_repair_is_forgotten_once_the_game_saves_again() {
        let mut p = Profile::known(&[(SLOT, b"cut")]);
        let held = fs::File::options().write(true).open(p.file()).unwrap();
        p.guard.settle(AT_ONCE, |_| None);
        drop(held);
        p.write(&whole(1));
        assert_eq!(looks(&mut p.guard), [Seen::Saved]);
        assert_eq!(p.guard.repaired(), []);
    }

    #[test]
    fn settling_leaves_a_save_that_still_grows() {
        let mut p = Profile::known(&[(SLOT, &whole(1)[..100])]);
        let file = p.file();
        let game = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            fs::write(file, whole(1)).unwrap();
        });
        let repairs = p.guard.settle(Duration::from_millis(600), |_| None);
        game.join().unwrap();
        assert_eq!(repairs, []);
        assert_eq!(p.read(), whole(1));
    }

    #[test]
    fn settling_takes_the_backups_at_once() {
        let mut p = Profile::known(&[(SLOT, &whole(1)[..100]), ("SAVEGAM0.CK4", &whole(7))]);
        // Left from before, so it's no news while the game runs.
        assert_eq!(p.guard.look(), []);
        assert_eq!(p.guard.look(), []);
        let repairs = p.guard.settle(AT_ONCE, |file| {
            assert_eq!(file, SLOT);
            Some(whole(3))
        });
        assert_eq!(repairs, [repair(Outcome::Restored)]);
        assert_eq!(p.read(), whole(3));
        assert_eq!(p.guard.look(), []);
        // It's the last version from now on.
        p.write(b"");
        assert_eq!(p.guard.settle(AT_ONCE, |_| None).len(), 1);
        assert_eq!(p.read(), whole(3));
    }

    #[test]
    fn each_repaired_save_is_listed_once() {
        let mut p = Profile::known(&[]);
        for _ in 0..2 {
            p.write(b"cut");
            assert_eq!(looks(&mut p.guard), [failed(Outcome::Removed)]);
        }
        p.write(&whole(1));
        looks(&mut p.guard);
        p.write(b"cut");
        p.guard.settle(AT_ONCE, |_| None);
        assert_eq!(p.guard.repaired(), [repair(Outcome::Restored)]);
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
        assert_eq!(looks(&mut guard).len(), 2);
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
        let repairs = guard.settle(AT_ONCE, |_| None);
        assert_eq!(repairs[0].file, format!("KEEN/{SLOT}"));
        let kept = tmp.path().join("incomplete/KEEN").join(SLOT);
        assert_eq!(fs::read(kept).unwrap(), b"cut");
    }
}
