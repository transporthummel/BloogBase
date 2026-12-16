import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import {
  commands,
  type Game,
  type IndexEntry,
  type IndexMod,
  type Install,
  type Mod,
  type Profile,
  type RuntimeStatus,
} from "../bindings";
import { Library } from "./Library";
import { galaxy } from "../test/series";
import { profilesKey } from "./queries";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));
const navigate = vi.hoisted(() => vi.fn());
vi.mock("@tanstack/react-router", () => ({
  // Real links have an href, which makes them focusable; `data-show` is the tab they open.
  Link: ({ search, ...props }: { to: string; search?: { show?: string } }) => (
    <a href={props.to} data-show={search?.show} {...props} />
  ),
  Navigate: ({ to }: { to: string }) => <p>redirect to {to}</p>,
  useNavigate: () => navigate,
}));
// Stands in for picking: one button per outcome.
vi.mock("../mods/AddModDialog", () => ({
  AddModDialog: (props: {
    onInstalled: (mod: Mod, games: Install[]) => void;
    onGamesImported: (installs: Install[]) => void;
    onFindOwned?: () => void;
  }) => (
    <>
      {props.onFindOwned && <p>offers the store search</p>}
      <button onClick={() => props.onInstalled({ profileId: "aurora" } as Mod, [])}>mod</button>
      <button
        onClick={() =>
          props.onInstalled({ id: "aurora", name: "Aurora", profileId: "aurora" } as Mod, [
            { id: "keen5-1" } as Install,
          ])
        }
      >
        mod and game
      </button>
      <button onClick={() => props.onGamesImported([{ id: "keen5-1" } as Install])}>
        one game
      </button>
      <button
        onClick={() => props.onGamesImported([{ id: "keen5-1" }, { id: "keen5-2" }] as Install[])}
      >
        two games
      </button>
    </>
  ),
}));
vi.mock("../bindings", () => {
  const event = { listen: vi.fn(() => Promise.resolve(() => {})) };
  return {
    commands: {
      listGames: vi.fn(),
      listProfiles: vi.fn(),
      importGames: vi.fn(),
      launchProfile: vi.fn(),
      runtimeStatus: vi.fn(),
      installRuntime: vi.fn(),
      listJobs: vi.fn(() => Promise.resolve([])),
      setupStatus: vi.fn(),
      storageUsage: vi.fn(),
      profileCover: vi.fn(() => Promise.resolve({ status: "ok", data: null })),
      controllerConnected: vi.fn(() => Promise.resolve(null)),
      // The controls sheet in the first start's dialog.
      oneButtonFiring: vi.fn(() => Promise.resolve({ status: "ok", data: false })),
      profileFiring: vi.fn(() => Promise.resolve({ status: "ok", data: null })),
      gameSettings: vi.fn(() => Promise.resolve({ status: "ok", data: null })),
      indexSeries: vi.fn(() => Promise.resolve([])),
      indexMods: vi.fn(() => Promise.resolve({ status: "ok", data: [] })),
      freeGames: vi.fn(() => Promise.resolve({ status: "ok", data: [] })),
      listVariants: vi.fn(),
      profileWorlds: vi.fn(),
    },
    events: { playSessionEnded: event, jobUpdated: event },
  };
});

const keen5: Game = {
  id: "keen5",
  title: "Commander Keen 5: The Armageddon Machine",
  shortTitle: "Keen 5",
  engine: "galaxy",
  executables: ["KEEN5E.EXE"],
  requiredFiles: [],
  dataFiles: [],
  saves: [],
  stateFiles: [],
  versions: [
    { id: "keen5-1.4-ega", label: "v1.4 EGA", files: {}, shareware: false, original: null },
  ],
};

const profile: Profile = {
  id: "keen5-1",
  installId: "keen5-1",
  gameId: "keen5",
  versionId: "keen5-1.4-ega",
  modId: null,
  label: keen5.title,
  sessionCount: 2,
  playSeconds: 3900,
  lastPlayedAt: 1_700_000_000,
  addedAt: 1_690_000_000,
  saveCount: 1,
  running: false,
  missingGame: null,
  missingVersions: [],
  standalone: false,
  sourceMod: false,
  saveDirs: [],
  playedOver: null,
  gameProfileId: null,
  worlds: false,
  activeWorld: null,
  modStatus: null,
  variantCount: 0,
  activeVariant: null,
  variantChosen: false,
  levelPack: false,
  newLevels: null,
};

const ready: RuntimeStatus = {
  active: { id: "dosbox-staging-0.83.0", version: "0.83.0", path: "/x" },
  pinnedVersion: "0.83.0",
  downloadAvailable: true,
};

function renderLibrary(container?: HTMLElement) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const view = render(
    <QueryClientProvider client={client}>
      <Library />
    </QueryClientProvider>,
    // A fresh root each time, inside the given element.
    { container: container?.appendChild(document.createElement("div")) },
  );
  return Object.assign(client, { unmount: view.unmount });
}

beforeEach(() => {
  navigate.mockClear();
  vi.mocked(commands.indexSeries).mockResolvedValue([]);
  vi.mocked(commands.launchProfile).mockClear();
  localStorage.removeItem("bloogbase.controlsShown");
  localStorage.removeItem("bloogbase.controllerControlsShown");
  vi.mocked(commands.controllerConnected).mockResolvedValue(null);
  vi.mocked(commands.storageUsage).mockResolvedValue({
    status: "ok",
    data: {
      games: 2e6,
      mods: 5e5,
      profiles: 1e4,
      backups: 0,
      runtimes: 4e7,
      cache: 0,
      total: 42_600_000,
    },
  });
  vi.mocked(commands.listGames).mockResolvedValue([keen5]);
  vi.mocked(commands.runtimeStatus).mockResolvedValue({ status: "ok", data: ready });
  vi.mocked(commands.setupStatus).mockResolvedValue({
    status: "ok",
    data: { completed: true, hasInstalls: true, step: null },
  });
});

