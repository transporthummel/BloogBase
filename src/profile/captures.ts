import { useQueries, useQuery } from "@tanstack/react-query";
import { convertFileSrc } from "@tauri-apps/api/core";
import { commands, type Screenshot, type Video } from "../bindings";
import { unwrap } from "../ipc";

/** Every profile's, to refresh those of all versions of a game. */
export const allScreenshotsKey = ["screenshots"] as const;
export const allVideosKey = ["videos"] as const;
export const screenshotsKey = (profileId: string) => [...allScreenshotsKey, profileId] as const;
export const videosKey = (profileId: string) => [...allVideosKey, profileId] as const;

export function useScreenshots(profileId: string) {
  return useQuery({
    queryKey: screenshotsKey(profileId),
    queryFn: () => unwrap(commands.listScreenshots(profileId)),
  });
}

/** A capture and the profile it's in: of a game, one of its versions. */
export type Of<T> = T & { profileId: string };

export type Captures<T> = { data: Of<T>[] | undefined; error: Error | null; isPending: boolean };

/**
 * The captures of profiles together, newest first: a game's versions each
 * keep their own, and its page shows them all, as a mod's variants and
 * worlds share theirs (§8.3).
 */
function useCapturesOf<T extends { takenAt?: number | null }>(
  profileIds: string[],
  key: (profileId: string) => readonly unknown[],
  list: (profileId: string) => Promise<T[]>,
): Captures<T> {
  return useQueries({
    queries: profileIds.map((id) => ({
      queryKey: key(id),
      queryFn: () => list(id),
    })),
    combine: (results) => ({
      data: results.every((r) => r.data)
        ? results
            .flatMap((r, i) => r.data!.map((c) => ({ ...c, profileId: profileIds[i] })))
            // Stable, so captures of one second keep each profile's order.
            .sort((a, b) => (b.takenAt ?? 0) - (a.takenAt ?? 0))
        : undefined,
      error: results.find((r) => r.error)?.error ?? null,
      isPending: results.some((r) => r.isPending),
    }),
  });
}

export function useScreenshotsOf(profileIds: string[]): Captures<Screenshot> {
  return useCapturesOf(profileIds, screenshotsKey, (id) => unwrap(commands.listScreenshots(id)));
}

export function useVideosOf(profileIds: string[]): Captures<Video> {
  return useCapturesOf(profileIds, videosKey, (id) => unwrap(commands.listVideos(id)));
}

/** An image URL for a screenshot on disk (asset protocol). */
export function screenshotSrc(shot: Screenshot): string {
  return convertFileSrc(shot.path);
}

/** "0:17", "12:05", "1:02:03". */
export function formatDuration(seconds: number): string {
  const s = String(seconds % 60).padStart(2, "0");
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}:${s}`;
  return `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, "0")}:${s}`;
}
