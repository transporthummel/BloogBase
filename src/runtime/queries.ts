import { useQuery } from "@tanstack/react-query";
import { commands } from "../bindings";
import { unwrap } from "../ipc";

export const runtimeKey = ["runtime"] as const;

export function useRuntimeStatus() {
  return useQuery({ queryKey: runtimeKey, queryFn: () => unwrap(commands.runtimeStatus()) });
}
