import { createRootRoute, createRoute, createRouter } from "@tanstack/react-router";
import { About } from "./about/About";
import { Discover } from "./discover/Discover";
import { isSort, type Sort } from "./discover/fit";
import { isDiscoverTab, type DiscoverTab } from "./discover/tabs";
import { InsideRoute } from "./inside/InsidePage";
import { Library } from "./library/Library";
import { ProfileRoute } from "./profile/ProfilePage";
import { SeriesRoute } from "./series/SeriesPage";
import { Settings } from "./settings/Settings";
import { Setup } from "./setup/Setup";
import { Shell } from "./shell/Shell";

const rootRoute = createRootRoute({ component: Shell });

const libraryRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  component: Library,
});

const discoverRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/discover",
  component: Discover,
  validateSearch: (search: Record<string, unknown>): { tab?: DiscoverTab; sort?: Sort } => ({
    ...(isDiscoverTab(search.tab) && { tab: search.tab }),
    ...(isSort(search.sort) && { sort: search.sort }),
  }),
});

const profileRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/profiles/$profileId",
  component: ProfileRoute,
  // `show=variant`: the Variants tab, at the variant played; `show=saves`:
  // the Saves tab; `show=versions`: a game's Versions tab.
  validateSearch: (
    search: Record<string, unknown>,
  ): { show?: "variant" | "saves" | "versions" } => ({
    ...((search.show === "variant" || search.show === "saves" || search.show === "versions") && {
      show: search.show,
    }),
  }),
});

const insideRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/profiles/$profileId/inside",
  component: InsideRoute,
});

const seriesRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/series/$seriesId",
  component: SeriesRoute,
});

const settingsRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/settings",
  component: Settings,
});

const aboutRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/about",
  component: About,
});

const setupRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/setup",
  component: Setup,
});

export const router = createRouter({
  routeTree: rootRoute.addChildren([
    libraryRoute,
    discoverRoute,
    profileRoute,
    insideRoute,
    seriesRoute,
    settingsRoute,
    aboutRoute,
    setupRoute,
  ]),
});

declare module "@tanstack/react-router" {
  interface HistoryState {
    /** When a link asked for the page: going to the one shown counts, too. */
    asked?: number;
  }
  interface Register {
    router: typeof router;
  }
}
