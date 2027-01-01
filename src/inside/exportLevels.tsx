import type { TFunction } from "i18next";
import { Map as MapIcon } from "lucide-react";
import { useTranslation } from "react-i18next";
import { commands, type LevelInfo, type Profile } from "../bindings";
import { unwrap } from "../ipc";
import { useShown } from "./part";
import { useExport } from "./useExport";

/** The scenes of Keen 1-3, whose levels have no names of their own. */
const SCENES = { 81: "inside.ending", 90: "inside.titleAndMenus" } as const;

/** Keen 1-3 mods have further scenes from 82 on. */
const sceneTitle = (t: TFunction, n: number) =>
  n in SCENES
    ? t(SCENES[n as keyof typeof SCENES])
    : n > 81 && n < 90
      ? t("inside.otherScene", { number: n - 81 })
      : t("inside.scene");

export const levelTitle = (t: TFunction, l: LevelInfo): string =>
  l.name ??
  (l.kind === "worldMap"
    ? t("inside.worldMap")
    : // The high scores of Keen 4-6 can be played.
      l.kind === "scene" && !l.playable
      ? sceneTitle(t, l.number)
      : t("inside.level", { number: l.number }));

/**
 * "Level pictures…": every level in original size, empty and as it
 * starts.
 */
export function useExportLevels(profile: Profile, levels: LevelInfo[]) {
  const { t, i18n } = useTranslation();
  const variant = useShown(profile);
  return useExport(profile, {
    label: t("inside.exportLevels"),
    icon: <MapIcon className="size-4" />,
    write: (dest, folder) => {
      const names = levels.map((l) => ({
        number: l.number,
        name: levelTitle(i18n.getFixedT("en"), l),
      }));
      return unwrap(commands.exportLevelPictures(profile.id, variant, names, dest, folder));
    },
    done: ({ levels }) => t("inside.exported", { count: levels }),
    more: ({ missing }) =>
      missing > 0 && <span className="block">{t("inside.exportMissing", { count: missing })}</span>,
  });
}
