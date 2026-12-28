import { useQuery } from "@tanstack/react-query";
import { commands, type Profile } from "../bindings";
import { unwrap } from "../ipc";
import { useShown } from "./part";

/** The enemies and items in the levels, read once for page and level dialog. */
export function useThings(profile: Profile) {
  const variant = useShown(profile);
  return useQuery({
    queryKey: ["insightThings", profile.id, profile.installId, variant, profile.activeWorld],
    queryFn: () => unwrap(commands.insightThings(profile.id, variant)),
    retry: false,
  });
}
