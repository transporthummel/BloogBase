import type { Game, IndexSeries, Profile } from "../bindings";
import type { SeriesPlace } from "../series/series";

export const librarySorts = ["recent", "name", "added", "game", "type", "series"] as const;
export type LibrarySort = (typeof librarySorts)[number];

/** The heading of source mods when grouped by game: they need none. */
export const STANDALONE = "standalone";

/** The heading of games and mods in no series when grouped by series. */
export const NO_SERIES = "noSeries";

/**
 * Copies of one game keep the catalog's version order (unknown versions
 * last), then the order they were added, not the order they were played in.
 * Here and not in gameVersions.ts: preferences.ts imports this file, which
 * mustn't bring the catalog's queries along.
 */
export function versionIndex(game: Game | undefined, p: Pick<Profile, "versionId">): number {
  const versions = game?.versions ?? [];
  const i = versions.findIndex((v) => v.id === p.versionId);
  return i === -1 ? versions.length : i;
}

/** Profiles under one heading; `key` is a game id or {@link STANDALONE},
 * "games" or "mods", `series:<id>` (with its `series`) or {@link NO_SERIES},
 * or "all". */
export type Group = { key: string; profiles: Profile[]; series?: IndexSeries };

/**
 * The library in the chosen order. `profiles` come most recently played
 * first; grouped sorts keep base games before mods and the catalog's game
 * order. `placeOf` gives a profile's place in a series, for grouping by series;
 * `addedOf` when it counts as added (a game's newest version).
 */
export function arrange(
  profiles: Profile[],
  sort: LibrarySort,
  games: Game[],
  language: string,
  placeOf: (p: Profile) => SeriesPlace | undefined = () => undefined,
  addedOf: (p: Profile) => number = (p) => p.addedAt,
): Group[] {
  const collator = new Intl.Collator(language, { numeric: true, sensitivity: "base" });
  // Copies of one game share a name: they keep their version order.
  const versionOf = (p: Profile) =>
    versionIndex(
      games.find((g) => g.id === p.gameId),
      p,
    );
  const byName = (a: Profile, b: Profile) =>
    collator.compare(a.label, b.label) ||
    versionOf(a) - versionOf(b) ||
    a.addedAt - b.addedAt ||
    a.id.localeCompare(b.id);
  // Source mods after all games.
  const gameIndex = (p: Profile) => {
    if (p.sourceMod) return games.length + 1;
    const i = games.findIndex((g) => g.id === p.gameId);
    return i === -1 ? games.length : i;
  };
  // Base games in catalog order, then mods by name.
  const gamesFirst = (a: Profile, b: Profile) =>
    Number(a.modId !== null) - Number(b.modId !== null) ||
    (a.modId === null ? gameIndex(a) - gameIndex(b) : 0) ||
    byName(a, b);

  switch (sort) {
    case "recent":
      return [{ key: "all", profiles }];
    case "name":
      return [{ key: "all", profiles: [...profiles].sort(byName) }];
    case "added":
      return [
        {
          key: "all",
          profiles: [...profiles].sort((a, b) => addedOf(b) - addedOf(a) || byName(a, b)),
        },
      ];
    case "game": {
      const sorted = [...profiles].sort((a, b) => gameIndex(a) - gameIndex(b) || gamesFirst(a, b));
      const groups: Group[] = [];
      for (const p of sorted) {
        const last = groups[groups.length - 1];
        const key = p.sourceMod ? STANDALONE : p.gameId;
        if (last?.key === key) last.profiles.push(p);
        else groups.push({ key, profiles: [p] });
      }
      return groups;
    }
    case "type": {
      const sorted = [...profiles].sort(gamesFirst);
      return [
        { key: "games", profiles: sorted.filter((p) => p.modId === null) },
        { key: "mods", profiles: sorted.filter((p) => p.modId !== null && !p.levelPack) },
        { key: "levelpacks", profiles: sorted.filter((p) => p.levelPack) },
      ].filter((g) => g.profiles.length > 0);
    }
    case "series": {
      const bySeries = new Map<string, { series: IndexSeries; items: [number, Profile][] }>();
      const rest: Profile[] = [];
      for (const p of profiles) {
        const place = placeOf(p);
        if (!place) {
          rest.push(p);
          continue;
        }
        const entry = bySeries.get(place.series.id) ?? { series: place.series, items: [] };
        entry.items.push([place.index, p]);
        bySeries.set(place.series.id, entry);
      }
      // The games' series first, in the catalog's order of their first game;
      // then the mods' series by name.
      // As `seriesName`; series.ts isn't imported here, it brings the queries along.
      const name = (series: IndexSeries) => series.translations?.[language]?.name ?? series.name;
      const firstGame = (series: IndexSeries) => {
        const indices = [...series.episodes, ...(series.bonus ?? [])].flatMap((part) => {
          const i = part.game ? games.findIndex((g) => g.id === part.game) : -1;
          return i === -1 ? [] : [i];
        });
        return indices.length > 0 ? Math.min(...indices) : games.length;
      };
      const groups: Group[] = [...bySeries.values()]
        .sort(
          (a, b) =>
            firstGame(a.series) - firstGame(b.series) ||
            collator.compare(name(a.series), name(b.series)) ||
            a.series.id.localeCompare(b.series.id),
        )
        .map(({ series, items }) => ({
          key: `series:${series.id}`,
          series,
          // In the series' order: episodes, then bonus parts; copies of a game together.
          profiles: items.sort(([a, pa], [b, pb]) => a - b || byName(pa, pb)).map(([, p]) => p),
        }));
      if (rest.length > 0) groups.push({ key: NO_SERIES, profiles: rest.sort(gamesFirst) });
      return groups;
    }
  }
}
