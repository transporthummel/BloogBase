import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { beforeEach, expect, test, vi } from "vitest";
import { commands } from "../bindings";
import { galaxy, toast } from "../test/series";
import { entry, game, indexMod, profile } from "../test/seriesData";
import { notePage } from "../shell/navSection";
import { SeriesPage } from "./SeriesPage";

const router = vi.hoisted(() => ({
  history: { canGoBack: vi.fn(() => true), back: vi.fn() },
  navigate: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tanstack/react-router", async () => ({
  Link: (await import("../test/TestLink")).TestLink,
  // This page is the history's second entry.
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { hash: "", pathname: "/series/toast", state: { __TSR_index: 1 } } }),
  useParams: vi.fn(),
  useRouter: () => router,
}));
vi.mock("../bindings", () => ({
  events: { playSessionEnded: { listen: vi.fn(() => Promise.resolve(() => {})) } },
  commands: {
    runtimeStatus: vi.fn(() =>
      Promise.resolve({
        status: "ok",
        data: {
          active: { id: "dosbox", version: "0.83.0", path: "/x" },
          pinnedVersion: "0.83.0",
          downloadAvailable: true,
        },
      }),
    ),
    launchProfile: vi.fn(),
    listGames: vi.fn(),
    listProfiles: vi.fn(),
    listInstalls: vi.fn(),
    listJobs: vi.fn(() => Promise.resolve([])),
    indexMods: vi.fn(),
    indexSeries: vi.fn(),
    freeGames: vi.fn(),
    profileCover: vi.fn(() => Promise.resolve({ status: "ok", data: null })),
    installIndexMod: vi.fn(),
  },
}));

function renderPage(seriesId: string) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <SeriesPage seriesId={seriesId} />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.mocked(commands.indexSeries).mockResolvedValue([toast, galaxy]);
  vi.mocked(commands.listGames).mockResolvedValue([
    game("keen4", "Commander Keen 4"),
    game("keen5", "Commander Keen 5"),
    game("keen6", "Commander Keen 6"),
  ]);
  vi.mocked(commands.listInstalls).mockResolvedValue({ status: "ok", data: [] });
  vi.mocked(commands.freeGames).mockResolvedValue({
    status: "ok",
    data: [{ gameId: "keen6", versionId: "keen6-sw", setup: true, size: 1, installed: false }],
  });
  vi.mocked(commands.indexMods).mockResolvedValue({
    status: "ok",
    data: [
      indexMod(
        entry("keys", "The Universe is Toast!: The Keys of Krodacia", { released: "2006-03" }),
        "keys-mod",
      ),
      indexMod(
        entry("desert", "Dead in the Desert", { authors: ["Gridlock"], released: "2012-01-05" }),
      ),
      indexMod(entry("brains", "Battle of the Brains")),
      indexMod(entry("desert-pack", "Desert Levelpack", { type: "levelpack" })),
    ],
  });
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [
      profile("keys-mod", { modId: "keys-mod", playSeconds: 600 }),
      profile("keen4-a", { gameId: "keen4" }),
    ],
  });
});

test("lists the episodes in order and the bonus parts, each to install or open", async () => {
  renderPage("toast");
  expect(
    await screen.findByRole("heading", { level: 1, name: "The Universe is Toast!" }),
  ).toBeInTheDocument();
  expect(screen.getByText("Keen against the Shikadi.")).toBeInTheDocument();
  expect(screen.getByText("by Someone, Gridlock")).toBeInTheDocument();
  expect(screen.getByText("2006–2012")).toBeInTheDocument();
  expect(screen.getByText("1 of 4 played")).toBeInTheDocument();

  const episodes = screen.getByRole("region", { name: "Episodes" });
  const items = within(episodes).getAllByRole("listitem");
  expect(items.map((li) => within(li).getByRole("heading", { level: 3 }).textContent)).toEqual([
    "The Keys of Krodacia",
    "Dead in the Desert",
    "Battle of the Brains",
  ]);
  expect(items.map((li) => li.id)).toEqual(["part-mod-keys", "part-mod-desert", "part-mod-brains"]);
  // Screen readers hear the part's number too, which may be "1.5".
  expect(within(items[1]).getByText("Part 2")).toHaveClass("sr-only");
  // Installed: as in the library, the title opens its page and Play is below.
  expect(within(items[0]).getByRole("link", { name: "The Keys of Krodacia" })).toHaveAttribute(
    "href",
    "/profiles/keys-mod",
  );
  // None started yet: the first part begins, the one green Play.
  const first = await within(items[0]).findByRole("button", {
    name: /^The Keys of Krodacia: (Start|Continue)$/,
  });
  expect(first).toBeEnabled();
  expect(first).toHaveTextContent("Start");
  // Not installed: install it here.
  expect(within(items[1]).getByRole("button", { name: /Install/ })).toBeInTheDocument();
  // The page names the series once, not on every card.
  expect(within(episodes).queryByText(/Toast/)).not.toBeInTheDocument();

  const bonus = screen.getByRole("region", { name: "Bonus" });
  expect(within(bonus).getByRole("heading", { level: 3 })).toHaveTextContent("Desert Levelpack");
});

