import type { QueryClient } from "@tanstack/react-query";
import { profilesKey } from "../library/queries";
import { backupsKey, levelNamesKey, savesKey } from "./saves";
import { variantsKey } from "./variants";
import { worldsKey } from "./worlds";

/**
 * After anything that may change the files a profile's game sees: playing,
 * starting or deleting a world, switching variants, restoring or deleting
 * saves. They show in its saves, backups, worlds and variants, and on its
 * library card.
 */
export function refreshProfileFiles(queryClient: QueryClient, profileId: string) {
  for (const queryKey of [
    profilesKey,
    savesKey(profileId),
    levelNamesKey(profileId),
    backupsKey(profileId),
    worldsKey(profileId),
    variantsKey(profileId),
  ]) {
    queryClient.invalidateQueries({ queryKey });
  }
}
