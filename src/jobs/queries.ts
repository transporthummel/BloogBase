import { useMutation, useQuery, useQueryClient, type QueryClient } from "@tanstack/react-query";
import { useEffect, useMemo } from "react";
import { commands, events, type IndexMod, type Job, type JobKind } from "../bindings";
import { freeGamesKey, indexModsKey, useIndexMods } from "../discover/queries";
import { coverKey, coverKeys } from "../library/covers";
import { installsKey, modsKey, profilesKey } from "../library/queries";
import { readmeKey, readmeKeys } from "../profile/readme";
import { runtimeKey } from "../runtime/queries";

export const jobsKey = ["jobs"] as const;

export function useJobs() {
  return useQuery({ queryKey: jobsKey, queryFn: () => commands.listJobs() });
}

/** The latest job doing this work, if any. */
export function useJob(kind: JobKind, subject: string | null = null) {
  return useJobs().data?.find((j) => j.kind === kind && j.subject === subject);
}

/** An export of this profile is under way: it can't be removed meanwhile. */
export function useExporting(profileId: string): boolean {
  const job = useJob("export", profileId);
  return !!job && job.phase !== "done" && job.phase !== "failed";
}

/**
 * The mods (by id) whose update is swapping their files right now: they
 * can't start until it's done. Not while it downloads or waits for the game.
 */
export function useUpdatingMods(): ReadonlySet<string> {
  const jobs = useJobs().data;
  const index = useIndexMods().data;
  return useMemo(() => {
    const installing = new Set(
      jobs?.filter((j) => j.kind === "mod" && j.phase === "installing").map((j) => j.subject),
    );
    const ids = (index ?? [])
      .filter((m) => m.modId !== null && installing.has(m.entry.id))
      .map((m) => m.modId!);
    return new Set(ids);
  }, [jobs, index]);
}

export function isFinished(job: Job) {
  return job.phase === "done" || job.phase === "failed";
}

function upsert(client: QueryClient, job: Job) {
  client.setQueryData<Job[]>(jobsKey, (jobs = []) => {
    // A retry replaces the earlier attempt at the same work.
    const others = jobs.filter(
      (j) => j.id !== job.id && !(j.kind === job.kind && j.subject === job.subject),
    );
    return [...others, job];
  });
}

/** Keeps the jobs cache current and refreshes what a finished job changed. */
export function useJobEvents() {
  const client = useQueryClient();
  useEffect(() => {
    const unlisten = events.jobUpdated.listen(({ payload: job }) => {
      upsert(client, job);
      if (job.phase !== "done") return;
      if (job.kind === "runtime") client.invalidateQueries({ queryKey: runtimeKey });
      if (job.kind === "freeGame") {
        client.invalidateQueries({ queryKey: profilesKey });
        client.invalidateQueries({ queryKey: installsKey });
        client.invalidateQueries({ queryKey: freeGamesKey });
      }
      if (job.kind === "mod") {
        // An update may bring another title screen and README; a mod's profile
        // has its id. Without the index at hand, any mod may be the one.
        const index = client.getQueryData<IndexMod[]>(indexModsKey);
        const updated = index?.find((m) => m.entry.id === job.subject)?.modId;
        if (!index) {
          client.invalidateQueries({ queryKey: coverKeys });
          client.invalidateQueries({ queryKey: readmeKeys });
        } else if (updated) {
          client.invalidateQueries({ queryKey: coverKey(updated) });
          client.invalidateQueries({ queryKey: readmeKey(updated) });
        }
        // Its details (version, description) as the mod's page shows them.
        client.invalidateQueries({ queryKey: modsKey });
        client.invalidateQueries({ queryKey: profilesKey });
        client.invalidateQueries({ queryKey: indexModsKey });
      }
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [client]);
}

/** Resolves with job `id` once it's done or failed, as the job events report it. */
export function waitForJob(client: QueryClient, id: number): Promise<Job> {
  return new Promise((resolve) => {
    let stop = () => {};
    const check = () => {
      const job = client.getQueryData<Job[]>(jobsKey)?.find((j) => j.id === id);
      if (job && isFinished(job)) {
        stop();
        resolve(job);
      }
    };
    stop = client.getQueryCache().subscribe(check);
    check();
  });
}

/** Starts a job through a command that returns it right away. */
export function useStartJob<A>(start: (arg: A) => Promise<Job>) {
  const client = useQueryClient();
  return useMutation({ mutationFn: start, onSuccess: (job) => upsert(client, job) });
}
