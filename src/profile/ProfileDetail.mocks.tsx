// Stand-ins for what the ProfileDetail tests mock, kept apart from the
// fixtures: the mock factories load this file, so it imports nothing of
// the app. Each test file names them in its own `vi.mock` calls.

import { vi } from "vitest";

export const navigate = vi.fn();

export const router = {
  Link: ({
    children,
    "aria-label": label,
    title,
  }: {
    children: React.ReactNode;
    "aria-label"?: string;
    title?: string;
  }) => (
    <a aria-label={label} title={title}>
      {children}
    </a>
  ),
  useNavigate: () => navigate,
  useParams: vi.fn(),
  // The page is the history's second entry.
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { hash: "", pathname: "/profiles/x", state: { __TSR_index: 1 } } }),
  useRouter: () => routerInstance,
};

export const routerInstance = {
  history: { canGoBack: vi.fn(() => true), back: vi.fn() },
};

// CodeMirror needs layout APIs jsdom lacks; a textarea stands in.
export const codeMirror = {
  default: ({
    value,
    onChange,
    readOnly,
    "aria-label": label,
  }: {
    value: string;
    onChange?: (v: string) => void;
    readOnly?: boolean;
    "aria-label"?: string;
  }) => (
    <textarea
      aria-label={label}
      value={value}
      readOnly={readOnly}
      onChange={(e) => onChange?.(e.target.value)}
    />
  ),
};

/** `commands` with a `vi.fn()` for each command the page calls. */
export const bindings = () => {
  const event = { listen: vi.fn(() => Promise.resolve(() => {})) };
  const names = [
    "listGames",
    "listProfiles",
    "launchProfile",
    "runtimeStatus",
    "listSaves",
    "levelNames",
    "saveVersions",
    "deleteSave",
    "listBackups",
    "createBackup",
    "backupSaves",
    "restoreBackup",
    "deleteBackup",
    "exportBackup",
    "importBackup",
    "folderSaves",
    "restoreFolder",
    "configView",
    "saveConfig",
    "resetConfig",
    "listMods",
    "modReadmes",
    "openModFolder",
    "modReport",
    "openGameFolder",
    "openModReadme",
    "gameReadmes",
    "openGameReadme",
    "deleteMod",
    "renameMod",
    "copyCaptures",
    "modInstalls",
    "setModInstall",
    "removeGame",
    "modsAfterRemoval",
    "indexMods",
    "indexSeries",
    "freeGames",
    "listScreenshots",
    "profileCover",
    "deleteScreenshot",
    "listVideos",
    "deleteVideo",
    "videoIndex",
    "openCaptureFolder",
    "oneButtonFiring",
    "profileFiring",
    "listInstalls",
    "profileQuicksave",
    "profileMachine",
    "profileCustomPatches",
    "setCustomPatches",
    "profileNote",
    "setProfileNote",
    "profileWorlds",
    "renameWorld",
    "setWorldFavourite",
    "deleteWorld",
    "activateWorld",
    "listVariants",
    "setVariant",
    "exportPreview",
    "exportProfile",
    "openExportFolder",
    "listJobs",
  ];
  return {
    commands: Object.fromEntries(names.map((n) => [n, vi.fn()])),
    events: { playSessionEnded: event },
  };
};
