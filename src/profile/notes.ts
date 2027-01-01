import { useQuery } from "@tanstack/react-query";
import { commands, type Profile } from "../bindings";
import { unwrap } from "../ipc";

/** One for all versions of a game, or all variants and worlds of a mod. */
export const notesKey = (profile: Pick<Profile, "modId" | "gameId">) =>
  ["notes", profile.modId ? "mod" : "game", profile.modId ?? profile.gameId] as const;

/** The player's notes on a game or mod. */
export const useNote = (profile: Profile | undefined) =>
  useQuery({
    queryKey: profile ? notesKey(profile) : ["notes"],
    queryFn: () => unwrap(commands.profileNote(profile!.id)),
    enabled: !!profile,
    // Only the Notes tab changes them, and keeps the cache up to date.
    staleTime: Infinity,
  });
