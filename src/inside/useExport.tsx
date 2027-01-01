import { useMutation } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, FolderOutput } from "lucide-react";
import { type ReactNode, useContext } from "react";
import { useTranslation } from "react-i18next";
import { commands, type Profile } from "../bindings";
import { useGames } from "../catalog";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { useMods } from "../library/queries";
import { folderName } from "../profile/saves";
import { variantName } from "../profile/variants";
import { useActiveWorld, useWorlds, worldName } from "../profile/worlds";
import { Button } from "../ui/Button";
import { Notice } from "../ui/Notice";
import { PartShown } from "./part";

/**
 * Exports something of a game or mod into a folder named after it in the one
 * the player picks. Files and folders have English names in every language, so
 * exports of different players match. The button and what came of it, to be
 * placed apart.
 */
export function useExport<T extends { folder: string }>(
  profile: Profile,
  {
    label,
    write,
    done,
    more,
  }: {
    label: string;
    /** Writes it into a new folder `folder` in `dest`. */
    write: (dest: string, folder: string) => Promise<T>;
    /** What to say before the folder's path, and below it. */
    done: (result: T) => string;
    more?: (result: T) => ReactNode;
  },
) {
  const { t } = useTranslation();
  const name = useFolderName(profile);
  const run = useMutation({
    mutationFn: async (folder: string) => {
      const dest = await open({ directory: true, title: t("export.choose") });
      return dest ? write(dest, folder) : null;
    },
  });

  const openFolder = useMutation({
    mutationFn: (path: string) => unwrap(commands.openExportFolder(path)),
  });

  const button = (
    <Button
      variant="secondary"
      disabled={name === null || run.isPending}
      onClick={() => name !== null && run.mutate(name)}
    >
      <FolderOutput className="size-4" aria-hidden />
      {run.isPending ? t("export.exporting") : label}
    </Button>
  );
  const written = run.data;
  const result = (
    <>
      {written && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <Notice>
            {done(written)} <span className="break-all select-text">{written.folder}</span>
            {more?.(written)}
          </Notice>
          <Button variant="secondary" onClick={() => openFolder.mutate(written.folder)}>
            <FolderOpen className="size-4" aria-hidden />
            {t("export.openFolder")}
          </Button>
        </div>
      )}
      {openFolder.error && <Notice tone="error">{errorMessage(t, openFolder.error)}</Notice>}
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
  const { i18n } = useTranslation();
  const t = i18n.getFixedT("en");
  const part = useContext(PartShown);
  const isMod = profile.modId !== null;
  const games = useGames();
  const mods = useMods({ enabled: isMod });
  const worlds = useWorlds(profile);
  const world = useActiveWorld(profile);
  if ((isMod ? mods : games).isPending || (profile.worlds && worlds.isPending)) return null;

  const mod = mods.data?.find((m) => m.id === profile.modId);
  const game = games.data?.find((g) => g.id === profile.gameId);
  const version = isMod
    ? mod?.version && (/^\d/.test(mod.version) ? `v${mod.version}` : mod.version)
    : (game?.versions.find((v) => v.id === profile.versionId)?.label ??
      t("library.unknownVersion"));
  const details = [
    version,
    profile.activeVariant && variantName(profile.activeVariant, "en"),
    part && folderName(profile.saveDirs, part, "en"),
    // The seed even where the player gave the world a name.
    world && worldName(t, world.seed === null ? world : { ...world, name: null }),
  ].filter(Boolean);
  return details.length > 0 ? `${profile.label} (${details.join(", ")})` : profile.label;
}
