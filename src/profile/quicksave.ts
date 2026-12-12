// Where a profile stands with QuickSave (F6) and QuickLoad (F9): changes
// with the copy of the game a mod plays on.
export const profileQuickSaveKey = (profileId: string) => ["quicksave", profileId] as const;
