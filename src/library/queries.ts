import { queryOptions, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { commands, events } from "../bindings";
import { unwrap } from "../ipc";

export const profilesKey = ["profiles"] as const;
export const installsKey = ["installs"] as const;
export const modsKey = ["mods"] as const;

/** For `fetchQuery`, outside of components. */
export const profilesQuery = queryOptions({
  queryKey: profilesKey,
  queryFn: () => unwrap(commands.listProfiles()),
});

export function useProfiles({ enabled = true }: { enabled?: boolean } = {}) {
  return useQuery({ ...profilesQuery, enabled });
}

/** Mods classified in the background after a start say whether they're level packs. */
export function useContentsEvents() {
  const client = useQueryClient();
  useEffect(() => {
    const unlisten = events.contentsUpdated.listen(() =>
      client.invalidateQueries({ queryKey: profilesKey }),
    );
    return () => {
      unlisten.then((f) => f());
    };
  }, [client]);
}

export function useInstalls() {
  return useQuery({ queryKey: installsKey, queryFn: () => unwrap(commands.listInstalls()) });
}

/** For `fetchQuery`, outside of components. */
export const modsQuery = queryOptions({
  queryKey: modsKey,
  queryFn: () => unwrap(commands.listMods()),
});

export function useMods({ enabled = true }: { enabled?: boolean } = {}) {
  return useQuery({ ...modsQuery, enabled });
}
