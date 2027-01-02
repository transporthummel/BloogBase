import type { TFunction } from "i18next";
import type { LevelInfo } from "../bindings";

/** The scenes of Keen 1-3, whose levels have no names of their own. */
const SCENES = { 81: "inside.ending", 90: "inside.titleAndMenus" } as const;

const knownScene = (t: TFunction, n: number) =>
  n in SCENES ? t(SCENES[n as keyof typeof SCENES]) : null;

/** Keen 1-3 mods have further scenes from 82 on. */
const sceneTitle = (t: TFunction, n: number) =>
  knownScene(t, n) ??
  (n > 81 && n < 90 ? t("inside.otherScene", { number: n - 81 }) : t("inside.scene"));

export const levelTitle = (t: TFunction, l: LevelInfo): string =>
  l.name ??
  (l.kind === "worldMap"
    ? t("inside.worldMap")
    : // The high scores of Keen 4-6 can be played.
      l.kind === "scene" && !l.playable
      ? sceneTitle(t, l.number)
      : t("inside.level", { number: l.number }));

/** What map `number` of Keen 1-3 is, as the song lists of mods count them. */
export const mapTitle = (t: TFunction, number: number): string =>
  number === 80 ? t("inside.worldMap") : (knownScene(t, number) ?? t("inside.level", { number }));