test("opens the setup wizard on first start", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [] });
  vi.mocked(commands.setupStatus).mockResolvedValue({
    status: "ok",
    data: { completed: false, hasInstalls: false, step: null },
  });
  renderLibrary();
  expect(await screen.findByText("redirect to /setup")).toBeInTheDocument();
});

test("says it is loading until the games are there", async () => {
  let resolve: (value: { status: "ok"; data: Profile[] }) => void = () => {};
  vi.mocked(commands.listProfiles).mockReturnValue(new Promise((r) => (resolve = r)));
  renderLibrary();
  expect(await screen.findByRole("status")).toHaveTextContent("Loading your library…");
  resolve({ status: "ok", data: [profile] });
  expect(await screen.findByText(keen5.title)).toBeInTheDocument();
  expect(screen.queryByText("Loading your library…")).not.toBeInTheDocument();
});

test("shows the empty state with ways to add games", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [] });
  renderLibrary();
  expect(await screen.findByText("Nothing here yet")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Add game or mod" })).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "Get free games" })).toHaveAttribute("href", "/discover");
});

test("lists profiles with version and play stats", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  renderLibrary();
  expect(await screen.findByText(keen5.title)).toBeInTheDocument();
  expect(await screen.findByText("v1.4 EGA")).toBeInTheDocument();
  expect(screen.getByText("Played 1 h 5 min")).toBeInTheDocument();
  // On the card and in the status bar.
  expect(screen.getAllByText("1 saved game")).toHaveLength(2);
});

test("a card without saves leaves them out", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [{ ...profile, saveCount: 0 }],
  });
  renderLibrary();
  expect(await screen.findByText(keen5.title)).toBeInTheDocument();
  expect(screen.queryByText("No saved games")).not.toBeInTheDocument();
});

/** An index entry of `modId` with `status`. */
const indexed = (modId: string, status: IndexEntry["status"]): IndexMod => ({
  entry: {
    id: modId,
    name: modId,
    game: "keen4",
    requires: [],
    authors: [],
    added: "2020-01-01",
    type: "episode",
    status,
    links: {},
    downloads: [],
    recipe: { type: "episode" },
  },
  modId,
  updateAvailable: false,
  new: false,
});

test("a mod in beta or abandoned says so", async () => {
  const mod = (id: string): Profile => ({ ...profile, id, modId: id, label: id });
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [mod("Beta"), mod("Gone"), mod("Done"), { ...mod("Wiki"), modStatus: "abandoned" }],
  });
  vi.mocked(commands.indexMods).mockResolvedValue({
    status: "ok",
    data: [indexed("Beta", "beta"), indexed("Gone", "abandoned"), indexed("Done", "complete")],
  });
  renderLibrary();
  const card = async (name: string) =>
    (await screen.findByRole("link", { name })).closest("article") as HTMLElement;
  // The badge, not the title.
  const badge = { ignore: "a, script, style" };
  expect(await within(await card("Beta")).findByText("Beta", badge)).toBeInTheDocument();
  expect(within(await card("Gone")).getByText("Abandoned")).toHaveClass("text-warning");
  expect(within(await card("Done")).queryByText(/complete/i)).not.toBeInTheDocument();
  // Installed from its KeenWiki page, not the index.
  expect(within(await card("Wiki")).getByText("Abandoned")).toBeInTheDocument();
});

test("after setup, the library points to all the mods in Discover", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  vi.mocked(commands.indexMods).mockResolvedValue({
    status: "ok",
    data: [{ ...indexed("Beta", "beta"), modId: null }, indexed("Done", "complete")],
  });
  localStorage.setItem("bloogbase.discoverHint", "true");
  renderLibrary();
  expect(await screen.findByText(/Discover has all 2 mods of the mod list/)).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "Go to Discover" })).toHaveAttribute("href", "/discover");
  cleanup();
  localStorage.removeItem("bloogbase.discoverHint");
  renderLibrary();
  await screen.findByRole("link", { name: profile.label });
  expect(screen.queryByText("Many more mods")).toBeNull();
});

test("with every mod of the list installed, the library doesn't point to more", async () => {
  const done = { ...profile, id: "done", modId: "Done", label: "Done" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [done] });
  vi.mocked(commands.indexMods).mockResolvedValue({
    status: "ok",
    data: [{ ...indexed("Done", "abandoned"), modId: "Done" }],
  });
  localStorage.setItem("bloogbase.discoverHint", "true");
  renderLibrary();
  // The badge comes from the mod list, so it's there.
  expect(await screen.findByText("Abandoned")).toBeInTheDocument();
  expect(screen.queryByRole("link", { name: "Go to Discover" })).toBeNull();
  localStorage.removeItem("bloogbase.discoverHint");
});

test("a mod played over another one names it with its game", async () => {
  const pack: Profile = {
    ...profile,
    id: "pack",
    modId: "pack",
    label: "Pack",
    playedOver: { profileId: "galactic", name: "Galactic" },
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [pack] });
  renderLibrary();
  const link = await screen.findByRole("link", { name: "Galactic" });
  expect(link.parentElement).toHaveTextContent(/^Runs on Keen 5 v1\.4 EGA and Galactic$/);
});

test("a mod links the game it runs on", async () => {
  const aurora: Profile = {
    ...profile,
    id: "aurora",
    modId: "aurora",
    label: "Aurora",
    gameProfileId: "keen5-1",
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [aurora] });
  renderLibrary();
  const link = await screen.findByRole("link", { name: "Keen 5 v1.4 EGA" });
  expect(link.parentElement).toHaveTextContent(/^Runs on Keen 5 v1\.4 EGA$/);
});

test("a mod over one that needs no game names it and needs none either", async () => {
  const levels: Profile = {
    ...profile,
    id: "levels",
    installId: null,
    versionId: null,
    modId: "levels",
    label: "Levels",
    standalone: true,
    playedOver: { profileId: "galactic", name: "Galactic" },
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [levels] });
  renderLibrary();
  const link = await screen.findByRole("link", { name: "Galactic" });
  expect(link.parentElement).toHaveTextContent(/^Keen 5 · Runs on Galactic$/);
});

