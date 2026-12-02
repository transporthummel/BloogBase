import type { TFunction } from "i18next";
import { expect, test } from "vitest";
import type { Game, GameVersion, Profile } from "../bindings";
import {
  currentGameVersion,
  gameVersionLabels,
  groupGameVersions,
  versionsInTurn,
} from "./gameVersions";

const version = (id: string, label: string, kind?: GameVersion["kind"]) =>
  ({ id, label, files: {}, shareware: false, kind }) as GameVersion;

const keen4: Game = {
  id: "keen4",
  title: "Commander Keen 4",
  shortTitle: "Keen 4",
  engine: "galaxy",
  executables: [],
  requiredFiles: [],
  dataFiles: [],
  saves: [],
  stateFiles: [],
  versions: [
    version("keen4-v14e", "v1.4 EGA"),
    version("keen4-v10e", "v1.0 EGA"),
    version("keen4-demo", "Special demo", "demo"),
  ],
  preferredVersions: ["keen4-v14e", "keen4-v10e"],
};

const profile = (
  id: string,
  versionId: string | null,
  { addedAt = 1, lastPlayedAt = null as number | null, gameId = "keen4", mod = false } = {},
) => ({ id, gameId, versionId, addedAt, lastPlayedAt, modId: mod ? id : null }) as Profile;

const t = ((key: string, o?: { date?: string }) =>
  key === "gameVersions.unknownAdded"
    ? `Unknown version, added ${o?.date}`
    : key) as unknown as TFunction;

test("versions are grouped by game in catalog order, mods left out", () => {
  const groups = groupGameVersions(
    [
      profile("demo", "keen4-demo"),
      profile("mod", "keen4-v14e", { mod: true }),
      profile("unknown", null),
      profile("v10", "keen4-v10e", { addedAt: 5 }),
      profile("v14", "keen4-v14e", { addedAt: 9 }),
      profile("k1", null, { gameId: "keen1" }),
    ],
    [keen4],
  );
  expect([...groups.keys()]).toEqual(["keen4", "keen1"]);
  expect(groups.get("keen4")!.versions.map((p) => p.id)).toEqual(["v14", "v10", "demo", "unknown"]);
  expect(groups.get("keen1")!.versions.map((p) => p.id)).toEqual(["k1"]);
});

test("the current version is the one played last, else the best fit", () => {
  const v14 = profile("v14", "keen4-v14e");
  const v10 = profile("v10", "keen4-v10e");
  const demo = profile("demo", "keen4-demo");
  // None played: releases before demos, by the preferred versions.
  expect(currentGameVersion([v14, v10, demo], keen4)).toBe(v14);
  expect(currentGameVersion([v10, demo], keen4)).toBe(v10);
  // A demo played beats an unplayed release.
  const played = { ...demo, lastPlayedAt: 100 };
  expect(currentGameVersion([v14, v10, played], keen4)).toBe(played);
  const later = { ...v10, lastPlayedAt: 200 };
  expect(currentGameVersion([v14, later, played], keen4)).toBe(later);
});

test("a group keeps its object while nothing changed", () => {
  const list = [profile("v14", "keen4-v14e"), profile("v10", "keen4-v10e")];
  const first = groupGameVersions(list, [keen4]);
  const again = groupGameVersions([...list], [keen4], first);
  expect(again.get("keen4")).toBe(first.get("keen4"));
  const changed = groupGameVersions([list[0], { ...list[1], lastPlayedAt: 5 }], [keen4], first);
  expect(changed.get("keen4")).not.toBe(first.get("keen4"));
  expect(changed.get("keen4")!.current.id).toBe("v10");
});

test("unknown versions say when they were added once there are several", () => {
  const one = gameVersionLabels([profile("v14", "keen4-v14e"), profile("u", null)], keen4, t, "en");
  expect([...one.values()]).toEqual(["v1.4 EGA", "library.unknownVersion"]);
  const day = Date.UTC(2026, 10, 30, 12) / 1000;
  const several = gameVersionLabels(
    [
      profile("u1", null, { addedAt: day }),
      profile("u2", null, { addedAt: day + 60 }),
      profile("u3", null, { addedAt: day + 86400 }),
    ],
    keen4,
    t,
    "en",
  );
  expect([...several.values()]).toEqual([
    "Unknown version, added Nov 30, 2026",
    "Unknown version, added Nov 30, 2026 (2)",
    "Unknown version, added Dec 1, 2026",
  ]);
});

test("versions in turn: the first, the one played last, the recommended one, then the rest", () => {
  const demo = profile("keen4-3", "keen4-demo");
  const v10 = profile("keen4-2", "keen4-v10e", { lastPlayedAt: 5 });
  const v14 = profile("keen4-1", "keen4-v14e");
  const all = [v14, v10, demo];
  const ids = (ps: Profile[]) => ps.map((p) => p.id);
  expect(ids(versionsInTurn(all, keen4, demo, v10))).toEqual(["keen4-3", "keen4-2", "keen4-1"]);
  // None played: the recommended one leads.
  expect(ids(versionsInTurn(all, keen4, demo, v14))).toEqual(["keen4-3", "keen4-1", "keen4-2"]);
  // Each once.
  expect(ids(versionsInTurn(all, keen4, v14, v14))).toEqual(["keen4-1", "keen4-2", "keen4-3"]);
  // Demos and betas after the releases, wherever the catalog has them.
  const demoFirst = { ...keen4, versions: [keen4.versions[2], ...keen4.versions.slice(0, 2)] };
  const older = profile("keen4-4", "keen4-v10e");
  expect(ids(versionsInTurn([demo, v14, older], demoFirst, v14, v14))).toEqual([
    "keen4-1",
    "keen4-4",
    "keen4-3",
  ]);
});
