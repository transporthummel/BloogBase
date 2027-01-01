// What the ProfileDetail tests share: a game, its profile, saves and
// backups, a mod, and the page rendered with them.

import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";
import {
  commands,
  type Backup,
  type Game,
  type Mod,
  type Profile,
  type RuntimeStatus,
  type SaveFile,
  type Screenshot,
  type ProfileWorlds,
} from "../bindings";
import { setControlsShown } from "../preferences";
import { ProfileDetail } from "./ProfilePage";

export const keen4: Game = {
  id: "keen4",
  title: "Commander Keen 4: Secret of the Oracle",
  shortTitle: "Keen 4",
  engine: "galaxy",
  executables: ["KEEN4E.EXE"],
  requiredFiles: [],
  dataFiles: [],
  saves: ["SAVEGAM?.CK4"],
  stateFiles: ["CONFIG.CK4"],
  versions: [],
};

export const profile: Profile = {
  id: "keen4-1",
  installId: "keen4-1",
  gameId: "keen4",
  versionId: null,
  modId: null,
  label: keen4.title,
  sessionCount: 1,
  playSeconds: 60,
  lastPlayedAt: 1_700_000_000,
  addedAt: 1_690_000_000,
  saveCount: 2,
  running: false,
  missingGame: null,
  missingVersions: [],
  standalone: false,
  sourceMod: false,
  saveDirs: [],
  playedOver: null,
  gameProfileId: null,
  worlds: false,
  activeWorld: null,
  modStatus: null,
  variantCount: 0,
  activeVariant: null,
  variantChosen: false,
  levelPack: false,
  newLevels: null,
};

export const save = (file: string, slot: number, name: string | null): SaveFile => ({
  file,
  slot,
  modifiedAt: 1_700_000_000,
  size: 100,
  versions: 0,
  details: name
    ? {
        name,
        score: 48100,
        lives: 13,
        ammo: 45,
        levelsDone: 2,
        difficulty: "hard",
        onWorldMap: false,
        level: 3,
        shipParts: null,
      }
    : null,
});

export const backup: Backup = {
  id: 7,
  profileId: "keen4-1",
  label: null,
  reason: "beforeLaunch",
  createdAt: 1_700_000_000,
  files: ["CONFIG.CK4", "SAVEGAM0.CK4"],
  saves: 1,
  settings: 1,
  other: 0,
  auto: true,
  size: 300,
  world: null,
  variant: null,
};

export const ready: RuntimeStatus = {
  active: { id: "x", version: "0.83.0", path: "/x" },
  pinnedVersion: "0.83.0",
  downloadAvailable: true,
};

export const ok = <T,>(data: T) => ({ status: "ok" as const, data });

export function renderDetail(
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } }),
) {
  return render(
    <QueryClientProvider client={client}>
      <ProfileDetail profileId="keen4-1" />
    </QueryClientProvider>,
  );
}

/** The commands every page asks for, answered for `keen4-1`. */
export function stubDetail() {
  vi.mocked(commands.profileQuicksave).mockResolvedValue(ok(null));
  vi.mocked(commands.profileFiring).mockResolvedValue(ok(null));
  vi.clearAllMocks();
  vi.mocked(commands.listGames).mockResolvedValue([keen4]);
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([profile]));
  vi.mocked(commands.runtimeStatus).mockResolvedValue(ok(ready));
  vi.mocked(commands.listSaves).mockResolvedValue(
    ok([save("SAVEGAM0.CK4", 1, "pabba"), save("SAVEGAM5.CK4", 6, null)]),
  );
  vi.mocked(commands.levelNames).mockResolvedValue(
    ok([{ dir: null, number: 3, name: "The Perilous Pit", worldMap: false }]),
  );
  vi.mocked(commands.listBackups).mockResolvedValue(ok([backup]));
  vi.mocked(commands.listMods).mockResolvedValue(ok([]));
  vi.mocked(commands.modReadmes).mockResolvedValue(ok([]));
  vi.mocked(commands.gameReadmes).mockResolvedValue(ok([]));
  vi.mocked(commands.indexSeries).mockResolvedValue([]);
  vi.mocked(commands.indexMods).mockResolvedValue(ok([]));
  vi.mocked(commands.freeGames).mockResolvedValue(ok([]));
  vi.mocked(commands.listScreenshots).mockResolvedValue(ok([]));
  vi.mocked(commands.listVideos).mockResolvedValue(ok([]));
  vi.mocked(commands.profileCover).mockResolvedValue(ok(null));
  vi.mocked(commands.oneButtonFiring).mockResolvedValue(ok(false));
  vi.mocked(commands.profileFiring).mockResolvedValue(ok(null));
  vi.mocked(commands.profileMachine).mockResolvedValue(ok(null));
  vi.mocked(commands.profileCustomPatches).mockResolvedValue(ok(null));
  vi.mocked(commands.profileNote).mockResolvedValue(ok(""));
  vi.mocked(commands.modInstalls).mockResolvedValue(ok([]));
}