test("a standalone mod is a source mod, not a mod on its game", async () => {
  const foray: Profile = {
    ...profile,
    id: "foray",
    installId: null,
    modId: "foray",
    label: "Foray",
    standalone: true,
    sourceMod: true,
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [foray] });
  renderLibrary();
  expect(await screen.findByText("Standalone")).toBeInTheDocument();
  expect(screen.getByText("Source mod")).toBeInTheDocument();
  expect(screen.queryByText("Mod")).not.toBeInTheDocument();
});

test("a mod that brings only levels is a level pack", async () => {
  const pack: Profile = {
    ...profile,
    id: "lego",
    modId: "lego",
    label: "Lego Levels",
    levelPack: true,
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [pack] });
  renderLibrary();
  expect(await screen.findByText("Level pack")).toBeInTheDocument();
  expect(screen.queryByText("Mod")).not.toBeInTheDocument();
});

test("a mod that keeps worlds is marked and its card says what Play does", async () => {
  const randomiser: Profile = {
    ...profile,
    id: "rnd",
    modId: "rnd",
    label: "Randomiser",
    worlds: true,
    activeWorld: 3,
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [randomiser] });
  renderLibrary();
  expect(await screen.findByText("Random worlds")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Randomiser: Continue" })).toHaveTextContent(
    "Continue",
  );
});

test("the arrow beside Continue world starts another world or a new one", async () => {
  const randomiser: Profile = {
    ...profile,
    id: "rnd",
    modId: "rnd",
    label: "Randomiser",
    worlds: true,
    activeWorld: 2,
  };
  const world = (id: number, name: string | null, active: boolean) => ({
    id,
    name,
    seed: id * 10,
    options: {},
    createdAt: 1_690_000_000,
    lastPlayedAt: 1_690_000_000 + id,
    favourite: false,
    active,
    saves: 0,
  });
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [randomiser] });
  vi.mocked(commands.profileWorlds).mockResolvedValue({
    status: "ok",
    data: {
      definition: {
        new: { type: "batch", file: "RNDKEEN1.BAT" },
        play: { type: "patch", patcher: "CK1PATCH.EXE", patch: "RNDKEEN1.PAT", args: [] },
        files: ["RNDLV*.CK1", "RNDKEEN1.PAT"],
        seed: { arg: "/SEED", max: 65535, read: null },
        options: [],
      },
      worlds: [world(2, null, true), world(1, "Hard one", false)],
      active: 2,
      lastOptions: {},
    },
  });
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  localStorage.setItem("bloogbase.controlsShown", JSON.stringify(["galaxy"]));
  renderLibrary();
  await userEvent.click(
    await screen.findByRole("button", { name: "More ways to start Randomiser" }),
  );
  await userEvent.click(await screen.findByRole("menuitem", { name: "Hard one" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith(
      "rnd",
      { type: "continue", id: 1 },
      null,
      false,
      null,
      "en",
    ),
  );
  // A seed to choose: the new world asks first, outside the card.
  await userEvent.click(screen.getByRole("button", { name: "More ways to start Randomiser" }));
  await userEvent.click(await screen.findByRole("menuitem", { name: "New world…" }));
  expect(await screen.findByRole("dialog")).toBeInTheDocument();
});

test("coming back from a details page keeps the place and shows the card", async () => {
  const other = { ...profile, id: "other", gameId: "keen4", label: "Other Game" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile, other] });
  const scrolled = vi.fn();
  Element.prototype.scrollIntoView = scrolled;
  // Pages scroll inside the shell's <main>.
  const main = document.body.appendChild(document.createElement("main"));
  const first = renderLibrary(main);
  main.scrollTop = 300;
  await userEvent.click(await screen.findByRole("link", { name: "Other Game" }));
  first.unmount();

  main.scrollTop = 0;
  renderLibrary(main);
  const link = await screen.findByRole("link", { name: "Other Game" });
  await vi.waitFor(() => expect(link).toHaveFocus());
  expect(main.scrollTop).toBe(300);
  expect(scrolled).toHaveBeenCalledTimes(1);
  expect(scrolled.mock.contexts[0]).toHaveAttribute("data-profile-ids", "other");
  main.remove();
});

test("coming back finds a game's card when another version became current", async () => {
  const older = { ...keen5.versions[0], id: "keen5-1.0", label: "v1.0" };
  vi.mocked(commands.listGames).mockResolvedValue([
    { ...keen5, versions: [...keen5.versions, older] },
  ]);
  const other = { ...profile, id: "other", gameId: "keen4", label: "Other Game" };
  const copy = { ...profile, id: "keen5-2", versionId: "keen5-1.0", lastPlayedAt: 1 };
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [profile, other, copy],
  });
  const scrolled = vi.fn();
  Element.prototype.scrollIntoView = scrolled;
  const main = document.body.appendChild(document.createElement("main"));
  const first = renderLibrary(main);
  await userEvent.click(await screen.findByRole("link", { name: keen5.title }));
  first.unmount();

  // The older version was played from its page meanwhile.
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [{ ...copy, lastPlayedAt: 1_800_000_000 }, profile, other],
  });
  renderLibrary(main);
  await screen.findByRole("link", { name: keen5.title });
  await vi.waitFor(() => expect(scrolled).toHaveBeenCalledTimes(1));
  expect(scrolled.mock.contexts[0]).toHaveAttribute("data-profile-ids", "keen5-1 keen5-2");
  main.remove();
});

