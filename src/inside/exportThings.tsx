import type { TFunction } from "i18next";
import { Ghost } from "lucide-react";
import { useTranslation } from "react-i18next";
import { commands, type Profile, type Thing, type Things } from "../bindings";
import { unwrap } from "../ipc";
import { useShown } from "./part";
import { useExport } from "./useExport";

/** Its name; those of the creatures are the same in every language. */
export function thingName(t: TFunction, thing: Thing) {
  if (/^points\d/.test(thing.id))
    return t("inside.things.points", { points: thing.points ?? Number(thing.id.slice(6)) });
  if (!/^[a-z]/.test(thing.id)) return thing.id;
  const name = t(`inside.things.${thing.id}`);
  return thing.points ? `${name} (${t("inside.things.points", { points: thing.points })})` : name;
}

/**
 * "Characters and items…": the picture of each that has one, in
 * original size.
 */
export function useExportThings(profile: Profile, things?: Things) {
  const { t, i18n } = useTranslation();
  const variant = useShown(profile);
  const english = i18n.getFixedT("en");
  const named = (list: Thing[], folder: string) =>
    list
      .filter((thing) => thing.image)
      .map((thing) => ({
        id: thing.id,
        look: thing.look,
        // What the list says of the drops is a sentence, not a name.
        name: thing.id === "drop" ? "100 for an extra life" : thingName(english, thing),
        folder,
      }));
  const files = [
    ...named(things?.enemies ?? [], english("inside.enemies")),
    ...named(things?.items ?? [], english("inside.items")),
  ];
  const run = useExport(profile, {
    label: t("inside.exportThings"),
    icon: <Ghost className="size-4" />,
    write: (dest, folder) => {
      // Not the name of the folder the level pictures go into.
      const own = `${folder} - Characters and items`;
      return unwrap(commands.exportThings(profile.id, variant, files, dest, own));
    },
    done: ({ files }) => t("inside.exportedThings", { count: files }),
  });
  return { ...run, item: files.length > 0 ? run.item : null };
}
