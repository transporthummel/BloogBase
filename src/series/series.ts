import {
  type Game,
  type IndexMod,
  type IndexSeries,
  type Profile,
  type SeriesPart,
} from "../bindings";
import { gameTitle } from "../catalog";
import { useSeries } from "../discover/queries";
import { byVersion, currentGameVersion } from "../library/gameVersions";

/** Where a mod or game stands in its series. */
export type SeriesPlace = {
  series: IndexSeries;
  part: SeriesPart;
  /** The episode's number, or "bonus" for a level pack or extra. */
  number: string | "bonus";
  /** Its position among all parts: episodes first, then bonus parts. */
  index: number;
  prev?: SeriesPart;
  next?: SeriesPart;
};

/** What a part is: `{ indexId }` for an index entry, `{ gameId }` for a game. */
export type SeriesKey = { indexId: string } | { gameId: string };

const keyOf = (k: SeriesKey) => ("indexId" in k ? `mod:${k.indexId}` : `game:${k.gameId}`);

/** The parts of a series in order: episodes, then bonus parts. */
export function seriesParts(series: IndexSeries): SeriesPart[] {
  return [...series.episodes, ...(series.bonus ?? [])];
}

/** Every part of every series by what it is; built once, looked up per card. */
export function seriesPlaces(all: IndexSeries[]): Map<string, SeriesPlace> {
  const out = new Map<string, SeriesPlace>();
  for (const series of all) {
    const parts = seriesParts(series);
    parts.forEach((part, index) => {
      const key = part.mod
        ? keyOf({ indexId: part.mod })
        : part.game
          ? keyOf({ gameId: part.game })
          : null;
      if (!key || out.has(key)) return;
      out.set(key, {
        series,
        part,
        number: index < series.episodes.length ? (part.number ?? String(index + 1)) : "bonus",
        index,
        prev: parts[index - 1],
        next: parts[index + 1],
      });
    });
  }
  return out;
}

export function seriesOf(places: Map<string, SeriesPlace>, key: SeriesKey) {
  return places.get(keyOf(key));
}

const built = new WeakMap<IndexSeries[], Map<string, SeriesPlace>>();
const none = new Map<string, SeriesPlace>();

/** The places of all parts, one map for every card until the series change. */
export function useSeriesPlaces(): Map<string, SeriesPlace> {
  const { data } = useSeries();
  if (!data) return none;
  let places = built.get(data);
  if (!places) {
    places = seriesPlaces(data);
    built.set(data, places);
  }
  return places;
}

/**
 * The place of a play profile: a mod's through its index entry (`indexMods`
 * ties the installed mod to it), a game's by its id.
 */
export function profileKey(
  profile: { modId: string | null; gameId: string },
  indexMods: IndexMod[] | undefined,
): SeriesKey | null {
  if (profile.modId === null) return { gameId: profile.gameId };
  const entry = indexMods?.find((m) => m.modId === profile.modId)?.entry.id;
  return entry ? { indexId: entry } : null;
}

/** The part's own title, else the name it has. */
export function episodeTitle(part: SeriesPart, fallbackName: string): string {
  return part.title ?? fallbackName;
}

export function seriesName(series: IndexSeries, lang: string): string {
  return series.translations?.[lang]?.name ?? series.name;
}

export function seriesDescription(series: IndexSeries, lang: string): string | null {
  return series.translations?.[lang]?.description ?? series.description ?? null;
}

/** The series' names in English and `lang`, lower case, for searches. */
export function seriesSearchText(place: SeriesPlace | undefined, lang: string): string[] {
  if (!place) return [];
  return [place.series.name, seriesName(place.series, lang)].map((s) => s.toLowerCase());
}

/**
 * `items` in their order, except that the parts of a series stand together
 * where its first one is, in the series' order: a search finds them all.
 */