test("play launches the profile", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  renderLibrary();
  const play = await screen.findByRole("button", { name: `Play ${keen5.title}` });
  await vi.waitFor(() => expect(play).toBeEnabled());
  await userEvent.click(play);
  // The series' first start shows its keys first.
  const dialog = await screen.findByRole("dialog", { name: "How to play Keen 4–6" });
  expect(within(dialog).getByRole("button", { name: "Keyboard" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect(within(dialog).getByRole("checkbox", { name: "Don't show this again" })).toBeChecked();
  expect(commands.launchProfile).not.toHaveBeenCalled();
  await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
  expect(commands.launchProfile).toHaveBeenCalledWith("keen5-1", null, null, false, null, "en");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  // Remembered: the next start goes straight ahead.
  await userEvent.click(play);
  await vi.waitFor(() => expect(commands.launchProfile).toHaveBeenCalledTimes(2));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(localStorage.getItem("bloogbase.controllerControlsShown")).toBeNull();
});

test("with a controller, the first start shows the controller once, apart from the keys", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  vi.mocked(commands.controllerConnected).mockResolvedValue("xbox");
  renderLibrary();
  const play = await screen.findByRole("button", { name: `Play ${keen5.title}` });
  await vi.waitFor(() => expect(play).toBeEnabled());
  await userEvent.click(play);
  const dialog = await screen.findByRole("dialog", { name: "How to play Keen 4–6" });
  expect(within(dialog).getByRole("button", { name: "Controller" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  // Looking at the keys doesn't change what's remembered.
  await userEvent.click(within(dialog).getByRole("button", { name: "Keyboard" }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
  expect(localStorage.getItem("bloogbase.controllerControlsShown")).toBe('["galaxy"]');
  expect(localStorage.getItem("bloogbase.controlsShown")).toBeNull();
  await userEvent.click(play);
  await vi.waitFor(() => expect(commands.launchProfile).toHaveBeenCalledTimes(2));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

  // Without the controller, the keys come once more.
  vi.mocked(commands.controllerConnected).mockResolvedValue(null);
  await userEvent.click(play);
  expect(await screen.findByRole("dialog", { name: "How to play Keen 4–6" })).toBeInTheDocument();
});

test("a controller check that takes too long counts as none", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  vi.mocked(commands.controllerConnected).mockReturnValue(new Promise(() => {}));
  renderLibrary();
  const play = await screen.findByRole("button", { name: `Play ${keen5.title}` });
  await vi.waitFor(() => expect(play).toBeEnabled());
  await userEvent.click(play);
  const dialog = await screen.findByRole("dialog", { name: "How to play Keen 4–6" });
  expect(within(dialog).getByRole("button", { name: "Keyboard" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("the controls come again on the next start when the box is cleared, and cancel starts nothing", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  renderLibrary();
  const play = await screen.findByRole("button", { name: `Play ${keen5.title}` });
  await vi.waitFor(() => expect(play).toBeEnabled());
  await userEvent.click(play);
  await userEvent.click(await screen.findByRole("button", { name: "Cancel" }));
  expect(commands.launchProfile).not.toHaveBeenCalled();
  await userEvent.click(play);
  await userEvent.click(await screen.findByRole("checkbox", { name: "Don't show this again" }));
  await userEvent.click(screen.getByRole("button", { name: "Play" }));
  expect(commands.launchProfile).toHaveBeenCalledTimes(1);
  await userEvent.click(play);
  expect(await screen.findByRole("dialog", { name: "How to play Keen 4–6" })).toBeInTheDocument();
  expect(localStorage.getItem("bloogbase.controlsShown")).toBeNull();
});

test("a game's copies are one card, its versions", async () => {
  localStorage.setItem("bloogbase.controlsShown", JSON.stringify(["galaxy"]));
  const older = { ...keen5.versions[0], id: "keen5-1.0", label: "v1.0" };
  const demo = { ...keen5.versions[0], id: "keen5-demo", label: "Demo", kind: "demo" as const };
  vi.mocked(commands.listGames).mockResolvedValue([
    { ...keen5, versions: [...keen5.versions, older, demo] },
  ]);
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  // The one played last is the game's; the others count along.
  const played = { ...profile, id: "keen5-2", versionId: "keen5-1.0", lastPlayedAt: 1_800_000_000 };
  const unplayed = {
    ...profile,
    id: "keen5-3",
    versionId: "keen5-demo",
    sessionCount: 0,
    playSeconds: 0,
    saveCount: 0,
    lastPlayedAt: null,
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [played, profile, unplayed],
  });
  renderLibrary();
  const card = (await screen.findByRole("heading", { name: keen5.title })).closest("li")!;
  expect(screen.getAllByRole("heading", { name: keen5.title })).toHaveLength(1);
  // The one played is a line leading to the Versions tab, not a badge.
  expect(within(card).getAllByText("v1.0")).toHaveLength(1);
  expect(within(card).getByRole("link", { name: /^Version:\s*v1\.0$/ })).toHaveAttribute(
    "title",
    "All versions",
  );
  // The count leads to the Versions tab, for the mouse.
  expect(within(card).getByText("3 versions").closest("a")).toHaveAttribute(
    "data-show",
    "versions",
  );
  expect(within(card).getByText("Played 2 h 10 min")).toBeInTheDocument();
  // Not all of them in the version played: they lead to the versions.
  expect(within(card).getByText("2 saved games")).toHaveAttribute("data-show", "versions");
  expect(within(card).getByRole("link", { name: keen5.title })).toHaveAttribute(
    "href",
    "/profiles/$profileId",
  );
  // A game, not three, in the status bar.
  expect(within(screen.getByRole("contentinfo")).getByText("1 game")).toBeInTheDocument();

  const play = within(card).getByRole("button", { name: `Play ${keen5.title}` });
  await vi.waitFor(() => expect(play).toBeEnabled());
  await userEvent.click(play);
  expect(commands.launchProfile).toHaveBeenCalledWith("keen5-2", null, null, false, null, "en");
  // The arrow starts the others, in the catalog's order, saying what each
  // is to the player; demos last.
  await userEvent.click(
    within(card).getByRole("button", { name: `Other versions of ${keen5.title}` }),
  );
  const items = await screen.findAllByRole("menuitem");
  expect(items.map((i) => i.textContent)).toEqual(["v1.4 EGA Recommended · 1 saved game", "Demo"]);
  await userEvent.click(items[1]);
  expect(commands.launchProfile).toHaveBeenLastCalledWith("keen5-3", null, null, false, null, "en");
});

test("a game's card is running while any of its versions is", async () => {
  const older = { ...keen5.versions[0], id: "keen5-1.0", label: "v1.0" };
  vi.mocked(commands.listGames).mockResolvedValue([
    { ...keen5, versions: [...keen5.versions, older] },
  ]);
  const copy = {
    ...profile,
    id: "keen5-2",
    versionId: "keen5-1.0",
    lastPlayedAt: 1,
    running: true,
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile, copy] });
  renderLibrary();
  const play = await screen.findByRole("button", { name: `Play ${keen5.title}` });
  expect(play).toHaveTextContent("Running…");
  expect(play).toBeDisabled();
});

test("the search finds a game by any of its versions", async () => {
  const demo = { ...keen5.versions[0], id: "keen5-demo", label: "Demo", kind: "demo" as const };
  vi.mocked(commands.listGames).mockResolvedValue([
    { ...keen5, versions: [...keen5.versions, demo] },
  ]);
  const copy = { ...profile, id: "keen5-2", versionId: "keen5-demo", lastPlayedAt: null };
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [profile, mod, copy],
  });
  renderLibrary();
  await userEvent.type(await screen.findByRole("searchbox", { name: "Search library" }), "demo");
  await vi.waitFor(() =>
    expect(screen.queryByRole("heading", { name: "Aurora Bliss" })).not.toBeInTheDocument(),
  );
  // The game's card, as it is: the current version's.
  const card = screen.getByRole("heading", { name: keen5.title }).closest("li")!;
  expect(within(card).getByText("v1.4 EGA")).toBeInTheDocument();
  await userEvent.clear(screen.getByRole("searchbox", { name: "Search library" }));
});

const waiting: Profile = {
  ...profile,
  id: "galactic",
  installId: null,
  versionId: null,
  modId: "galactic",
  label: "Galactic",
  missingGame: "Commander Keen 5 (v1.4 EGA)",
  missingVersions: [],
};

test("a mod waiting for its game offers to add it instead of Play", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [waiting] });
  renderLibrary();
  expect(await screen.findByText("Needs Commander Keen 5 (v1.4 EGA)")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Play Galactic" })).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "Add game for Galactic" }));
  expect(screen.getByText("offers the store search")).toBeInTheDocument();
});

test("a mod waiting for a shareware episode leads to it in Discover", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [waiting] });
  vi.mocked(commands.freeGames).mockResolvedValueOnce({
    status: "ok",
    data: [{ gameId: "keen5", versionId: "keen5-1.4-ega" }],
  } as never);
  renderLibrary();
  const link = await screen.findByRole("link", { name: "Add game for Galactic" });
  expect(link).toHaveAttribute("href", "/discover");
  expect(link).toHaveTextContent("Add game");
});

