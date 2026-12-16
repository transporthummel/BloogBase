import { useState } from "react";
import type { Profile } from "../bindings";
import { VariantDialog } from "./VariantDialog";

/**
 * Starts a mod with variants, first asking which one while the player
 * hasn't chosen (the first start, also after a mod got its variants): with
 * the one played so far, else the default, preselected. `variant` given
 * starts that one. `follows`: whether another dialog comes before the start,
 * so the button says "Continue". Render `dialog` somewhere on the page.
 */
export function useVariantGate(
  go: (profile: Profile, variant: string | null) => void,
  follows: (profile: Profile) => Promise<boolean>,
) {
  const [asking, setAsking] = useState<Profile | null>(null);
  const [more, setMore] = useState(false);
  async function play(profile: Profile, variant?: string | null) {
    if (variant !== undefined || profile.variantCount === 0 || profile.variantChosen)
      return go(profile, variant ?? null);
    setMore(await follows(profile));
    setAsking(profile);
  }
  const dialog = asking && (
    <VariantDialog
      profile={asking}
      more={more}
      onClose={() => setAsking(null)}
      onPlay={(variant) => {
        setAsking(null);
        go(asking, variant);
      }}
    />
  );
  return { play, dialog };
}