export function keepSeriesTogether<T>(
  items: T[],
  placeOf: (item: T) => SeriesPlace | undefined,
): T[] {
  const bySeries = new Map<string, T[]>();
  for (const item of items) {
    const id = placeOf(item)?.series.id;
    if (id !== undefined) bySeries.set(id, [...(bySeries.get(id) ?? []), item]);
  }
  const out: T[] = [];
  for (const item of items) {
    const id = placeOf(item)?.series.id;
    if (id === undefined) out.push(item);
    else if (bySeries.has(id)) {
      const parts = bySeries.get(id)!;
      out.push(...parts.sort((a, b) => placeOf(a)!.index - placeOf(b)!.index));
      bySeries.delete(id);
    }
  }
  return out;
}

/** A part as the player has it: what it's called, where it leads, whether it was played. */
export type PartState = {
  /** `mod-<id>` or `game-<id>`, unique in a series; the anchor on its page. */
  key: string;
  part: SeriesPart;
  number: string | "bonus";
  title: string;
  /** The play profile it opens: the mod's, or the game's current version. */
  profileId: string | null;
  played: boolean;
  /** The index entry, for a mod. */
  indexMod?: IndexMod;
};

export function partKey(part: SeriesPart): string {
  return part.mod ? `mod-${part.mod}` : `game-${part.game ?? ""}`;
}

/** Every part of `series` with what the library has of it. */
export function partStates(
  series: IndexSeries,
  indexMods: IndexMod[],
  profiles: Profile[],
  games: Game[] | undefined,
): PartState[] {
  return seriesParts(series).map((part, i) => {
    const number = i < series.episodes.length ? (part.number ?? String(i + 1)) : ("bonus" as const);
    if (part.mod) {
      const indexMod = indexMods.find((m) => m.entry.id === part.mod);
      const profile = indexMod?.modId
        ? profiles.find((p) => p.modId === indexMod.modId)
        : undefined;
      return {
        key: partKey(part),
        part,
        number,
        title: episodeTitle(part, indexMod?.entry.name ?? part.mod),
        profileId: indexMod?.modId ? (profile?.id ?? indexMod.modId) : null,
        played: (profile?.playSeconds ?? 0) > 0,
        indexMod,
      };
    }
    const gameId = part.game ?? "";
    const game = games?.find((g) => g.id === gameId);
    const copies = profiles
      .filter((p) => p.modId === null && p.gameId === gameId)
      .sort(byVersion(game));
    return {
      key: partKey(part),
      part,
      number,
      title: episodeTitle(part, gameTitle(games, gameId)),
      profileId: copies.length > 0 ? currentGameVersion(copies, game).id : null,
      played: copies.some((p) => p.playSeconds > 0),
    };
  });
}

/**
 * The years a series came out in, from its parts' first releases: "1991",
 * or "2006–2012". A game counts from its first full release, not a beta or
 * demo. Null when no part has a date.
 */
export function seriesYears(states: PartState[], games: Game[] | undefined): string | null {
  const years = states.flatMap((s) => {
    const dates = s.indexMod
      ? [s.indexMod.entry.released]
      : (games
          ?.find((g) => g.id === s.part.game)
          ?.versions.filter((v) => (v.kind ?? "release") === "release")
          .map((v) => v.released) ?? []);
    // A part's first release only: a game's later ones (the id Anthology's)
    // don't stretch the series.
    const parsed = dates.flatMap((d) => (d && /^\d{4}/.test(d) ? [Number(d.slice(0, 4))] : []));
    return parsed.length > 0 ? [Math.min(...parsed)] : [];
  });
  if (years.length === 0) return null;
  const first = Math.min(...years);
  const last = Math.max(...years);
  return first === last ? String(first) : `${first}–${last}`;
}

/**
 * The part to go on with, the one Play is green on in the series' page:
 * the part played last ("continue"), else the first episode ("start"), if
 * it's in the library. `lastPlayed` says when a part was played last.
 */
export function leadPart(
  states: PartState[],
  lastPlayed: (state: PartState) => number | null,
): { key: string; lead: "continue" | "start" } | undefined {
  let latest: { key: string; at: number } | undefined;
  for (const s of states) {
    const at = s.profileId === null ? null : lastPlayed(s);
    if (at !== null && (!latest || at > latest.at)) latest = { key: s.key, at };
  }
  if (latest) return { key: latest.key, lead: "continue" };
  const first = states[0];
  return first?.profileId != null && first.number !== "bonus"
    ? { key: first.key, lead: "start" }
    : undefined;
}
