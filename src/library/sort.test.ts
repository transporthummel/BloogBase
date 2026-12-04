import { expect, test } from "vitest";
import type { Game, Profile } from "../bindings";
import { seriesPlaces } from "../series/series";
import { galaxy, toast } from "../test/series";
import { arrange } from "./sort";

const game = (id: string): Game => ({
  id,
  title: id,
  shortTitle: id,
  engine: "galaxy",
  executables: [],
  requiredFiles: [],
  dataFiles: [],
  saves: [],
  stateFiles: [],
  versions: [],
});
const games = ["keen1", "keen4", "kdreams"].map(game);

const profile = (id: string, gameId: string, label: string, addedAt: number, mod = false) =>
  ({ id, gameId, label, addedAt, modId: mod ? id : null }) as Profile;

// Most recently played first, as the backend lists them.
const profiles = [
  profile("aurora", "keen4", "Aurora Bliss", 30, true),
  profile("kdreams-1", "kdreams", "Keen Dreams", 10),
  profile("keen4-1", "keen4", "Keen 4", 20),
  profile("fire", "keen1", "fireblaze", 40, true),
  profile("keen1-1", "keen1", "Keen 1", 5),
  profile("keen10", "keen4", "Keen 10", 1, true),
];

const ids = (sort: Parameters<typeof arrange>[1]) =>
  arrange(profiles, sort, games, "en").map((g) => [g.key, g.profiles.map((p) => p.id)]);

test("flat sorts keep one list", () => {
  expect(ids("recent")).toEqual([["all", profiles.map((p) => p.id)]]);
  // Case-insensitive, numbers by value.
  expect(ids("name")).toEqual([
    ["all", ["aurora", "fire", "keen1-1", "keen4-1", "keen10", "kdreams-1"]],
  ]);
  expect(ids("added")).toEqual([
    ["all", ["fire", "aurora", "keen4-1", "kdreams-1", "keen1-1", "keen10"]],
  ]);
});

test("grouped sorts put base games first in catalog order", () => {
  expect(ids("game")).toEqual([
    ["keen1", ["keen1-1", "fire"]],
    ["keen4", ["keen4-1", "aurora", "keen10"]],
    ["kdreams", ["kdreams-1"]],
  ]);
  expect(ids("type")).toEqual([
    ["games", ["keen1-1", "keen4-1", "kdreams-1"]],
    ["mods", ["aurora", "fire", "keen10"]],
  ]);
  expect(arrange([profiles[1]], "type", games, "en").map((g) => g.key)).toEqual(["games"]);
});

test("level packs follow the other mods when grouped by type", () => {
  const pack = { ...profile("lego", "keen1", "Lego Levels", 2, true), levelPack: true };
  expect(
    arrange([...profiles, pack], "type", games, "en").map((g) => [
      g.key,
      g.profiles.map((p) => p.id),
    ]),
  ).toEqual([
    ["games", ["keen1-1", "keen4-1", "kdreams-1"]],
    ["mods", ["aurora", "fire", "keen10"]],
    ["levelpacks", ["lego"]],
  ]);
});

test("copies of one game keep their order whichever was played last", () => {
  const keen4 = {
    ...game("keen4"),
    versions: ["keen4-1.0-ega", "keen4-1.4-ega"].map((id) => ({
      id,
      label: id,
      files: {},
      shareware: true,
    })),
  };
  const copy = (id: string, versionId: string | null, addedAt: number) =>
    ({ ...profile(id, "keen4", "Keen 4", addedAt), versionId }) as Profile;
  const copies = [
    copy("unknown", null, 1),
    copy("v14", "keen4-1.4-ega", 2),
    copy("v10-later", "keen4-1.0-ega", 4),
    copy("v10", "keen4-1.0-ega", 3),
  ];
  const order = (list: Profile[]) =>
    arrange(list, "name", [keen4], "en")[0].profiles.map((p) => p.id);
  expect(order(copies)).toEqual(["v10", "v10-later", "v14", "unknown"]);
  expect(order([...copies].reverse())).toEqual(order(copies));
});

test("standalone mods get their own group after the games", () => {
  const foray = {
    ...profile("foray", "keen4", "Foray", 50, true),
    standalone: true,
    sourceMod: true,
  } as Profile;
  const grouped = arrange([foray, ...profiles], "game", games, "en");
  expect(grouped.map((g) => g.key)).toEqual(["keen1", "keen4", "kdreams", "standalone"]);
  expect(grouped[3].profiles.map((p) => p.id)).toEqual(["foray"]);
});

test("grouping by series follows the series' order and ends with the rest", () => {
  const places = seriesPlaces([toast, { ...galaxy, episodes: [{ game: "keen4" }] }]);
  const placeOf = (p: Profile) =>
    places.get(p.modId === null ? `game:${p.gameId}` : `mod:${p.modId}`);
  const list = [
    profile("desert-pack", "keen4", "A Pack", 1, true),
    profile("brains", "keen4", "Brains", 2, true),
    profile("keys", "keen4", "Keys", 3, true),
    ...profiles,
  ];
  const grouped = arrange(list, "series", games, "de", placeOf);
  expect(grouped.map((g) => [g.key, g.profiles.map((p) => p.id)])).toEqual([
    // A series of games before the mods' series.
    ["series:keen-4-6", ["keen4-1"]],
    ["series:toast", ["keys", "brains", "desert-pack"]],
    ["noSeries", ["keen1-1", "kdreams-1", "aurora", "fire", "keen10"]],
  ]);
  expect(grouped[1].series).toBe(toast);
  // Nothing in a series: one group.
  expect(arrange(profiles, "series", games, "en").map((g) => g.key)).toEqual(["noSeries"]);
});

test("recently added counts what `addedOf` says, such as a game's newest version", () => {
  const newest = new Map([["keen1-1", 50]]);
  const sorted = arrange(
    profiles,
    "added",
    games,
    "en",
    undefined,
    (p) => newest.get(p.id) ?? p.addedAt,
  );
  expect(sorted[0].profiles.map((p) => p.id).slice(0, 2)).toEqual(["keen1-1", "fire"]);
});
