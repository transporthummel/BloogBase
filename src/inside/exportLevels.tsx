import { useTranslation } from "react-i18next";
import { commands, type LevelInfo, type Profile } from "../bindings";
import { unwrap } from "../ipc";
import { useExport } from "./useExport";

/**
 * "Export level pictures…": every level in original size, empty and as it
 * starts.
 */
export function useExportLevels(
  profile: Profile,
  levels: LevelInfo[],
  title: (level: LevelInfo) => string,
) {
  const { t } = useTranslation();
  return useExport(profile, {
    label: t("inside.exportLevels"),
    write: (dest, folder) => {
      const names = levels.map((l) => ({
        number: l.number,
        name: title(l),
      }));
      const variant = profile.activeVariant?.id ?? null;
      return unwrap(commands.exportLevelPictures(profile.id, variant, names, dest, folder));
    },
    done: ({ levels }) => t("inside.exported", { count: levels }),
    more: ({ missing }) =>
      missing > 0 && <span className="block">{t("inside.exportMissing", { count: missing })}</span>,
  });
}
