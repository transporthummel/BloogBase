//! The on-disk data layout (PLAN.md §4.3).

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// In the app config dir: the data root the user chose, if not the default.
const LOCATION_FILE: &str = "data-location.txt";

/// Where debug builds keep their data, in the project's `.local/dev-data`,
/// so a build in progress never touches the installed app's library. Also
/// their config dir, as on Windows, so a moved data folder stays theirs.
pub fn dev_root() -> Option<PathBuf> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).parent()?;
    cfg!(debug_assertions).then(|| project.join(".local").join("dev-data"))
}

/// And their WebView2 profile (the frontend's settings live there). Windows
/// only, as WebView2 is.
#[cfg(windows)]
pub fn dev_webview_dir() -> Option<PathBuf> {
    dev_root().and_then(|d| Some(d.parent()?.join("dev-webview")))
}

/// The data root: the user's choice if one was saved, else `default`.
pub fn resolve_root(config_dir: &Path, default: PathBuf) -> PathBuf {
    match std::fs::read_to_string(config_dir.join(LOCATION_FILE)) {
        Ok(s) if !s.trim().is_empty() => PathBuf::from(s.trim()),
        _ => default,
    }
}

/// Remembers `root` as the data root for the next start; the default root
/// removes the pointer.
pub fn save_root(config_dir: &Path, default: &Path, root: &Path) -> Result<()> {
    let file = config_dir.join(LOCATION_FILE);
    if root == default {
        match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => return Ok(()),
        }
    }
    std::fs::create_dir_all(config_dir)?;
    std::fs::write(file, root.display().to_string())?;
    Ok(())
}

/// The data root to use inside a folder the user picked: the folder itself
/// if it's empty or already holds BloogBase data, else a new `BloogBase`
/// subfolder. Makes sure it can be written to.
pub fn root_in(chosen: &Path) -> Result<PathBuf> {
    if !chosen.is_absolute() {
        return Err(Error::InvalidLocation(format!(
            "{} is not an absolute path",
            chosen.display()
        )));
    }
    let empty = match std::fs::read_dir(chosen) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(e) => return Err(Error::InvalidLocation(e.to_string())),
    };
    let root = if empty || chosen.join("bloogbase.db").is_file() {
        chosen.to_path_buf()
    } else {
        chosen.join("BloogBase")
    };
    let probe = root.join(".bloogbase-write-test");
    std::fs::create_dir_all(&root)
        .and_then(|()| std::fs::write(&probe, b""))
        .and_then(|()| std::fs::remove_file(&probe))
        .map_err(|e| Error::InvalidLocation(format!("{}: {e}", root.display())))?;
    Ok(root)
}

/// The Windows uninstaller removes these from a data folder outside the
/// default one (`windows/hooks.nsh`); keep it in step.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub database: PathBuf,
    pub runtimes: PathBuf,
    pub library: PathBuf,
    pub mods: PathBuf,
    pub profiles: PathBuf,
    pub backups: PathBuf,
    pub cache: PathBuf,
    pub configs: PathBuf,
    pub logs: PathBuf,
}

/// Per-profile directories (PLAN.md §4.3).
#[derive(Debug, Clone)]
pub struct ProfileDirs {
    pub config: PathBuf,
    pub override_conf: PathBuf,
    /// Written on every launch, never edited by the user.
    pub launch_conf: PathBuf,
    /// The defaults layer of a mod that needs more than its engine's.
    pub defaults_conf: PathBuf,
    /// DOSBox's key and controller bindings, named in the launch layer.
    pub mapper: PathBuf,
    /// What the global settings changed for the session under way.
    pub settings_session: PathBuf,
    /// Mounted as drive X: where the screen is saved after the game.
    pub exit_screen: PathBuf,
    pub capture: PathBuf,
    /// First frames of the videos in `capture`.
    pub video_thumbs: PathBuf,
    /// Saves the game couldn't write completely, moved out of its way
    /// (`save_guard.rs`).
    pub incomplete: PathBuf,
}

