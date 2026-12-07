//! `BLOOGBASE.txt`, the export's note for a person: what it is, who made
//! it, how to start it in DOSBox and what the folders hold. Always in
//! English, as the export's folder names. Not in the manifest's files, so it
//! never counts as a file of the game or mod.

use super::{
    ARCHIVE, BACKUPS, ExportKind, Item, MANIFEST, Manifest, Origin, SCREENSHOTS, VIDEOS,
    VariantFolder, WORLDS,
};
use crate::catalog::Game;
use crate::recipe::Recipe;

/// The note's file name in the main folder.
pub const INFO: &str = "BLOOGBASE.txt";

/// The DOSBox config's name, which DOSBox reads by itself from the folder it
/// starts in.
pub const DOSBOX_CONF: &str = "dosbox.conf";
/// Its name where the game or mod has a file of that name.
pub const DOSBOX_CONF_BESIDE: &str = "dosbox-bloogbase.conf";

/// BloogBase's website, as the About page links it, in the note's footer.
const WEBSITE: &str = "https://transporthummel.github.io/BloogBase/";

/// Where to get CKPatch, which BloogBase brings along for mods that don't.
const CKPATCH: &str = "https://keenwiki.shikadi.net/wiki/CKPatch";

/// A variant in a folder of its own, with the command its files start with
/// where that differs from the main folder's.
pub(super) struct VariantStart<'a> {
    pub folder: &'a VariantFolder,
    pub command: Option<String>,
}

/// What the note says about an export.
pub(super) struct Info<'a> {
    pub manifest: &'a Manifest,
    pub game: &'a Game,
    /// What the main folder starts with; `None` for a game, or a mod that
    /// starts the episode.
    pub recipe: Option<&'a Recipe>,
    pub items: &'a [Item],
    pub saves: u32,
    pub variants: Vec<VariantStart<'a>>,
}

/// The date of Unix epoch seconds, `YYYY-MM-DD`.
fn date(secs: i64) -> String {
    crate::mods::date_of(u64::try_from(secs).unwrap_or(0) / 86_400)
}

/// "A", "A and B", "A, B and C".
fn names(list: &[String]) -> String {
    match list {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A file at the main folder's root, as spelled there.
pub(super) fn at_root<'a>(items: &'a [Item], name: &str) -> Option<&'a Item> {
    items
        .iter()
        .filter(|i| !i.rel.contains('/'))
        .find(|i| i.rel.eq_ignore_ascii_case(name))
}

/// What the main folder starts with: the recipe's command, else the
/// episode's program, the version's own start program or its executable,
/// as spelled in the folder, else as the catalog has it.
pub(super) fn start_command(
    game: &Game,
    version_id: Option<&str>,
    recipe: Option<&Recipe>,
    items: &[Item],
) -> String {
    if let Some(command) = recipe.and_then(Recipe::command) {
        return command;
    }
    let start = version_id
        .and_then(|id| game.versions.iter().find(|v| v.id == id))
        .and_then(|v| v.start.as_ref());
    let names: Vec<&String> = start.into_iter().chain(&game.executables).collect();
    names
        .iter()
        .find_map(|n| at_root(items, n))
        .map(|i| i.rel.clone())
        .or_else(|| names.first().map(|n| n.to_string()))
        .unwrap_or_default()
}

