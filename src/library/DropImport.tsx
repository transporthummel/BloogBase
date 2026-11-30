import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { FolderInput } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ExportSummary, type Install, type Mod, type ModInfo } from "../bindings";
import { AddedDialog, type Outcome } from "./AddedDialog";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { AddModDialog } from "../mods/AddModDialog";
import { ImportExportDialog } from "./ImportExport";
import { onImportPaths } from "./importPaths";
import { installsKey, profilesKey, profilesQuery } from "./queries";

const fileName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

/**
 * Folders and ZIP files dropped on the window, or picked several at once in
 * the add dialog: games are imported, mods go through the usual
 * confirmation, one after the other.
 */
export function DropImport() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [hovering, setHovering] = useState(false);
  const [busy, setBusy] = useState(false);
  const [mods, setMods] = useState<{ path: string; info: ModInfo }[]>([]);
  // Folders BloogBase exported to, each imported after asking.
  const [exports, setExports] = useState<{ path: string; summary: ExportSummary }[]>([]);
  // How many mods were found, for "(2/5)" while confirming them.
  const [queued, setQueued] = useState(0);
  const [outcome, setOutcome] = useState<Outcome | null>(null);

  useEffect(() => {
    async function handle(paths: string[]) {
      setBusy(true);
      const result: Outcome = { games: [], mods: [], failed: [] };
      const found: { path: string; info: ModInfo }[] = [];
      const exported: { path: string; summary: ExportSummary }[] = [];
      for (const path of paths) {
        try {
          const dropped = await unwrap(commands.inspectDropped(path));
          if (dropped.kind === "games") {
            result.games.push(...(await unwrap(commands.importGames(path))));
          } else if (dropped.kind === "mod") {
            found.push({ path, info: dropped.info });
          } else if (dropped.kind === "export") {
            exported.push({ path, summary: dropped.summary });
          } else {
            result.failed.push([fileName(path), t("drop.nothing")]);
          }
        } catch (err) {
          result.failed.push([fileName(path), errorMessage(t, err)]);
        }
      }
      if (result.games.length > 0) {
        queryClient.invalidateQueries({ queryKey: profilesKey });
        queryClient.invalidateQueries({ queryKey: installsKey });
      }
      setBusy(false);
      setMods(found);
      setExports(exported);
      setQueued(found.length);
      setOutcome(result);
    }

    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "enter" || payload.type === "over") setHovering(true);
      else setHovering(false);
      if (payload.type === "drop" && payload.paths.length > 0) handle(payload.paths);
    });
    const unsubscribe = onImportPaths(handle);
    return () => {
      unlisten.then((f) => f());
      unsubscribe();
    };
  }, [t, queryClient]);

  const nextMod = (installed?: Mod, games: Install[] = []) => {
    if (installed) {
      queryClient.invalidateQueries({ queryKey: profilesKey });
      setOutcome((o) => o && { ...o, games: [...o.games, ...games], mods: [...o.mods, installed] });
    }
    setMods((m) => m.slice(1));
  };
  const done = outcome && mods.length === 0 && exports.length === 0;
  const anything =
    outcome && (outcome.games.length || outcome.mods.length || outcome.failed.length);

  async function openSingle({ games, mods }: Outcome) {
    setOutcome(null);
    let profileId: string | undefined = mods[0]?.profileId;
    if (!profileId) {
      const profiles = await queryClient.fetchQuery(profilesQuery).catch(() => []);
      // The game's own play profile, not one of a mod played on it.
      profileId = profiles.find((p) => p.installId === games[0].id && !p.modId)?.id;
    }
    if (profileId) navigate({ to: "/profiles/$profileId", params: { profileId } });
  }

  return (
    <>
      {(hovering || busy) && (
        <div
          role="status"
          className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-6"
        >
          <div className="grid max-w-md justify-items-center gap-3 rounded-xl border-2 border-dashed border-accent bg-surface p-8 text-center shadow-card">
            <FolderInput className="size-10 text-accent" aria-hidden />
            <p className="font-semibold">{busy ? t("drop.working") : t("drop.hint")}</p>
          </div>
        </div>
      )}
      {mods[0] && (
        <AddModDialog
          key={mods[0].path}
          dropped={mods[0]}
          queue={queued > 1 ? { at: queued - mods.length + 1, of: queued } : undefined}
          onClose={() => nextMod()}
          onInstalled={nextMod}
          onGamesImported={(games) => {
            setOutcome((o) => o && { ...o, games: [...o.games, ...games] });
            nextMod();
          }}
        />
      )}
      {exports[0] && mods.length === 0 && (
        <ImportExportDialog
          key={exports[0].path}
          path={exports[0].path}
          summary={exports[0].summary}
          onCancel={() => setExports((e) => e.slice(1))}
          onDone={() => setExports((e) => e.slice(1))}
        />
      )}
      {done && anything ? (
        <AddedDialog
          outcome={outcome}
          onClose={() => setOutcome(null)}
          onOpenSingle={() => openSingle(outcome)}
        />
      ) : null}
    </>
  );
}
