import { Map as MapIcon } from "lucide-react";
import { useTranslation } from "react-i18next";
import { commands, type LevelInfo, type Profile } from "../bindings";
import { unwrap } from "../ipc";
import { levelTitle } from "./levelTitle";
import { useShown } from "./part";
import { useExport } from "./useExport";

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
