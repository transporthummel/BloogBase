import { useMutation } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOutput } from "lucide-react";
import { useTranslation } from "react-i18next";
import { commands, type LevelInfo, type Profile } from "../bindings";
import { useGames } from "../catalog";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { useMods } from "../library/queries";
import { variantName } from "../profile/variants";
import { useWorlds, worldName } from "../profile/worlds";
import { Button } from "../ui/Button";
import { Notice } from "../ui/Notice";

/**
 * "Export level pictures…": every level in original size, into a folder
 * named after the game or mod in the one the player picks. The button and
 * what came of it, to be placed apart.
 */
export function useExportLevels(
  profile: Profile,
  levels: LevelInfo[],
  title: (level: LevelInfo) => string,
) {
  const { t } = useTranslation();
  const name = useFolderName(profile);
  const run = useMutation({
    mutationFn: async (folder: string) => {
      const dest = await open({ directory: true, title: t("export.choose") });
      if (!dest) return null;
      const names = levels.map((l) => ({
        number: l.number,
        // As the player numbers them, not "Not a level to play".
        name: l.name ?? (l.kind === "scene" ? t("inside.level", { number: l.number }) : title(l)),
      }));
      const variant = profile.activeVariant?.id ?? null;
      return unwrap(commands.exportLevelPictures(profile.id, variant, names, dest, folder));
    },
  });
  const done = run.data;

  const button = (
    <Button
      variant="secondary"
      disabled={name === null || run.isPending}
      onClick={() => name !== null && run.mutate(name)}
    >
      <FolderOutput className="size-4" aria-hidden />
      {t(run.isPending ? "export.exporting" : "inside.exportLevels")}
    </Button>
  );
  const result = (
    <>
      {done && (
        <Notice>
          {t("inside.exported", { count: done.files })}{" "}
          <span className="break-all select-text">{done.folder}</span>
          {done.missing > 0 && (
            <span className="block">{t("inside.exportMissing", { count: done.missing })}</span>
          )}
        </Notice>
      )}
      {run.error && <Notice tone="error">{errorMessage(t, run.error)}</Notice>}
    </>
  );
  return { button, result };
}

/**
 * The game's or mod's name with what tells its levels from others' in
 * brackets: version, variant and the seed of the world played. `null` until
 * that is known.
 */
function useFolderName(profile: Profile): string | null {
  const { t, i18n } = useTranslation();
  const isMod = profile.modId !== null;
  const games = useGames();
  const mods = useMods({ enabled: isMod });
  const worlds = useWorlds(profile);
  if ((isMod ? mods : games).isPending || (profile.worlds && worlds.isPending)) return null;

  const mod = mods.data?.find((m) => m.id === profile.modId);
  const game = games.data?.find((g) => g.id === profile.gameId);
  const version = isMod
    ? mod?.version && (/^\d/.test(mod.version) ? `v${mod.version}` : mod.version)
    : (game?.versions.find((v) => v.id === profile.versionId)?.label ??
      t("library.unknownVersion"));
  const world = worlds.data?.worlds.find((w) => w.id === worlds.data?.active);
  const details = [
    version,
    profile.activeVariant && variantName(profile.activeVariant, i18n.language),
    // The seed even where the player gave the world a name.
    world && worldName(t, world.seed === null ? world : { ...world, name: null }),
  ].filter(Boolean);
  return details.length > 0 ? `${profile.label} (${details.join(", ")})` : profile.label;
}
