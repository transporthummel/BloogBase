import { useState } from "react";
import type { Profile } from "../bindings";
import { getNewLevelsShown, setNewLevelsShown } from "../preferences";
import { NewLevelsDialog } from "./NewLevelsDialog";

/**
 * Starts a level pack's new levels only, first saying what that does,
 * unless the player said not to for this pack on this device. `onlyNew`
 * false starts as usual. Comes before the controls sheet. Render `dialog`
 * somewhere on the page.
 */
export function useNewLevelsGate(go: (profile: Profile) => void) {
  const [asking, setAsking] = useState<Profile | null>(null);
  function play(profile: Profile, onlyNew: boolean) {
    const shown = profile.modId !== null && getNewLevelsShown().includes(profile.modId);
    if (onlyNew && profile.newLevels && !shown) setAsking(profile);
    else go(profile);
  }
  const dialog = asking?.newLevels && (
    <NewLevelsDialog
      newLevels={asking.newLevels}
      onClose={() => setAsking(null)}
      onStart={(remember) => {
        if (remember && asking.modId !== null) setNewLevelsShown(asking.modId);
        setAsking(null);
        go(asking);
      }}
    />
  );
  return { play, dialog };
}
