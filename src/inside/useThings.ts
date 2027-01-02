import { useQuery } from "@tanstack/react-query";
import { commands, type Profile } from "../bindings";
import { unwrap } from "../ipc";
import { insideKey, useShown } from "./part";

/** The enemies and items in the levels, read once for page and level dialog. */
export function useThings(profile: Profile) {
  const variant = useShown(profile);
  return useQuery({
    queryKey: insideKey("insightThings", profile, variant),
    queryFn: () => unwrap(commands.insightThings(profile.id, variant)),
    retry: false,
  });
}
