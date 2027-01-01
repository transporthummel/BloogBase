import { useQuery } from "@tanstack/react-query";
import { commands, type Profile } from "../bindings";
import { unwrap } from "../ipc";
import { useShown } from "./part";

const NONE_YET: ReadonlyMap<number, string> = new Map();

/**
 * Small pictures of the levels by number, empty while they're `drawing`;
 * `null` where none can be.
 */
export function useThumbnails(profile: Profile): {
  thumbnails: ReadonlyMap<number, string> | null;
  drawing: boolean;
} {
  const variant = useShown(profile);
  const { data, isError } = useQuery({
    queryKey: ["insightThumbnails", profile.id, profile.installId, variant, profile.activeWorld],
    queryFn: async () => {
      const drawn = await unwrap(commands.insightThumbnails(profile.id, variant));
      return new Map(drawn.map((t) => [t.number, t.image]));
    },
    staleTime: 60_000,
    retry: false,
  });
  if (isError || data?.size === 0) return { thumbnails: null, drawing: false };
  return { thumbnails: data ?? NONE_YET, drawing: !data };
}
