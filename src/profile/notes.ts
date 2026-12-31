import type { Profile } from "../bindings";

/** One for all versions of a game, or all variants and worlds of a mod. */
export const notesKey = (profile: Pick<Profile, "modId" | "gameId">) =>
  ["notes", profile.modId ? "mod" : "game", profile.modId ?? profile.gameId] as const;