test("a mod whose update swaps its files can't be played meanwhile", async () => {
  const mod = (id: string): Profile => ({ ...profile, id, modId: id, label: id });
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [mod("Aurora"), mod("Bliss")],
  });
  vi.mocked(commands.indexMods).mockResolvedValue({
    status: "ok",
    data: [indexed("Aurora", "complete"), indexed("Bliss", "complete")],
  });
  const job = { kind: "mod", received: 0, total: 0, error: null } as const;
  vi.mocked(commands.listJobs).mockResolvedValueOnce([
    { ...job, id: 1, subject: "Aurora", phase: "installing" },
    // Downloading or waiting for the game: still playable.
    { ...job, id: 2, subject: "Bliss", phase: "downloading" },
  ]);
  renderLibrary();
  const aurora = await screen.findByRole("button", { name: "Play Aurora" });
  await vi.waitFor(() => expect(aurora).toHaveTextContent("Updating…"));
  expect(aurora).toBeDisabled();
  const bliss = screen.getByRole("button", { name: "Play Bliss" });
  expect(bliss).toHaveTextContent("Play");
  expect(bliss).toBeEnabled();
});

test("a mod gets its title screen once its game is there", async () => {
  const waiting: Profile = { ...profile, id: "galactic", installId: null, modId: "galactic" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [waiting] });
  const client = renderLibrary();
  await vi.waitFor(() => expect(commands.profileCover).toHaveBeenCalledTimes(1));

  vi.mocked(commands.profileCover).mockResolvedValue({
    status: "ok",
    data: { path: "/covers/galactic.png", scrambled: false },
  });
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [{ ...waiting, installId: "keen5-1" }],
  });
  await client.invalidateQueries({ queryKey: profilesKey });
  await vi.waitFor(() =>
    expect(document.querySelector('img[src^="asset:///covers/galactic.png?v="]')).not.toBeNull(),
  );
});

test("asks for DOSBox when no runtime is installed", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  vi.mocked(commands.runtimeStatus).mockResolvedValue({
    status: "ok",
    data: { ...ready, active: null },
  });
  renderLibrary();
  expect(
    await screen.findByRole("button", { name: "Download DOSBox Staging 0.83.0" }),
  ).toBeInTheDocument();
  expect(screen.getByRole("button", { name: `Play ${keen5.title}` })).toBeDisabled();
});

test("shows a translated error", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "error",
    error: { kind: "noGamesFound", message: "x" },
  });
  renderLibrary();
  expect(await screen.findByRole("alert")).toHaveTextContent("No Commander Keen games");
});

test("sorting by type groups games and mods and is remembered", async () => {
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile] });
  renderLibrary();
  await userEvent.selectOptions(await screen.findByRole("combobox", { name: "Sort" }), "type");
  const games = screen.getByRole("region", { name: "Games" });
  expect(within(games).getByRole("heading", { name: keen5.title })).toBeInTheDocument();
  const mods = screen.getByRole("region", { name: "Mods" });
  expect(within(mods).getByRole("heading", { name: "Aurora Bliss" })).toBeInTheDocument();
  expect(localStorage.getItem("bloogbase.librarySort")).toBe("type");
  localStorage.removeItem("bloogbase.librarySort");
});

