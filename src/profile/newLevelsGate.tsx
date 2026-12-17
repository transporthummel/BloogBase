import { useState } from "react";
import type { LevelStart, Profile } from "../bindings";
import { getLastLevel, getNewLevelsShown, setLastLevel } from "../preferences";
import { NewLevelsDialog } from "./NewLevelsDialog";
import { PickLevelDialog } from "./PickLevelDialog";

/**
 * Starts a level pack's new levels only. Keen 1-3 first say what that
 * does, unless the player said not to for this pack on this device; Keen
 * 4-6 ask each time which level to play, and how hard. `onlyNew` false
 * starts as usual. Comes before the controls sheet: `follows` says whether
 * that's still to come, so the button says "Continue" rather than "Play".
 * `go` gets the level pack (mod id) not to explain again, for
 * `setNewLevelsShown` once the game really starts: the controls sheet may
 * still be cancelled. Render `dialog` somewhere on the page.
 */
export function useNewLevelsGate(
  go: (profile: Profile, level: LevelStart | null, explained: string | null) => void,
  follows: (profile: Profile) => Promise<boolean>,
) {
  const [asking, setAsking] = useState<Profile | null>(null);
  const [more, setMore] = useState(false);
  /** Whether `play` would ask first. */
  function asks(profile: Profile, onlyNew: boolean) {
    const newLevels = onlyNew ? profile.newLevels : null;
    const shown = profile.modId != null && getNewLevelsShown().includes(profile.modId);
    return !!newLevels && (!!newLevels.oneLevel || !shown);
  }
  async function play(profile: Profile, onlyNew: boolean) {
    if (!asks(profile, onlyNew)) return go(profile, null, null);
    setMore(await follows(profile));
    setAsking(profile);
  }
  const newLevels = asking?.newLevels;
  const dialog =
    asking &&
    newLevels &&
    (newLevels.oneLevel ? (
      <PickLevelDialog
        newLevels={newLevels}
        more={more}
        hasSaves={asking.saveCount > 0}
        last={asking.modId != null ? getLastLevel(asking.modId) : undefined}
        onClose={() => setAsking(null)}
        onPlay={(level) => {
          if (asking.modId != null) setLastLevel(asking.modId, level);
          setAsking(null);
          go(asking, level, null);
        }}
      />
    ) : (
      <NewLevelsDialog
        newLevels={newLevels}
        more={more}
        onClose={() => setAsking(null)}
        onStart={(remember) => {
          setAsking(null);
          go(asking, null, remember ? (asking.modId ?? null) : null);
        }}
      />
    ));
  return { play, asks, dialog };
}
