// Per-device UI preferences. Kept in localStorage for now; they move to the
// settings table once a settings screen needs to share them with the backend.

import { commands, type LevelStart } from "./bindings";
import { librarySorts, type LibrarySort } from "./library/sort";

export type Theme = "dark" | "light" | "system";
export type Language = "en" | "de";

const THEME_KEY = "bloogbase.theme";
const LANGUAGE_KEY = "bloogbase.language";

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string | null) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    // Not fatal: the preference just won't survive a restart.
  }
}

export function getTheme(): Theme {
  const value = read(THEME_KEY);
  return value === "light" || value === "system" ? value : "dark";
}

export function setTheme(theme: Theme) {
  write(THEME_KEY, theme);
  applyTheme();
}

const lightQuery = window.matchMedia?.("(prefers-color-scheme: light)");

/**
 * Sets `data-theme` on <html> from the stored preference and the OS setting,
 * and colours the window's title bar to match.
 */
export function applyTheme() {
  const theme = getTheme();
  const light = theme === "light" || (theme === "system" && !!lightQuery?.matches);
  document.documentElement.dataset.theme = light ? "light" : "dark";
  // Only the look of the title bar; outside the app (tests) there is none.
  commands.setTitleBarTheme(light).catch(() => {});
}

lightQuery?.addEventListener("change", applyTheme);

export function getLanguage(): Language {
  const stored = read(LANGUAGE_KEY);
  if (stored === "en" || stored === "de") return stored;
  return navigator.language.toLowerCase().startsWith("de") ? "de" : "en";
}

export function setLanguage(language: Language) {
  write(LANGUAGE_KEY, language);
}

const LIBRARY_SORT_KEY = "bloogbase.librarySort";

export function getLibrarySort(): LibrarySort {
  const value = read(LIBRARY_SORT_KEY);
  return librarySorts.find((s) => s === value) ?? "recent";
}

export function setLibrarySort(sort: LibrarySort) {
  write(LIBRARY_SORT_KEY, sort);
}

const COLLAPSED_GROUPS_KEY = "bloogbase.collapsedGroups";

/** The library's groups folded away, by their key (a game id, "games", …). */
export function getCollapsedGroups(): Set<string> {
  try {
    const value: unknown = JSON.parse(read(COLLAPSED_GROUPS_KEY) ?? "[]");
    return new Set(Array.isArray(value) ? value.filter((v) => typeof v === "string") : []);
  } catch {
    return new Set();
  }
}

export function setCollapsedGroups(keys: Set<string>) {
  write(COLLAPSED_GROUPS_KEY, keys.size > 0 ? JSON.stringify([...keys]) : null);
}

const SEEN_TRIVIA_KEY = "bloogbase.seenTrivia";

/** The library fun facts this device has shown already. */
export function getSeenTrivia(): string[] {
  try {
    const value: unknown = JSON.parse(read(SEEN_TRIVIA_KEY) ?? "[]");
    return Array.isArray(value) ? value.filter((v) => typeof v === "string") : [];
  } catch {
    return [];
  }
}

export function setSeenTrivia(facts: string[]) {
  write(SEEN_TRIVIA_KEY, JSON.stringify(facts));
}

const SHOW_TRIVIA_KEY = "bloogbase.showTrivia";

/** Whether the library shows a fun fact. On unless turned off. */
export function getShowTrivia(): boolean {
  return read(SHOW_TRIVIA_KEY) !== "false";
}

export function setShowTrivia(show: boolean) {
  write(SHOW_TRIVIA_KEY, show ? null : "false");
}

const DISCOVER_HINT_KEY = "bloogbase.discoverHint";

/**
 * Whether the library points to Discover: set when setup finishes, whose few
 * suggested mods looked like all there are; cleared by the first visit there.
 */
export function getDiscoverHint(): boolean {
  return read(DISCOVER_HINT_KEY) === "true";
}

export function setDiscoverHint(show: boolean) {
  write(DISCOVER_HINT_KEY, show ? "true" : null);
}