test("grouped by game, each group leads to the game's page", async () => {
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile] });
  localStorage.setItem("bloogbase.librarySort", "game");
  renderLibrary();
  await screen.findByRole("region", { name: keen5.title });
  expect(screen.getByRole("link", { name: `Go to the game ${keen5.title}` })).toHaveAttribute(
    "href",
    "/profiles/$profileId",
  );
  localStorage.removeItem("bloogbase.librarySort");
});

test("sorting by series groups the parts of each series", async () => {
  vi.mocked(commands.indexSeries).mockResolvedValue([galaxy]);
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile] });
  localStorage.setItem("bloogbase.librarySort", "series");
  renderLibrary();
  const series = await screen.findByRole("region", { name: "Commander Keen 4–6" });
  expect(
    within(series).getByRole("heading", { name: "The Armageddon Machine" }),
  ).toBeInTheDocument();
  // Below the series' heading, a card names its part alone.
  expect(within(series).getByText("Part 2")).toBeInTheDocument();
  expect(within(series).getAllByText(/Commander Keen 4–6/)).toHaveLength(1);
  // Its page is beside the heading.
  expect(screen.getByRole("link", { name: "Go to the series Commander Keen 4–6" })).toHaveAttribute(
    "href",
    "/series/$seriesId",
  );
  const rest = screen.getByRole("region", { name: "No series" });
  expect(within(rest).getByRole("heading", { name: "Aurora Bliss" })).toBeInTheDocument();
  localStorage.removeItem("bloogbase.librarySort");
});

test("a search keeps the parts of a series together, in order", async () => {
  vi.mocked(commands.indexSeries).mockResolvedValue([galaxy]);
  const keen4: Profile = {
    ...profile,
    id: "keen4",
    gameId: "keen4",
    label: "Secret of the Oracle",
  };
  const mod: Profile = { ...profile, id: "mod", modId: "mod", label: "Keen 4–6 Tribute" };
  // Most recently played first.
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile, mod, keen4] });
  renderLibrary();
  const names = () => screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
  await screen.findByRole("heading", { name: "Keen 4–6 Tribute" });
  const before = names();
  await userEvent.type(screen.getByRole("searchbox", { name: "Search library" }), "keen 4–6");
  await vi.waitFor(() => expect(names()).toEqual([before[2], before[0], before[1]]));
  // Without one, the chosen order.
  await userEvent.clear(screen.getByRole("searchbox", { name: "Search library" }));
  await vi.waitFor(() => expect(names()).toEqual(before));
});

test("a group folds away and stays so, but a search shows what it finds", async () => {
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile] });
  localStorage.setItem("bloogbase.librarySort", "type");
  const { unmount } = renderLibrary();
  const toggle = await screen.findByRole("button", { name: /^Mods/ });
  expect(toggle).toHaveAttribute("aria-expanded", "true");
  await userEvent.click(toggle);
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("heading", { name: "Aurora Bliss" })).not.toBeInTheDocument();
  expect(screen.getByRole("heading", { name: keen5.title })).toBeInTheDocument();
  unmount();

  renderLibrary();
  expect(await screen.findByRole("button", { name: /^Mods/ })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  await userEvent.type(screen.getByRole("searchbox", { name: "Search library" }), "aurora");
  expect(screen.getByRole("heading", { name: "Aurora Bliss" })).toBeInTheDocument();
  await userEvent.clear(screen.getByRole("searchbox", { name: "Search library" }));
  await userEvent.click(screen.getByRole("button", { name: /^Mods/ }));
  expect(screen.getByRole("heading", { name: "Aurora Bliss" })).toBeInTheDocument();
  expect(localStorage.getItem("bloogbase.collapsedGroups")).toBeNull();
  localStorage.removeItem("bloogbase.librarySort");
});

test("all groups fold away and open again at once", async () => {
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile] });
  localStorage.setItem("bloogbase.librarySort", "type");
  renderLibrary();
  await userEvent.click(await screen.findByRole("button", { name: "Collapse all" }));
  expect(screen.getByRole("button", { name: /^Games/ })).toHaveAttribute("aria-expanded", "false");
  expect(screen.getByRole("button", { name: /^Mods/ })).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("heading", { name: keen5.title })).not.toBeInTheDocument();
  // One group opened: "Expand all" only once none is open.
  await userEvent.click(screen.getByRole("button", { name: /^Mods/ }));
  await userEvent.click(screen.getByRole("button", { name: "Collapse all" }));
  await userEvent.click(screen.getByRole("button", { name: "Expand all" }));
  expect(screen.getByRole("heading", { name: keen5.title })).toBeInTheDocument();
  expect(screen.getByRole("heading", { name: "Aurora Bliss" })).toBeInTheDocument();
  expect(localStorage.getItem("bloogbase.collapsedGroups")).toBeNull();
  // A search opens every group anyway: nothing to fold.
  const search = screen.getByRole("searchbox", { name: "Search library" });
  await userEvent.type(search, "keen");
  expect(screen.queryByRole("button", { name: "Collapse all" })).not.toBeInTheDocument();
  await userEvent.clear(search);
  localStorage.removeItem("bloogbase.librarySort");
});

test("ungrouped, there's nothing to fold all at once", async () => {
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile] });
  renderLibrary();
  await screen.findByRole("heading", { name: "Aurora Bliss" });
  expect(screen.queryByRole("button", { name: "Collapse all" })).not.toBeInTheDocument();
});

test("the search filters by name, game and version, and can be cleared", async () => {
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile] });
  renderLibrary();
  const search = await screen.findByRole("searchbox", { name: "Search library" });
  await userEvent.type(search, "aurora");
  expect(screen.getByRole("heading", { name: "Aurora Bliss" })).toBeInTheDocument();
  expect(screen.queryByRole("heading", { name: keen5.title })).not.toBeInTheDocument();
  // The game's short title finds the mod played on it too.
  await userEvent.clear(search);
  await userEvent.type(search, "keen 5");
  expect(screen.getAllByRole("heading", { level: 2 })).toHaveLength(2);
  await userEvent.clear(search);
  await userEvent.type(search, "v1.4 ega");
  expect(screen.getByRole("heading", { name: keen5.title })).toBeInTheDocument();
  await userEvent.clear(search);
  await userEvent.type(search, "vorticon");
  expect(screen.getByText("Nothing in your library matches.")).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Clear search" }));
  expect(search).toHaveValue("");
  expect(screen.getByRole("heading", { name: "Aurora Bliss" })).toBeInTheDocument();
});