export const aurora: Mod = {
  id: "aurora-bliss",
  gameId: "keen4",
  name: "Aurora Bliss",
  authors: ["Dave216", "Ceilick"],
  authorLinks: { Dave216: "https://keenwiki.shikadi.net/wiki/User:Dave216" },
  version: "1.2",
  description: "A colourful journey.",
  released: "2012-05-01",
  recipe: { type: "episode" },
  source: "keenwiki",
  indexId: null,
  extends: null,
  keenwikiUrl: "https://keenwiki.shikadi.net/wiki/Aurora_Bliss",
  homepage: "https://aurora.example/",
  pckf: "https://pckf.com/viewtopic.php?t=1",
  keenmodding: "https://keenmodding.org/viewtopic.php?t=2",
  status: null,
  addedAt: 1_700_000_000,
  profileId: "aurora-bliss",
};

/** Picks one of the actions in the hero's menu. */
export async function pick(action: string) {
  await userEvent.click(await screen.findByRole("button", { name: "Options" }));
  await userEvent.click(screen.getByRole("menuitem", { name: action }));
}

export const shot = (file: string, takenAt: number): Screenshot => ({
  file,
  path: `/data/profiles/keen4-1/capture/${file}`,
  takenAt,
  size: 1000,
});

export const randomiser: ProfileWorlds = {
  definition: {
    new: { type: "batch", file: "RNDKEEN1.BAT" },
    play: { type: "patch", patcher: "CK1PATCH.EXE", patch: "RNDKEEN1.PAT", args: [] },
    files: ["RNDLV*.CK1", "RNDKEEN1.PAT"],
    seed: { arg: "/SEED", max: 65535, read: null },
    options: [
      {
        id: "startpogo",
        arg: "/STARTPOGO",
        type: "flag",
        min: null,
        max: null,
        default: null,
        label: { en: "Start with the pogo stick", de: "Mit Pogo-Stick starten" },
      },
      {
        id: "startammo",
        arg: "/STARTAMMO",
        type: "number",
        min: 0,
        max: 99,
        default: 0,
        label: { en: "Starting ammo", de: "Munition zu Beginn" },
      },
    ],
  },
  worlds: [
    {
      id: 2,
      name: null,
      seed: 4711,
      options: { startpogo: 1, startammo: 15 },
      createdAt: 1_700_000_000,
      lastPlayedAt: 1_700_100_000,
      favourite: false,
      active: true,
      saves: 2,
    },
    {
      id: 1,
      name: "Hard one",
      seed: 12,
      options: { startpogo: 0, startammo: 0 },
      createdAt: 1_690_000_000,
      lastPlayedAt: 1_690_000_000,
      favourite: false,
      active: false,
      saves: 0,
    },
  ],
  active: 2,
  lastOptions: { startpogo: 1, startammo: 15 },
};

export function withWorlds(activeWorld: number | null = 2) {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "rnd", label: "Keen 1 Randomiser", worlds: true, activeWorld }]),
  );
  vi.mocked(commands.profileWorlds).mockResolvedValue(ok(randomiser));
  vi.mocked(commands.launchProfile).mockResolvedValue(ok(null));
  // Straight to the game, without the controls first.
  setControlsShown("galaxy");
}
