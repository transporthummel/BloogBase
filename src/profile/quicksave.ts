import type { QuickSave } from "../bindings";

// Where a profile stands with QuickSave (F6) and QuickLoad (F9): changes
// with the copy of the game a mod plays on.
export const profileQuickSaveKey = (profileId: string) => ["quicksave", profileId] as const;

/** Whether F6 and F9 save and load there (`QuickSave::available` in quicksave.rs). */
export function quickSaveAvailable(s: QuickSave | null | undefined) {
  return s === "patchable" || s === "builtIn" || s === "modsOwn";
}