test("the search is still there after visiting another page, but not in storage", async () => {
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile] });
  const { unmount } = renderLibrary();
  await userEvent.type(await screen.findByRole("searchbox", { name: "Search library" }), "aurora");
  unmount();

  renderLibrary();
  const search = await screen.findByRole("searchbox", { name: "Search library" });
  expect(search).toHaveValue("aurora");
  expect(screen.queryByRole("heading", { name: keen5.title })).not.toBeInTheDocument();
  expect(JSON.stringify(localStorage)).not.toContain("aurora");
  expect(JSON.stringify(sessionStorage)).not.toContain("aurora");

  await userEvent.clear(search);
  expect(screen.getByRole("heading", { name: keen5.title })).toBeInTheDocument();
});

test("a new game or mod resets the search", async () => {
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  const copy: Profile = { ...profile, id: "copy", label: "Second copy" };
  async function searchThenLeave() {
    const view = renderLibrary();
    await userEvent.type(await screen.findByRole("searchbox", { name: "Search library" }), "keen");
    view.unmount();
  }
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  await searchThenLeave();

  // Nothing new: the search stays.
  const same = renderLibrary();
  const kept = await screen.findByRole("searchbox", { name: "Search library" });
  expect(kept).toHaveValue("keen");
  await userEvent.clear(kept);
  same.unmount();

  await searchThenLeave();
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile] });
  const withMod = renderLibrary();
  expect(await screen.findByRole("searchbox", { name: "Search library" })).toHaveValue("");
  expect(screen.getByRole("heading", { name: "Aurora Bliss" })).toBeInTheDocument();
  withMod.unmount();

  await searchThenLeave();
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile, copy] });
  renderLibrary();
  expect(await screen.findByRole("searchbox", { name: "Search library" })).toHaveValue("");
  expect(screen.getByRole("heading", { name: "Second copy" })).toBeInTheDocument();
});

test("the status bar sums up the library and its disk space", async () => {
  const mod: Profile = { ...profile, id: "aurora", modId: "aurora", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod, profile] });
  renderLibrary();
  const bar = await screen.findByRole("contentinfo");
  expect(within(bar).getByText("1 game")).toBeInTheDocument();
  expect(within(bar).getByText("1 mod")).toBeInTheDocument();
  expect(within(bar).getByText("2 h 10 min played")).toBeInTheDocument();
  expect(within(bar).getByText("2 saved games")).toBeInTheDocument();
  expect(await within(bar).findByText(/42.6 MB used/)).toHaveAttribute(
    "title",
    expect.stringContaining("DOSBox: 40 MB"),
  );
});

test("adding a mod with its game stays in the library and lists both", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  renderLibrary();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Add game or mod" }));
  await user.click(screen.getByRole("button", { name: "mod and game" }));

  const added = await screen.findByRole("dialog", { name: "Added to your library" });
  expect(within(added).getByText("Imported 1 game.")).toBeInTheDocument();
  expect(within(added).getByText("Aurora is ready to play.")).toBeInTheDocument();
  expect(navigate).not.toHaveBeenCalled();
});

test.each([
  ["mod", "aurora"],
  ["one game", "keen5-1"],
])("adding a single %s opens its page", async (pick, profileId) => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  renderLibrary();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Add game or mod" }));
  await user.click(screen.getByRole("button", { name: pick }));
  await vi.waitFor(() =>
    expect(navigate).toHaveBeenCalledWith({ to: "/profiles/$profileId", params: { profileId } }),
  );
});

test("adding several games stays in the library and counts them", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  renderLibrary();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Add game or mod" }));
  await user.click(screen.getByRole("button", { name: "two games" }));
  expect(await screen.findByText("Imported 2 games.")).toBeInTheDocument();
  expect(navigate).not.toHaveBeenCalled();
});

test("the add dialog stops offering the store search once everything sold is here", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  renderLibrary();
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Add game or mod" }));
  expect(screen.getByText("offers the store search")).toBeInTheDocument();
  cleanup();

  const all = ["keen1", "keen2", "keen3", "keen4", "keen5", "kdreams"].map((gameId) => ({
    ...profile,
    id: gameId,
    installId: gameId,
    gameId,
    versionId: null,
  }));
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: all });
  renderLibrary();
  await user.click(await screen.findByRole("button", { name: "Add game or mod" }));
  expect(screen.queryByText("offers the store search")).toBeNull();
});

