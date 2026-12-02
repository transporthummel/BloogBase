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

/** The page each entry of the history showed, by its index, as far as seen. */
const pages = new Map<number, string>();

/** Notes the page shown, for {@link useBackPath}; the shell calls it as the player moves. */
export function usePageHistory() {
  const index = useRouterState({ select: (s) => s.location.state.__TSR_index });
  const path = useRouterState({ select: (s) => s.location.pathname });
  // Kept during render, so a page drawn in the same pass reads it.
  if (typeof index === "number") notePage(index, path);
}

/** That history entry `index` shows `path`. */
export function notePage(index: number, path: string) {
  pages.set(index, path);
}

/**
 * The page Back leads to, the history's entry before this one, if it was
 * seen (not after the app was reloaded, say).
 */
export function useBackPath(): string | undefined {
  const index = useRouterState({ select: (s) => s.location.state.__TSR_index });
  return typeof index === "number" ? pages.get(index - 1) : undefined;
}