test("links the series' KeenWiki page when it has one", async () => {
  const { unmount } = renderPage("toast");
  fireEvent.click(await screen.findByRole("button", { name: "KeenWiki" }));
  expect(openUrl).toHaveBeenCalledWith(toast.keenwiki);
  unmount();

  renderPage("keen-4-6");
  await screen.findByRole("region", { name: "Episodes" });
  expect(screen.queryByRole("button", { name: "KeenWiki" })).not.toBeInTheDocument();
});

test("original games open their copy or say how to get them", async () => {
  renderPage("keen-4-6");
  const episodes = await screen.findByRole("region", { name: "Episodes" });
  const [keen4, keen5, keen6] = within(episodes).getAllByRole("listitem");
  expect(within(keen4).getByRole("heading")).toHaveTextContent("Secret of the Oracle");
  expect(within(keen4).getByRole("link", { name: "Secret of the Oracle" })).toHaveAttribute(
    "href",
    "/profiles/keen4-a",
  );
  expect(
    within(keen4).getByRole("button", { name: /^Secret of the Oracle: (Start|Continue)$/ }),
  ).toBeInTheDocument();
  expect(within(keen5).getByText("Not in your library yet.")).toBeInTheDocument();
  expect(within(keen5).getByRole("link", { name: "Add game" })).toHaveAttribute("href", "/");
  expect(within(keen6).getByRole("heading")).toHaveTextContent("Commander Keen 6");
  expect(await within(keen6).findByRole("link", { name: "Get Keen 6 (free)" })).toHaveAttribute(
    "href",
    "/discover?tab=games",
  );
  // By id Software, to its homepage as on the games' pages.
  const developer = screen.getByRole("button", { name: "id Software" });
  expect(developer.parentElement).toHaveTextContent(/^by id Software$/);
});

test("the part played last goes on, with the one green Play", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [
      profile("keys-mod", { modId: "keys-mod", lastPlayedAt: 100 }),
      profile("keen4-a", { gameId: "keen4", lastPlayedAt: 200 }),
    ],
  });
  renderPage("keen-4-6");
  const keen4 = await screen.findByRole("button", {
    name: /^Secret of the Oracle: (Start|Continue)$/,
  });
  expect(keen4).toHaveTextContent("Continue");
  renderPage("toast");
  expect(
    await screen.findByRole("button", { name: /^The Keys of Krodacia: (Start|Continue)$/ }),
  ).toHaveTextContent("Continue");
});

test("a level pack played last offers its new levels, which don't go on with a save", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [
      profile("keys-mod", {
        modId: "keys-mod",
        lastPlayedAt: 100,
        levelPack: true,
        newLevels: { levels: [1, 2], secretExits: [], pogo: false, oneLevel: true },
      }),
    ],
  });
  renderPage("toast");
  const play = await screen.findByRole("button", { name: /^Play new levels of / });
  expect(play).toHaveTextContent("New levels");
});

test("goes back to where it was opened from, named, else to Discover", async () => {
  // Not seen (after a reload): just "Back".
  const { unmount } = renderPage("toast");
  fireEvent.click(await screen.findByRole("button", { name: "Back" }));
  expect(router.history.back).toHaveBeenCalled();
  unmount();

  notePage(0, "/");
  renderPage("toast");
  expect(await screen.findByRole("button", { name: "Library" })).toBeInTheDocument();
  cleanup();
  notePage(0, "/discover");
  renderPage("toast");
  expect(await screen.findByRole("button", { name: "Discover" })).toBeInTheDocument();
  cleanup();
  // A part's page, by the part's name.
  notePage(0, "/profiles/keys-mod");
  renderPage("toast");
  expect(await screen.findByRole("button", { name: "The Keys of Krodacia" })).toBeInTheDocument();
  cleanup();

  router.history.canGoBack.mockReturnValue(false);
  renderPage("toast");
  fireEvent.click(await screen.findByRole("button", { name: "Discover" }));
  await waitFor(() => expect(router.navigate).toHaveBeenCalledWith({ to: "/discover" }));
});

test("an unknown series says so and leads to Discover", async () => {
  renderPage("nothing");
  expect(await screen.findByRole("heading", { name: "No such series" })).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "Go to Discover" })).toHaveAttribute("href", "/discover");
});
