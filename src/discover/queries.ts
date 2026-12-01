import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { commands, events } from "../bindings";
import { unwrap } from "../ipc";
import { modsKey, profilesKey } from "../library/queries";

export const indexStatusKey = ["indexStatus"] as const;
export const indexModsKey = ["indexMods"] as const;
export const freeGamesKey = ["freeGames"] as const;
export const indexSeriesKey = ["indexSeries"] as const;

export function useIndexStatus() {
  return useQuery({ queryKey: indexStatusKey, queryFn: () => commands.indexStatus() });
}

export function useIndexMods() {
  return useQuery({ queryKey: indexModsKey, queryFn: () => unwrap(commands.indexMods()) });
}

/** The index's series, with the parts this app shows. */
export function useSeries() {
  return useQuery({ queryKey: indexSeriesKey, queryFn: () => commands.indexSeries() });
}

export type Installed = "current" | "outdated" | null;

/** Whether the index entry `id` is installed already, so there's nothing to cancel. */
export function useIndexInstalled(id: string | null): Installed {
  const mod = useIndexMods().data?.find((m) => m.entry.id === id && m.modId);
  if (!id || !mod) return null;
  return mod.updateAvailable ? "outdated" : "current";
}

/** Shareware episodes, demos and betas BloogBase can download. */
export function useFreeGames() {
  return useQuery({ queryKey: freeGamesKey, queryFn: () => unwrap(commands.freeGames()) });
}

/** Checks for a new index right away. */
export function useRefreshIndex() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => commands.refreshIndex(true),
    onSuccess: (status) => {
      client.setQueryData(indexStatusKey, status);
      client.invalidateQueries({ queryKey: indexModsKey });
      client.invalidateQueries({ queryKey: indexSeriesKey });
    },
  });
}

/** Follows the backend's background checks of the index. */
export function useIndexEvents() {
  const client = useQueryClient();
  useEffect(() => {
    const unlisten = events.indexUpdated.listen(({ payload: status }) => {
      client.setQueryData(indexStatusKey, status);
      client.invalidateQueries({ queryKey: indexModsKey });
      client.invalidateQueries({ queryKey: indexSeriesKey });
      // Mods tied to an entry now carry its details.
      client.invalidateQueries({ queryKey: modsKey });
      client.invalidateQueries({ queryKey: profilesKey });
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [client]);
}