test("a mod with variants asks which one until the player chose", async () => {
  const hard = {
    id: "hard",
    default: true,
    name: "Hard",
    translations: { de: { name: "Schwer" } },
  };
  const easy = { id: "easy", default: false, name: "Easy", description: "Fewer enemies." };
  const variant = (v: typeof hard | typeof easy) => ({
    description: null,
    translations: {},
    archive: null,
    root: null,
    recipe: null,
    copyToRoot: null,
    files: {},
    cover: null,
    fingerprint: null,
    ...v,
  });
  const mod: Profile = {
    ...profile,
    id: "clouds",
    modId: "clouds",
    label: "Clouds Unseen",
    variantCount: 2,
    activeVariant: variant(easy),
    variantChosen: false,
    levelPack: false,
    newLevels: null,
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod] });
  vi.mocked(commands.listVariants).mockResolvedValue({
    status: "ok",
    data: {
      variants: [
        { variant: variant(hard), active: false, saves: 0, lastPlayedAt: null },
        { variant: variant(easy), active: true, saves: 2, lastPlayedAt: 1_700_000_000 },
      ],
      active: "easy",
      chosen: false,
      sameCovers: true,
    },
  });
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  localStorage.setItem("bloogbase.controlsShown", JSON.stringify(["galaxy"]));
  renderLibrary();
  // The variant played, before what the mod runs on, leading to it in the Variants tab.
  expect(await screen.findByRole("link", { name: /Easy/ })).toHaveAttribute(
    "title",
    "All variants",
  );
  expect(screen.getByText("2 variants").closest("a")).toHaveAttribute("data-show", "variant");
  const play = await screen.findByRole("button", { name: "Play Clouds Unseen" });
  await vi.waitFor(() => expect(play).toBeEnabled());
  await userEvent.click(play);
  const dialog = await screen.findByRole("dialog", { name: "Which variant?" });
  // Played before it had variants: that one is preselected and marked.
  const easyRadio = await within(dialog).findByRole("radio", { name: /Easy/ });
  expect(easyRadio).toBeChecked();
  expect(within(dialog).getByText("Played so far")).toBeInTheDocument();
  // The mod's own default is marked too.
  expect(within(dialog).getByRole("radio", { name: /Hard.*Default/ })).toBeInTheDocument();
  expect(within(dialog).getByText("Fewer enemies.")).toBeInTheDocument();
  // Saves only where there are some.
  expect(within(dialog).getByText("2 saves")).toBeInTheDocument();
  expect(within(dialog).queryByText("0 saves")).not.toBeInTheDocument();
  await userEvent.click(within(dialog).getByRole("radio", { name: /Hard/ }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
  expect(commands.launchProfile).toHaveBeenCalledWith("clouds", null, "hard", false, null, "en");
  localStorage.removeItem("bloogbase.controlsShown");
});

test("once chosen, the arrow beside Play starts the other variants", async () => {
  const variant = (id: string, name: string) => ({
    id,
    default: id === "hard",
    name,
    description: null,
    translations: {},
    archive: null,
    root: null,
    recipe: null,
    copyToRoot: null,
    files: {},
    cover: null,
    fingerprint: null,
  });
  const mod: Profile = {
    ...profile,
    id: "clouds",
    modId: "clouds",
    label: "Clouds Unseen",
    variantCount: 2,
    activeVariant: variant("easy", "Easy"),
    variantChosen: true,
    levelPack: false,
    newLevels: null,
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [mod] });
  vi.mocked(commands.listVariants).mockResolvedValue({
    status: "ok",
    data: {
      variants: [
        { variant: variant("hard", "Hard"), active: false, saves: 0, lastPlayedAt: null },
        { variant: variant("easy", "Easy"), active: true, saves: 2, lastPlayedAt: 1_700_000_000 },
      ],
      active: "easy",
      chosen: true,
      sameCovers: true,
    },
  });
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  localStorage.setItem("bloogbase.controlsShown", JSON.stringify(["galaxy"]));
  renderLibrary();
  await userEvent.click(
    await screen.findByRole("button", { name: "Other variants of Clouds Unseen" }),
  );
  await userEvent.click(await screen.findByRole("menuitem", { name: "Hard" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith("clouds", null, "hard", false, null, "en"),
  );
  // Play itself starts the variant played, without asking.
  await vi.waitFor(() =>
    expect(screen.getByRole("button", { name: "Play Clouds Unseen" })).toBeEnabled(),
  );
  await userEvent.click(screen.getByRole("button", { name: "Play Clouds Unseen" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenLastCalledWith(
      "clouds",
      null,
      null,
      false,
      null,
      "en",
    ),
  );
  expect(screen.queryByRole("dialog")).toBeNull();
  localStorage.removeItem("bloogbase.controlsShown");
});

test("a level pack's card starts its new levels, the arrow all of them", async () => {
  const pack: Profile = {
    ...profile,
    id: "pack",
    modId: "pack",
    label: "The Pack",
    levelPack: true,
    newLevels: { levels: [1], secretExits: [], pogo: false },
  };
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [pack] });
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  localStorage.setItem("bloogbase.controlsShown", JSON.stringify(["galaxy"]));
  localStorage.setItem("bloogbase.newLevelsShown", JSON.stringify(["pack"]));
  renderLibrary();
  const play = await screen.findByRole("button", { name: "Play new levels of The Pack" });
  expect(play).toHaveTextContent("New levels");
  await userEvent.click(play);
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith("pack", null, null, true, null, "en"),
  );
  await userEvent.click(screen.getByRole("button", { name: "More ways to start The Pack" }));
  await userEvent.click(await screen.findByRole("menuitem", { name: "All levels" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenLastCalledWith("pack", null, null, false, null, "en"),
  );
  localStorage.removeItem("bloogbase.controlsShown");
  localStorage.removeItem("bloogbase.newLevelsShown");
});

test("a game of a series shows the series above its own title, leads to it and is found by it", async () => {
  vi.mocked(commands.indexSeries).mockResolvedValue([galaxy]);
  vi.mocked(commands.listProfiles).mockResolvedValue({ status: "ok", data: [profile] });
  renderLibrary();
  const heading = await screen.findByRole("heading", { name: "The Armageddon Machine" });
  const card = heading.closest("article") as HTMLElement;
  expect(
    within(card)
      .getByText(/Commander Keen 4–6/)
      .closest("p"),
  ).toHaveTextContent("Commander Keen 4–6 · 2, Part 2");
  // One line on a card, the name cut short and whole on hover.
  expect(within(card).getByText("Commander Keen 4–6")).toHaveClass("truncate");
  expect(within(card).getByText("Commander Keen 4–6").closest("a")).toHaveAttribute(
    "title",
    "Commander Keen 4–6",
  );
  expect(within(card).getByRole("link", { name: /Commander Keen 4–6/ })).toHaveAttribute(
    "href",
    "/series/$seriesId",
  );

  const search = screen.getByRole("searchbox", { name: "Search library" });
  await userEvent.type(search, "4–6");
  expect(screen.getByRole("heading", { name: "The Armageddon Machine" })).toBeInTheDocument();
  await userEvent.clear(search);
});