impl AppPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let at = |name: &str| root.join(name);
        AppPaths {
            database: at("bloogbase.db"),
            runtimes: at("runtimes"),
            library: at("library"),
            mods: at("mods"),
            profiles: at("profiles"),
            backups: at("backups"),
            cache: at("cache"),
            configs: at("configs"),
            logs: at("logs"),
            root,
        }
    }

    fn dirs(&self) -> [&Path; 9] {
        [
            &self.root,
            &self.runtimes,
            &self.library,
            &self.mods,
            &self.profiles,
            &self.backups,
            &self.cache,
            &self.configs,
            &self.logs,
        ]
    }

    pub fn profile(&self, id: &str) -> ProfileDirs {
        let root = self.profiles.join(id);
        let config = root.join("config");
        ProfileDirs {
            override_conf: config.join("override.conf"),
            launch_conf: root.join("generated").join("launch.conf"),
            defaults_conf: root.join("generated").join("defaults.conf"),
            mapper: root.join("generated").join(crate::keymap::FILE),
            settings_session: root.join("generated").join("settings-session.json"),
            exit_screen: root.join("generated").join("exit"),
            capture: root.join("capture"),
            video_thumbs: root.join("generated").join("video-thumbs"),
            incomplete: root.join("incomplete"),
            config,
        }
    }

    /// The files of mod `id`, those of its `variant` for a mod with
    /// variants ([`mod_files_in`]).
    pub fn mod_files(&self, id: &str, variant: Option<&str>) -> PathBuf {
        mod_files_in(&self.mods.join(id), variant)
    }

    /// Shipped per-engine defaults, written out so DOSBox can read them.
    pub fn default_conf(&self, engine: &str) -> PathBuf {
        self.configs.join("defaults").join(format!("{engine}.conf"))
    }

    /// A mod profile's lower layer: base files with the mod on top (§4.2).
    pub fn composed(&self, profile_id: &str) -> PathBuf {
        self.cache.join("composed").join(profile_id)
    }

    /// The options from the settings page, as a config layer.
    pub fn options_conf(&self) -> PathBuf {
        self.configs.join("options.conf")
    }

    pub fn global_override_conf(&self) -> PathBuf {
        self.configs.join("global-override.conf")
    }

    /// Creates all top-level directories. Safe to call on every start.
    pub fn ensure(&self) -> Result<()> {
        for dir in self.dirs() {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    /// Removes this data folder if nothing of the player's is in it: the
    /// default one the first start made before the wizard chose another.
    /// Only what BloogBase puts there goes (as in `windows/hooks.nsh`); the
    /// folder itself only if that leaves it empty, as it also holds the
    /// pointer to the chosen one on Windows and macOS. Returns whether it
    /// removed anything.
    pub fn remove_if_unused(&self) -> Result<bool> {
        if self.database.exists() {
            if crate::db::holds_anything(&self.database)? {
                return Ok(false);
            }
        } else if self.dirs()[1..].iter().any(|dir| !is_empty_dir(dir)) {
            return Ok(false);
        }
        // The database first: on Windows that fails while another BloogBase
        // still has it open, before anything else is gone.
        let mut removed = false;
        for ext in ["", "-wal", "-shm"] {
            let file = self.root.join(format!("bloogbase.db{ext}"));
            removed |= gone(std::fs::remove_file(file))?;
        }
        for dir in &self.dirs()[1..] {
            removed |= gone(std::fs::remove_dir_all(dir))?;
        }
        // Not empty when it holds the app's own settings.
        let _ = std::fs::remove_dir(&self.root);
        Ok(removed)
    }
}

/// The files of the mod in `mod_dir`: `files/`, or for a mod with variants
/// (PLAN.md §9.7) `variants/<variant>/`, each a whole mod root.
pub fn mod_files_in(mod_dir: &Path, variant: Option<&str>) -> PathBuf {
    match variant {
        Some(v) => mod_dir.join("variants").join(v),
        None => mod_dir.join("files"),
    }
}

/// A name that's safe as a file or folder name on every system, else
/// `fallback`.
pub fn safe_name(name: &str, fallback: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let safe = safe.trim().trim_end_matches('.').trim();
    if safe.is_empty() {
        fallback.to_string()
    } else {
        safe.to_string()
    }
}

/// File `file` in `dir`, or "name (2).ext" and so on if that's taken.
pub fn free_file(dir: &Path, file: &str) -> PathBuf {
    let path = dir.join(file);
    if !path.exists() {
        return path;
    }
    let (stem, ext) = match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, format!(".{ext}")),
        _ => (file, String::new()),
    };
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .expect("a free name")
}

/// The name `name`, or "name (2)" and so on, whichever `taken` doesn't
/// take; for folders, whose names have no extension.
pub fn free_folder_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    (2..)
        .map(|n| format!("{name} ({n})"))
        .find(|n| !taken(n))
        .expect("a free name")
}

fn is_empty_dir(dir: &Path) -> bool {
    std::fs::read_dir(dir).map_or(true, |mut entries| entries.next().is_none())
}

