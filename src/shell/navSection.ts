import { useRouterState } from "@tanstack/react-router";
import { useState } from "react";

/** The sidebar's sections a series' page may belong to. */
export type Section = "/" | "/discover";

/**
 * The section left last: a series' page counts as the one it was opened
 * from, the library or Discover (by way of a mod's or game's page, which
 * belongs to neither, too). Discover until either was seen.
 */
export function lastSection(previous: Section, path: string): Section {
  return path === "/" || path === "/discover" ? path : previous;
}

/** {@link lastSection} as the player moves through the pages. */
export function useLastSection(): Section {
  const path = useRouterState({ select: (s) => s.location.pathname });
  const [section, setSection] = useState<Section>(() => lastSection("/discover", path));
  const next = lastSection(section, path);
  if (next !== section) setSection(next);
  return next;
}
