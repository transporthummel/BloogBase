import type { Profile } from "../bindings";

export const allNotesKey = ["notes"] as const;

/** One for all versions of a game, or all variants and worlds of a mod. */
export const notesKey = (profile: Pick<Profile, "modId" | "gameId">) =>
  [...allNotesKey, profile.modId ? "mod" : "game", profile.modId ?? profile.gameId] as const;
