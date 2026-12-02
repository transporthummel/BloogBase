import type { TFunction } from "i18next";
import { useState } from "react";
import type { Game, Profile } from "../bindings";
import { bestFit } from "../catalog";
import { formatDate } from "../format";
import { versionIndex } from "./sort";

/**
 * The copies of one game, shown as its versions: one card in the library,
 * a page each. Not to be mixed up with a save's earlier versions.
 */
export type GameVersions = {
  /** The one played last, else the one a mod would go on. */
  current: Profile;
  /** All of them, in the catalog's version order, then as they were added. */
  versions: Profile[];
};

/** Copies of one game: by {@link versionIndex}, then as they were added. */
export function byVersion(game: Game | undefined) {
  return (a: Profile, b: Profile) =>
    versionIndex(game, a) - versionIndex(game, b) ||
    a.addedAt - b.addedAt ||
    a.id.localeCompare(b.id);
}

/**
 * The version Play starts: the one started last, else the one a mod would
 * go on (`bestFit`: releases first, demos and betas last). `versions` in
 * their order, which breaks ties.
 */
export function currentGameVersion(versions: Profile[], game: Game | undefined): Profile {
  let latest: Profile | undefined;
  for (const p of versions)
    if (p.lastPlayedAt !== null && (!latest || p.lastPlayedAt > (latest.lastPlayedAt ?? 0)))
      latest = p;
  return latest ?? bestFit(game, versions) ?? versions[0];
}

/**
 * The version the catalog ranks first (`bestFit`, the one mods go on), only
 * a version it knows: it can't rank unknown ones.
 */
export function recommendedVersion(
  versions: Profile[],
  game: Game | undefined,
): Profile | undefined {
  const best = bestFit(game, versions);
  return game?.versions.some((v) => v.id === best?.versionId) ? best : undefined;
}

/**
 * `versions` (in their order) as the Versions tab and the arrow beside Play
 * list them: `first`, the one played last, the recommended one, then the
 * rest, releases before demos and betas.
 */
export function versionsInTurn(
  versions: Profile[],
  game: Game | undefined,
  first: Profile,
  current: Profile,
): Profile[] {
  const lead = [first, current.lastPlayedAt !== null ? current : undefined]
    .concat(recommendedVersion(versions, game))
    .filter((p): p is Profile => p !== undefined);
  const ids = new Set(lead.map((p) => p.id));
  const rest = versions.filter((p) => !ids.has(p.id));
  return [
    ...new Set(lead),
    ...rest.filter((p) => !isPrerelease(game, p)),
    ...rest.filter((p) => isPrerelease(game, p)),
  ];
}

/** Whether a version is a demo or beta rather than a release. */
export function isPrerelease(game: Game | undefined, p: Profile): boolean {
  return (game?.versions.find((v) => v.id === p.versionId)?.kind ?? "release") !== "release";
}

/**
 * The games' play profiles by game id, each with its versions. `previous`,
 * the last result, keeps a game's object while its versions didn't change,
 * so the library's cards stay memoized.
 */
export function groupGameVersions(
  profiles: Profile[],
  games: Game[] | undefined,
  previous?: Map<string, GameVersions>,
): Map<string, GameVersions> {
  const byGame = new Map<string, Profile[]>();
  for (const p of profiles) {
    if (p.modId !== null) continue;
    const list = byGame.get(p.gameId);
    if (list) list.push(p);
    else byGame.set(p.gameId, [p]);
  }
  const out = new Map<string, GameVersions>();
  for (const [gameId, list] of byGame) {
    const game = games?.find((g) => g.id === gameId);
    const versions = list.sort(byVersion(game));
    const current = currentGameVersion(versions, game);
    const old = previous?.get(gameId);
    const same =
      old?.current === current &&
      old.versions.length === versions.length &&
      old.versions.every((p, i) => p === versions[i]);
    out.set(gameId, same ? old : { current, versions });
  }
  return out;
}

/**
 * {@link groupGameVersions}, again only when the list changes, keeping the
 * groups of the games that didn't.
 */
export function useGameVersions(
  profiles: Profile[] | undefined,
  games: Game[] | undefined,
): Map<string, GameVersions> {
  const [last, setLast] = useState<{
    profiles: Profile[] | undefined;
    games: Game[] | undefined;
    groups: Map<string, GameVersions>;
  }>(() => ({ profiles, games, groups: groupGameVersions(profiles ?? [], games) }));
  if (last.profiles === profiles && last.games === games) return last.groups;
  // Worked out during render, as React suggests for what follows from props.
  const groups = groupGameVersions(profiles ?? [], games, last.groups);
  setLast({ profiles, games, groups });
  return groups;
}

/**
 * What each version is called, by profile id: its catalog label. Unknown
 * versions are "Unknown version"; with more than one, each says when it
 * was added, and a number tells apart any that still share a name.
 */
export function gameVersionLabels(
  versions: Profile[],
  game: Game | undefined,
  t: TFunction,
  language: string,
): Map<string, string> {
  const unknown = versions.filter((p) => !game?.versions.some((v) => v.id === p.versionId)).length;
  const names = versions.map((p) => {
    const label = game?.versions.find((v) => v.id === p.versionId)?.label;
    if (label) return label;
    return unknown > 1
      ? t("gameVersions.unknownAdded", { date: formatDate(language, p.addedAt) })
      : t("library.unknownVersion");
  });
  const out = new Map<string, string>();
  versions.forEach((p, i) => {
    const name = names[i];
    const same = names.filter((n) => n === name).length;
    const nth = names.slice(0, i).filter((n) => n === name).length + 1;
    out.set(p.id, same > 1 && nth > 1 ? `${name} (${nth})` : name);
  });
  return out;
}