const LAST_VERSION_KEY = "bloogbase.lastVersion";

/** The BloogBase version whose changes this device has shown; null before the first start. */
export function getLastVersion(): string | null {
  return read(LAST_VERSION_KEY);
}

export function setLastVersion(version: string) {
  write(LAST_VERSION_KEY, version);
}

const CONTROLS_SHOWN_KEY = "bloogbase.controlsShown";
const CONTROLLER_CONTROLS_SHOWN_KEY = "bloogbase.controllerControlsShown";

/** Where the first start's sheet of a view was shown: for the keyboard, or for a controller. */
const shownKey = (view: "keyboard" | "controller") =>
  view === "keyboard" ? CONTROLS_SHOWN_KEY : CONTROLLER_CONTROLS_SHOWN_KEY;

/**
 * The game series (engines) whose controls the first start has shown and
 * needn't again: the keys, or with a controller connected, its layout.
 */
export function getControlsShown(view: "keyboard" | "controller" = "keyboard"): string[] {
  try {
    const value: unknown = JSON.parse(read(shownKey(view)) ?? "[]");
    return Array.isArray(value) ? value.filter((v) => typeof v === "string") : [];
  } catch {
    return [];
  }
}

export function setControlsShown(engine: string, view: "keyboard" | "controller" = "keyboard") {
  const shown = getControlsShown(view);
  if (!shown.includes(engine)) write(shownKey(view), JSON.stringify([...shown, engine]));
}

const NEW_LEVELS_SHOWN_KEY = "bloogbase.newLevelsShown";

/** The level packs (mod ids) whose "Only the new levels" dialog needn't show again. */
export function getNewLevelsShown(): string[] {
  try {
    const value: unknown = JSON.parse(read(NEW_LEVELS_SHOWN_KEY) ?? "[]");
    return Array.isArray(value) ? value.filter((v) => typeof v === "string") : [];
  } catch {
    return [];
  }
}

export function setNewLevelsShown(modId: string) {
  const shown = getNewLevelsShown();
  if (!shown.includes(modId)) write(NEW_LEVELS_SHOWN_KEY, JSON.stringify([...shown, modId]));
}

const LAST_LEVELS_KEY = "bloogbase.lastLevels";

function lastLevels(): Record<string, LevelStart> {
  try {
    const value: unknown = JSON.parse(read(LAST_LEVELS_KEY) ?? "{}");
    return typeof value === "object" && value !== null && !Array.isArray(value)
      ? (value as Record<string, LevelStart>)
      : {};
  } catch {
    return {};
  }
}

/** The new level of a Keen 4-6 level pack (mod id) played last on its own, and how hard. */
export function getLastLevel(modId: string): LevelStart | undefined {
  return lastLevels()[modId];
}

export function setLastLevel(modId: string, start: LevelStart) {
  write(LAST_LEVELS_KEY, JSON.stringify({ ...lastLevels(), [modId]: start }));
}

/**
 * Puts the settings kept here back to their defaults, and shows the dialogs
 * again whose "Don't show this again" was ticked. The language stays, as
 * does what the device only remembers (fun facts seen, the last version,
 * the export folder, the level packs' levels played last).
 */
export function resetPreferences() {
  for (const key of [
    THEME_KEY,
    SHOW_TRIVIA_KEY,
    LIBRARY_SORT_KEY,
    COLLAPSED_GROUPS_KEY,
    CONTROLS_SHOWN_KEY,
    CONTROLLER_CONTROLS_SHOWN_KEY,
    NEW_LEVELS_SHOWN_KEY,
  ]) {
    write(key, null);
  }
  applyTheme();
}

const EXPORT_FOLDER_KEY = "bloogbase.exportFolder";

/** The folder the last export went into, which the next one offers. */
export function getExportFolder(): string | null {
  return read(EXPORT_FOLDER_KEY);
}

export function setExportFolder(folder: string) {
  write(EXPORT_FOLDER_KEY, folder);
}