/// Whether a removal removed something; a missing one is no error.
fn gone(result: std::io::Result<()>) -> Result<bool> {
    match result {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_creates_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path().join("data"));
        paths.ensure().unwrap();
        for dir in paths.dirs() {
            assert!(dir.is_dir(), "{} missing", dir.display());
        }
        assert_eq!(paths.database, tmp.path().join("data").join("bloogbase.db"));
        // Idempotent.
        paths.ensure().unwrap();
    }

    #[test]
    fn safe_and_free_names() {
        assert_eq!(safe_name("Keen: \"Dreams\"?", "x"), "Keen_ _Dreams__");
        assert_eq!(safe_name(" .. ", "keen4-1"), "keen4-1");
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a.png"), b"").unwrap();
        std::fs::write(tmp.path().join("README"), b"").unwrap();
        assert_eq!(free_file(tmp.path(), "a.png"), tmp.path().join("a (2).png"));
        assert_eq!(
            free_file(tmp.path(), "README"),
            tmp.path().join("README (2)")
        );
        assert_eq!(free_file(tmp.path(), "b.png"), tmp.path().join("b.png"));
        let taken = ["Clouds Unseen", "Clouds Unseen (2)"];
        assert_eq!(
            free_folder_name("Clouds Unseen", |n| taken.contains(&n)),
            "Clouds Unseen (3)"
        );
        assert_eq!(free_folder_name("Other", |n| taken.contains(&n)), "Other");
    }

    #[test]
    fn location_pointer_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let config = tmp.path().join("config");
        let default = tmp.path().join("default");
        let custom = tmp.path().join("custom");
        assert_eq!(resolve_root(&config, default.clone()), default);
        save_root(&config, &default, &custom).unwrap();
        assert_eq!(resolve_root(&config, default.clone()), custom);
        save_root(&config, &default, &default).unwrap();
        assert_eq!(resolve_root(&config, default.clone()), default);
        // Saving the default twice is fine.
        save_root(&config, &default, &default).unwrap();
    }

    #[test]
    fn root_in_uses_empty_or_existing_folders_and_nests_otherwise() {
        let tmp = tempfile::tempdir().unwrap();
        let fresh = tmp.path().join("new");
        assert_eq!(root_in(&fresh).unwrap(), fresh);
        assert!(fresh.is_dir());

        let existing = tmp.path().join("existing");
        std::fs::create_dir(&existing).unwrap();
        std::fs::write(existing.join("bloogbase.db"), b"").unwrap();
        assert_eq!(root_in(&existing).unwrap(), existing);

        let busy = tmp.path().join("Documents");
        std::fs::create_dir(&busy).unwrap();
        std::fs::write(busy.join("letter.txt"), b"").unwrap();
        assert_eq!(root_in(&busy).unwrap(), busy.join("BloogBase"));

        assert!(matches!(
            root_in(Path::new("relative")),
            Err(Error::InvalidLocation(_))
        ));
    }

    #[test]
    fn removes_a_data_folder_only_while_nothing_of_the_players_is_in_it() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::new(tmp.path().join("default"));
        paths.ensure().unwrap();
        drop(crate::db::Db::open(&paths.database).unwrap());
        std::fs::write(paths.cache.join("index.json"), b"{}").unwrap();
        // The app's own settings, next to the data on Windows and macOS.
        std::fs::write(paths.root.join(LOCATION_FILE), b"D:/Keen").unwrap();
        assert!(paths.remove_if_unused().unwrap());
        assert!(!paths.database.exists() && !paths.cache.exists() && !paths.library.exists());
        assert!(paths.root.join(LOCATION_FILE).is_file());
        assert!(!paths.remove_if_unused().unwrap());

        // Without the settings, the folder goes too.
        let bare = AppPaths::new(tmp.path().join("bare"));
        bare.ensure().unwrap();
        assert!(bare.remove_if_unused().unwrap());
        assert!(!bare.root.exists());

        // A library stays, and so do files without a database to tell.
        let used = AppPaths::new(tmp.path().join("used"));
        used.ensure().unwrap();
        let db = crate::db::Db::open(&used.database).unwrap();
        db.conn()
            .execute(
                "INSERT INTO installs (id, game_id, label, source, path, added_at)
                 VALUES ('keen4-1', 'keen4', 'Keen 4', 'folder', 'library/keen4-1', 0)",
                [],
            )
            .unwrap();
        drop(db);
        assert!(!used.remove_if_unused().unwrap());
        assert!(used.database.is_file() && used.library.is_dir());
        let loose = AppPaths::new(tmp.path().join("loose"));
        loose.ensure().unwrap();
        std::fs::write(loose.mods.join("readme.txt"), b"").unwrap();
        assert!(!loose.remove_if_unused().unwrap());
        assert!(loose.mods.join("readme.txt").is_file());
    }
}