impl Info<'_> {
    /// A file at the main folder's root, as spelled there.
    fn at_root(&self, name: &str) -> Option<&str> {
        at_root(self.items, name).map(|i| i.rel.as_str())
    }

    fn has(&self, origin: Origin) -> bool {
        self.items.iter().any(|i| i.origin == origin)
    }

    fn has_folder(&self, folder: &str) -> bool {
        let prefix = format!("{folder}/");
        self.items.iter().any(|i| i.rel.starts_with(&prefix))
    }

    fn command(&self) -> String {
        start_command(
            self.game,
            self.manifest.version_id.as_deref(),
            self.recipe,
            self.items,
        )
    }

    /// The game's title, with the version's label.
    fn game_title(&self) -> String {
        let version = self
            .manifest
            .version_id
            .as_deref()
            .and_then(|id| self.game.versions.iter().find(|v| v.id == id));
        match version {
            Some(v) => format!("{} ({})", self.game.title, v.label),
            None => self.game.title.clone(),
        }
    }

    /// What has to come into the folder before it plays.
    fn missing(&self) -> Vec<String> {
        let m = self.manifest;
        let mut out = Vec::new();
        let standalone = m.mod_details.as_ref().is_some_and(|d| d.standalone);
        if m.kind == ExportKind::Mod && !standalone && !self.has(Origin::Game) {
            out.push(format!(
                "The game's own files aren't in this folder. Copy those of {} here \
                 first, without replacing any file that is here already.",
                self.game.title
            ));
        }
        if let Some(base) = &m.base_mod
            && !self.has(Origin::BaseMod)
        {
            out.push(format!(
                "It's played over {}, whose files aren't in this folder. Copy them \
                 here first (after the game's), without replacing any file that is \
                 here already.",
                base.name
            ));
        }
        if let Some(Recipe::Patch { patcher, .. }) = self.recipe
            && self.at_root(patcher).is_none()
        {
            out.push(format!(
                "{patcher} isn't in this folder: BloogBase brings its own CKPatch. \
                 Get CKPatch from {CKPATCH} and put the one for this episode here \
                 as {patcher}."
            ));
        }
        out
    }

    pub fn text(&self) -> String {
        let m = self.manifest;
        let mut s = String::new();
        let mut line = |text: &str| {
            s.push_str(text);
            s.push_str("\r\n");
        };
        line(&m.name);
        match m.kind {
            ExportKind::Mod => line(&format!("A mod for {}", self.game_title())),
            ExportKind::Game => line(&self.game_title()),
        }
        if let Some(d) = &m.mod_details {
            if !d.authors.is_empty() {
                line(&format!("By {}", names(&d.authors)));
            }
            if let Some(v) = &d.version {
                line(&format!("Version {v}"));
            }
            // Web pages only: a manual mod's source is a path on this computer.
            let links = [&d.keenwiki_url, &d.homepage, &d.source_url];
            if let Some(link) = links
                .into_iter()
                .flatten()
                .find(|l| l.starts_with("https://") || l.starts_with("http://"))
            {
                line(link);
            }
        }
        line("");
        let saves = match self.saves {
            1 => "1 saved game".to_string(),
            n => format!("{n} saved games"),
        };
        line(&format!(
            "Exported from BloogBase {} on {} with {saves}.",
            m.app_version,
            date(m.exported_at)
        ));
        line("");

        line("HOW TO PLAY");
        line("");
        if let Some(conf) = &m.dosbox_conf {
            line(&format!(
                "{conf} starts it with the settings it had in BloogBase, in DOSBox Staging and in the original DOSBox."
            ));
            match conf.eq_ignore_ascii_case(DOSBOX_CONF) {
                true => line(
                    "DOSBox reads it by itself when it starts in this folder: run DOSBox from a command prompt here, or from a shortcut that starts in this folder (\"Start in\").",
                ),
                false => line(&format!(
                    "Run DOSBox from a command prompt in this folder with: -conf {conf} (--conf in DOSBox Staging). The {DOSBOX_CONF} here is the {what}'s own.",
                    what = match m.kind {
                        ExportKind::Mod => "mod",
                        ExportKind::Game => "game",
                    }
                )),
            }
            line("");
            line("Without it, make this folder drive C: in DOSBox and start it:");
        } else {
            line("In DOSBox, make this folder drive C: and start it:");
        }
        line("");
        line("    mount c \"<this folder>\"");
        line("    c:");
        line(&format!("    {}", self.command()));
        for note in self.missing() {
            line("");
            line(&note);
        }
        // The settings without the template's comments; none, none shown.
        let settings: Vec<&str> = m
            .dosbox_override
            .iter()
            .flat_map(|c| c.lines())
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with(['#', ';']))
            .collect();
        if settings.iter().any(|l| !l.trim_start().starts_with('[')) {
            line("");
            line("DOSBox settings changed for it in BloogBase:");
            line("");
            for l in settings {
                line(&format!("    {l}"));
            }
        }
        line("");

        line("WHAT'S IN HERE");
        line("");
        let what = match m.kind {
            ExportKind::Mod => "mod",
            ExportKind::Game => "game",
        };
        let last = match (self.variants.is_empty(), m.world.is_some()) {
            (false, _) => " of the variant played last",
            (true, true) => " of the world played last",
            (true, false) => "",
        };
        line(&format!(
            "This folder holds the {what}'s files as DOS sees them, with the saved games{last}, settings and high scores."
        ));
        if !self.variants.is_empty() {
            line("");
            line(&format!(
                "{}/: the other variants, each in a folder with its saved games.",
                super::VARIANTS
            ));
            for v in &self.variants {
                let what = match (v.folder.own_files, &v.command) {
                    (false, _) => "its saved games; it plays with the files here".to_string(),
                    (true, Some(c)) => format!("its own files, started with: {c}"),
                    (true, None) => "its own files, started the same way".to_string(),
                };
                line(&format!("    {}: {what}", v.folder.folder));
            }
        }
        if m.worlds.iter().any(|w| w.folder.is_some()) {
            line("");
            line(&format!(
                "{WORLDS}/: the other worlds, each with its levels and saved games. To play one, copy its files over those here."
            ));
        }
        if self.has_folder(SCREENSHOTS) || self.has_folder(VIDEOS) {
            line("");
            line(&format!(
                "{SCREENSHOTS}/, {VIDEOS}/: what was recorded while playing."
            ));
        }
        if let Some(f) = self.items.iter().find(|i| i.origin == Origin::Archive) {
            let folder = f.rel.split_once('/').map_or(ARCHIVE, |(d, _)| d);
            line("");
            line(&format!(
                "{folder}/: the mod as it was downloaded, before BloogBase installed it."
            ));
        }
        if !m.backups.is_empty() {
            line("");
            line(&format!(
                "{BACKUPS}/: earlier saved games as ZIP files, named by date."
            ));
        }
        line("");
        line(&format!(
            "{MANIFEST}: what BloogBase needs to bring all of this back. Add this folder to BloogBase, or drop it on its window, to import it again."
        ));
        line("");
        line("--");
        line("BloogBase by transporthummel");
        line(WEBSITE);
        s
    }
}
