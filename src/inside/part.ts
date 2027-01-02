import { createContext, useContext } from "react";
import type { Profile } from "../bindings";

/**
 * The folder of the whole game shown, of a mod whose own menu starts several;
 * `null` for the first one and for all other mods.
 */
export const PartShown = createContext<string | null>(null);

/**
 * What the commands of this page take as the variant: the mod's variant
 * played, or the part shown. No mod has both.
 */
export function useShown(profile: Profile): string | null {
  const part = useContext(PartShown);
  return profile.activeVariant?.id ?? part;
}

/**
 * The key of what `what` reads of the game or mod shown, as `variant`: read
 * again for another variant, world or copy of the game.
 */
export const insideKey = (what: string, profile: Profile, variant: string | null) => [
  what,
  profile.id,
  profile.installId,
  variant,
  profile.activeWorld,
];
