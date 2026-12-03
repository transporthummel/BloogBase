import { useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { commands, type FreeGame, type Game } from "../bindings";
import { unwrap } from "../ipc";
import { JobRow } from "../jobs/JobList";
import { isFinished, useJob, useStartJob, waitForJob } from "../jobs/queries";
import { installsKey, modsQuery } from "../library/queries";

/** The mod a mod is played over, from the index. */
export type BaseFromIndex = { indexId: string; name: string };

/**
 * What comes before a mod installs, the same for each way of adding one: a
 * free copy of its game, then the mod it's played over from the index, on
 * that copy. `run` resolves with the copy to install on and the mod below;
 * `progress` shows the downloads while they run.
 */
export function useBeforeInstall(game: Game | undefined, gameId: string) {
  const queryClient = useQueryClient();
  const startFree = useStartJob((versionId: string) => commands.installFreeGame(versionId));
  const startBase = useStartJob(
    ({ indexId, installId }: { indexId: string; installId: string | null }) =>
      commands.installIndexMod(indexId, installId, installId === null, null),
  );
  const [free, setFree] = useState<string | null>(null);
  const [base, setBase] = useState<BaseFromIndex | null>(null);
  const freeJob = useJob("freeGame", free);
  const baseJob = useJob("mod", base?.indexId ?? null);
  const freeLabel = (versionId: string) =>
    `${game?.shortTitle ?? gameId} ${game?.versions.find((v) => v.id === versionId)?.label ?? ""}`.trim();

  const run = async (p: {
    free?: FreeGame;
    base?: BaseFromIndex;
    installId: string | null;
  }): Promise<{ installId: string | null; baseId: string | null }> => {
    let installId = p.installId;
    if (p.free) {
      const versionId = p.free.versionId;
      setFree(versionId);
      const job = await waitForJob(queryClient, (await startFree.mutateAsync(versionId)).id);
      if (job.phase === "failed") throw job.error;
      const installs = await queryClient.fetchQuery({
        queryKey: installsKey,
        queryFn: () => unwrap(commands.listInstalls()),
        staleTime: 0,
      });
      installId = installs.find((i) => i.versionId === versionId)?.id ?? null;
    }
    let baseId: string | null = null;
    if (p.base) {
      const { indexId } = p.base;
      setBase(p.base);
      const job = await waitForJob(
        queryClient,
        (await startBase.mutateAsync({ indexId, installId })).id,
      );
      if (job.phase === "failed") throw job.error;
      const mods = await queryClient.fetchQuery({ ...modsQuery, staleTime: 0 });
      baseId = mods.find((m) => m.indexId === indexId)?.id ?? null;
    }
    return { installId, baseId };
  };

  const rows = [
    free && freeJob && !isFinished(freeJob) && (
      <JobRow key="free" job={freeJob} label={freeLabel(free)} />
    ),
    base && baseJob && !isFinished(baseJob) && (
      <JobRow key="base" job={baseJob} label={base.name} />
    ),
  ].filter(Boolean);
  const progress: ReactNode = rows.length > 0 && <div className="grid gap-1.5">{rows}</div>;
  return { run, progress, freeLabel };
}
