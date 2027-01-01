import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Channel } from "@tauri-apps/api/core";
import { commands, type LevelThumbnail, type Profile } from "../bindings";
import { unwrap } from "../ipc";
import { useShown } from "./part";

type Thumbnails = ReadonlyMap<number, string>;

const NONE_YET: Thumbnails = new Map();

/** Draws them, telling `onDrawn` of each as it comes. */
async function draw(
  profileId: string,
  variant: string | null,
  onDrawn: (drawn: LevelThumbnail) => void,
): Promise<Thumbnails> {
  const all = new Map<number, string>();
  let arrived = () => {};
  const channel = new Channel<LevelThumbnail>((drawn) => {
    all.set(drawn.number, drawn.image);
    onDrawn(drawn);
    arrived();
  });
  const count = await unwrap(commands.insightThumbnails(profileId, variant, channel));
  // The last ones may come after the command's result.
  await new Promise<void>((resolve) => {
    arrived = () => {
      if (all.size >= count) resolve();
    };
    arrived();
  });
  return all;
}

/**
 * Small pictures of the levels by number, each there once it's drawn, while
 * others are still `drawing`; `null` where none can be.
 */
export function useThumbnails(profile: Profile): {
  thumbnails: Thumbnails | null;
  drawing: boolean;
} {
  const variant = useShown(profile);
  const client = useQueryClient();
  const queryKey = [
    "insightThumbnails",
    profile.id,
    profile.installId,
    variant,
    profile.activeWorld,
  ];
  const { data, isError, isFetching } = useQuery({
    queryKey,
    queryFn: () =>
      draw(profile.id, variant, ({ number, image }) =>
        client.setQueryData<Thumbnails>(queryKey, (before) => new Map(before).set(number, image)),
      ),
    staleTime: 60_000,
    retry: false,
  });
  if (isError || (data?.size === 0 && !isFetching)) return { thumbnails: null, drawing: false };
  return { thumbnails: data ?? NONE_YET, drawing: isFetching };
}
