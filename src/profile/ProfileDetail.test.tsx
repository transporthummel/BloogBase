import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  commands,
  type IndexEntry,
  type IndexMod,
  type Install,
  type Mod,
  type Profile,
} from "../bindings";
import { ProfileDetail } from "./ProfilePage";
import { galaxy } from "../test/series";
import { navigate, routerInstance } from "./ProfileDetail.mocks";
import { notePage } from "../shell/navSection";
import {
  aurora,
  backup,
  keen4,
  ok,
  pick,
  profile,
  ready,
  renderDetail,
  shot,
  stubDetail,
} from "./ProfileDetail.fixtures";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));
vi.mock("@tanstack/react-router", async () => (await import("./ProfileDetail.mocks")).router);
vi.mock("@uiw/react-codemirror", async () => (await import("./ProfileDetail.mocks")).codeMirror);
vi.mock("../bindings", async () => (await import("./ProfileDetail.mocks")).bindings());

beforeEach(stubDetail);

test("a mod's page shows its credits, description, links and stats", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([
      {
        ...profile,
        id: "keen4-1",
        modId: "aurora-bliss",
        label: "Aurora Bliss",
        playedOver: { profileId: "lego-keen", name: "Lego Keen" },
      },
    ]),
  );
  const pack: Mod = {
    ...aurora,
    id: "pack",
    name: "Pack",
    extends: "aurora-bliss",
    profileId: "pack",
  };
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora, pack]));
  renderDetail();
  expect(await screen.findByRole("heading", { name: "Aurora Bliss" })).toBeInTheDocument();
  const author = await screen.findByRole("button", { name: "Dave216" });
  expect(author.parentElement).toHaveTextContent(/^by Dave216, Ceilick · Released on May 1, 2012$/);
  // Without a page, a name is plain text.
  expect(screen.queryByRole("button", { name: "Ceilick" })).toBeNull();
  await userEvent.click(author);
  expect(openUrl).toHaveBeenCalledWith("https://keenwiki.shikadi.net/wiki/User:Dave216");
  expect(screen.getByText("A colourful journey.")).toBeInTheDocument();
  // The mods played over it.
  expect(screen.getByText("Played over it:").parentElement).toHaveTextContent(
    /^Played over it: Pack$/,
  );
  expect(screen.getByText("Lego Keen").parentElement).toHaveTextContent(
    `Runs on ${keen4.shortTitle} Unknown version and Lego Keen`,
  );
  await userEvent.click(screen.getByRole("button", { name: "KeenWiki" }));
  expect(openUrl).toHaveBeenCalledWith(aurora.keenwikiUrl);
  await userEvent.click(screen.getByRole("button", { name: "PCKF" }));
  expect(openUrl).toHaveBeenCalledWith(aurora.pckf);
  await userEvent.click(screen.getByRole("button", { name: "Keen: Modding" }));
  expect(openUrl).toHaveBeenCalledWith(aurora.keenmodding);
  await userEvent.click(screen.getByRole("button", { name: "Website" }));
  expect(openUrl).toHaveBeenCalledWith(aurora.homepage);
  // Not in the index yet.
  expect(screen.getByRole("button", { name: "Suggest it for the mod list" })).toBeInTheDocument();
  expect(screen.getByText("Sessions").nextSibling).toHaveTextContent("1");
  vi.mocked(commands.openModFolder).mockResolvedValue(ok(null));
  await pick("Open mod folder");
  expect(commands.openModFolder).toHaveBeenCalledWith("aurora-bliss");
  // The game's folder is on the game's own page.
  await userEvent.click(screen.getByRole("button", { name: "Options" }));
  expect(screen.queryByRole("menuitem", { name: "Open game folder" })).not.toBeInTheDocument();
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

test("a level pack's page says it is one", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([
      { ...profile, id: "keen4-1", modId: "aurora-bliss", label: "Aurora Bliss", levelPack: true },
    ]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  renderDetail();
  expect(await screen.findByText("Level pack")).toBeInTheDocument();
  expect(screen.queryByText("Mod")).not.toBeInTheDocument();
});

test("a game of a series shows the series above its title and in the page's title", async () => {
  vi.mocked(commands.indexSeries).mockResolvedValue([galaxy]);
  renderDetail();
  const title = await screen.findByRole("heading", { level: 1, name: "Secret of the Oracle" });
  // Which of how many, with the parts before and after beside it.
  const line = title.previousElementSibling!;
  expect(line).toHaveTextContent("Commander Keen 4–6 · 1/3, Part 1 of 3");
  expect(
    await within(line as HTMLElement).findByText(/^Next part: The Armageddon Machine/),
  ).toBeInTheDocument();
  expect(document.title).toBe("Commander Keen 4–6: Secret of the Oracle – BloogBase");
});

test("goes back to the series it was opened from, else to the library", async () => {
  vi.mocked(commands.indexSeries).mockResolvedValue([galaxy]);
  renderDetail();
  expect((await screen.findByText("Library")).closest("a")).not.toBeNull();
  cleanup();

  notePage(0, "/series/keen-4-6");
  try {
    renderDetail();
    await userEvent.click(await screen.findByRole("button", { name: "Commander Keen 4–6" }));
    expect(routerInstance.history.back).toHaveBeenCalled();
  } finally {
    notePage(0, "/");
  }
});

test("a game of a series without an episode title keeps its full name", async () => {
  vi.mocked(commands.indexSeries).mockResolvedValue([
    {
      ...galaxy,
      episodes: [{ game: "keen4", title: null, number: "1" }, ...galaxy.episodes.slice(1)],
    },
  ]);
  renderDetail();
  const title = await screen.findByRole("heading", { level: 1, name: keen4.title });
  expect(title.previousElementSibling).toHaveTextContent("Commander Keen 4–6 · 1/3");
  expect(document.title).toBe(`${keen4.title} – BloogBase`);
});

test("a mod's page says it was abandoned", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([{ ...aurora, indexId: "aurora-bliss" }]));
  vi.mocked(commands.indexMods).mockResolvedValue(ok([indexed("aurora-bliss", "abandoned")]));
  renderDetail();
  expect(await screen.findByText("Abandoned")).toHaveClass("text-warning");
});

test("a KeenWiki mod's page says what its page said", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([{ ...aurora, status: "alpha" }]));
  renderDetail();
  expect(await screen.findByText("Alpha")).toBeInTheDocument();
});

test("a mod's page changes the copy of the game it plays on", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  const copy = (id: string, label: string): Install => ({
    id,
    gameId: "keen4",
    versionId: null,
    label,
    source: "folder",
    path: `/games/${id}`,
    addedAt: 1_690_000_000,
  });
  vi.mocked(commands.modInstalls).mockResolvedValue(
    ok([copy("keen4-1", "Keen 4"), copy("keen4-2", "Keen 4 (GOG)")]),
  );
  vi.mocked(commands.setModInstall).mockResolvedValue(ok(null));
  renderDetail();
  // Only offered with more than one copy.
  await vi.waitFor(() => expect(commands.modInstalls).toHaveBeenCalled());
  await pick("Play with another copy…");
  const picker = screen.getByRole("combobox", { name: "Play with" });
  expect(picker).toHaveValue("keen4-1");
  await userEvent.selectOptions(picker, "keen4-2");
  expect(commands.setModInstall).toHaveBeenCalledWith("aurora-bliss", "keen4-2");
});

test("a mod is removed from its page, keeping saves unless unticked", async () => {
  const mine = { ...profile, modId: "aurora-bliss", label: "Aurora Bliss" };
  const others = [{ ...profile, id: "keen5-1", gameId: "keen5" }];
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([mine, ...others]));
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.deleteMod).mockImplementation(async () => {
    vi.mocked(commands.listProfiles).mockResolvedValue(ok(others));
    return { status: "ok", data: null };
  });
  const client = new QueryClient();
  client.setQueryData(["cover", "keen4-1", null], { src: "old.png", scrambled: false });
  client.setQueryData(["cover", "keen5-1", profile.installId], {
    src: "keen5.png",
    scrambled: false,
  });
  vi.mocked(commands.listVideos).mockResolvedValue(
    ok([{ ...shot("video0001.avi", 1), size: 1000, duration: null, thumbnail: null }]),
  );
  renderDetail(client);
  await pick("Remove…");
  const dialog = screen.getByRole("dialog");
  expect(await within(dialog).findByText(/This also deletes 1 video\./)).toBeInTheDocument();
  // They can be copied first.
  vi.mocked(openDialog).mockResolvedValue("C:/Keepers");
  vi.mocked(commands.copyCaptures).mockResolvedValue(
    ok({ files: 1, folders: ["C:/Keepers/Aurora Bliss"] }),
  );
  await userEvent.click(within(dialog).getByRole("button", { name: "Copy to a folder…" }));
  expect(commands.copyCaptures).toHaveBeenCalledWith(["keen4-1"], null, "C:/Keepers");
  // One of each: said in the singular.
  expect(dialog).toHaveTextContent("This also deletes 1 video. Unlike saves, no backup keeps it.");
  expect(await within(dialog).findByText(/^Copied 1 file to:/)).toHaveTextContent(
    "C:/Keepers/Aurora Bliss",
  );
  await userEvent.click(within(dialog).getByRole("checkbox"));
  await userEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  expect(commands.deleteMod).toHaveBeenCalledWith("aurora-bliss", false);
  expect(navigate).toHaveBeenCalledWith({ to: "/" });
  // Installed again, it and the mods played over it, removed with it, get
  // the same ids and must not show the old covers; the others stay.
  await vi.waitFor(() => expect(client.getQueryData(["cover", "keen4-1", null])).toBeUndefined());
  expect(client.getQueryData(["cover", "keen5-1", profile.installId])).toBeDefined();
});

test("without saves, removing asks only about backups that would go", async () => {
  const mine = { ...profile, modId: "aurora-bliss", label: "Aurora Bliss", saveCount: 0 };
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([mine]));
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.deleteMod).mockResolvedValue(ok(null));
  // An automatic backup goes either way: nothing to ask.
  renderDetail();
  await pick("Remove…");
  await vi.waitFor(() => expect(commands.listBackups).toHaveBeenCalled());
  expect(within(screen.getByRole("dialog")).queryByRole("checkbox")).toBeNull();
  // No screenshots or videos, nothing said about them.
  expect(within(screen.getByRole("dialog")).queryByText(/also deletes/)).toBeNull();

  cleanup();
  const manual = { ...backup, id: 8, label: "mine", reason: null, auto: false };
  vi.mocked(commands.listBackups).mockResolvedValue(ok([backup, manual]));
  renderDetail();
  await pick("Remove…");
  const dialog = screen.getByRole("dialog");
  await userEvent.click(await within(dialog).findByRole("checkbox", { name: "Keep the backup" }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  expect(commands.deleteMod).toHaveBeenCalledWith("aurora-bliss", false);
});

test("a mod just installed isn't called missing while the list is fetched again", async () => {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  // The library's list from before the install.
  client.setQueryData(["profiles"], []);
  let resolve!: (v: ReturnType<typeof ok<Profile[]>>) => void;
  vi.mocked(commands.listProfiles).mockReturnValue(new Promise((r) => (resolve = r)));
  void client.invalidateQueries({ queryKey: ["profiles"] });
  renderDetail(client);
  expect(screen.queryByText("This game isn’t in the library any more.")).toBeNull();
  resolve(ok([profile]));
  expect(await screen.findByRole("heading", { name: keen4.title })).toBeInTheDocument();
  expect(screen.queryByText("This game isn’t in the library any more.")).toBeNull();
});

test("a profile that is gone says so", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([]));
  renderDetail();
  expect(await screen.findByText("This game isn’t in the library any more.")).toBeInTheDocument();
});

test("opens at the top, wherever the library was scrolled to", async () => {
  // Pages scroll inside the shell's <main>.
  const main = document.body.appendChild(document.createElement("main"));
  main.scrollTop = 500;
  render(
    <QueryClientProvider client={new QueryClient()}>
      <ProfileDetail profileId="keen4-1" />
    </QueryClientProvider>,
    { container: main },
  );
  expect(main.scrollTop).toBe(0);
  main.remove();
});

test("a mod can be renamed", async () => {
  const mine = { ...profile, modId: "aurora-bliss", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([mine]));
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.renameMod).mockImplementation(async () => {
    vi.mocked(commands.listProfiles).mockResolvedValue(ok([{ ...mine, label: "My Aurora" }]));
    return { status: "ok", data: null };
  });
  renderDetail();
  await pick("Rename…");
  await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("dialog")).toBeNull();

  await pick("Rename…");
  const dialog = screen.getByRole("dialog", { name: "Rename mod" });
  const name = within(dialog).getByRole("textbox", { name: "Name" });
  expect(name).toHaveValue("Aurora Bliss");
  expect(name).toHaveFocus();
  await userEvent.clear(name);
  expect(within(dialog).getByRole("button", { name: "Save" })).toBeDisabled();
  await userEvent.type(name, " My Aurora ");
  await userEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  expect(commands.renameMod).toHaveBeenCalledExactlyOnceWith("aurora-bliss", "My Aurora");
  expect(await screen.findByRole("heading", { name: "My Aurora" })).toBeInTheDocument();
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a mod can be replaced with a local copy, unless it runs", async () => {
  const mine = { ...profile, modId: "aurora-bliss", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([mine]));
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  renderDetail();
  await pick("Replace with a local copy…");
  expect(screen.getByRole("dialog", { name: "Replace with another copy" })).toBeInTheDocument();

  cleanup();
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([{ ...mine, running: true }]));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Options" }));
  expect(screen.getByRole("menuitem", { name: "Replace with a local copy…" })).toBeDisabled();
});

test("a mod from the index can't be renamed or replaced with a local copy", async () => {
  const mine = { ...profile, modId: "aurora-bliss", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([mine]));
  vi.mocked(commands.listMods).mockResolvedValue(ok([{ ...aurora, indexId: "aurora-bliss" }]));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Options" }));
  expect(screen.getByRole("menuitem", { name: "Open mod folder" })).toBeInTheDocument();
  expect(screen.queryByRole("menuitem", { name: "Replace with a local copy…" })).toBeNull();
  expect(screen.queryByRole("menuitem", { name: "Rename…" })).toBeNull();
});

test("a mod's More menu reports that it won't start, once it has been started", async () => {
  const mine = { ...profile, modId: "aurora-bliss", label: "Aurora Bliss" };
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([mine]));
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.modReport).mockResolvedValue(ok("### Mod doesn't start: Aurora Bliss"));
  renderDetail();
  await pick("Mod won’t start?");
  expect(
    await screen.findByRole("dialog", { name: "Report a problem with Aurora Bliss" }),
  ).toBeInTheDocument();
  expect(commands.modReport).toHaveBeenCalledWith("keen4-1");

  cleanup();
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([{ ...mine, sessionCount: 0 }]));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Options" }));
  expect(screen.queryByRole("menuitem", { name: "Mod won’t start?" })).not.toBeInTheDocument();
});

test("a game's page credits id Software, with the version's release date and text", async () => {
  const version = { id: "keen4-1.4-ega", label: "v1.4 EGA", files: {}, shareware: true };
  const demo = { ...version, id: "keen4-demo", label: "Special demo", kind: "demo" as const };
  vi.mocked(commands.listGames).mockResolvedValue([
    {
      ...keen4,
      versions: [
        { ...version, released: "1992-02-27" },
        { ...demo, released: "1991-10" },
      ],
    },
  ]);
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, versionId: "keen4-1.4-ega" }]),
  );
  const { unmount } = renderDetail();
  const developer = await screen.findByRole("button", { name: "id Software" });
  expect(developer.parentElement).toHaveTextContent(/^by id Software · Released on Feb 27, 1992$/);
  await userEvent.click(developer);
  expect(openUrl).toHaveBeenCalledWith("https://www.idsoftware.com");
  expect(screen.getByText("Released on Feb 27, 1992")).toBeInTheDocument();
  expect(screen.getByText(/the Shikadi plan to destroy the galaxy/)).toBeInTheDocument();
  unmount();

  // A demo has its own text.
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([{ ...profile, versionId: "keen4-demo" }]));
  renderDetail();
  expect(await screen.findByText("Released in October 1991")).toBeInTheDocument();
  expect(screen.getByText(/A demo of Goodbye, Galaxy!/)).toBeInTheDocument();
  expect(screen.queryByText(/the Shikadi plan to destroy the galaxy/)).toBeNull();
});

test("a game's page links to KeenWiki and its manual, a demo's only to KeenWiki", async () => {
  const version = { id: "keen6-1.4", label: "v1.4", files: {}, shareware: false };
  const demo = { ...version, id: "keen6-demo", label: "Demo", kind: "demo" as const };
  const keen6 = { ...keen4, id: "keen6", versions: [version, demo] };
  vi.mocked(commands.listGames).mockResolvedValue([keen6, keen4]);
  const show = (gameId: string, versionId: string | null) => {
    cleanup();
    vi.mocked(commands.listProfiles).mockResolvedValue(ok([{ ...profile, gameId, versionId }]));
    renderDetail();
  };
  show("keen6", "keen6-1.4");
  await userEvent.click(await screen.findByRole("button", { name: "KeenWiki" }));
  expect(openUrl).toHaveBeenCalledWith("https://keenwiki.shikadi.net/wiki/Keen_6");
  await userEvent.click(screen.getByRole("button", { name: "Manual (PDF)" }));
  expect(openUrl).toHaveBeenCalledWith(
    "https://files.shikadi.net/keenwiki/documents/keen6_manual.pdf",
  );

  for (const [gameId, versionId] of [
    ["keen6", "keen6-demo"],
    ["keen4", null],
  ] as const) {
    show(gameId, versionId);
    expect(await screen.findByRole("button", { name: "KeenWiki" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Manual (PDF)" })).toBeNull();
  }
});

test("a game's page opens the folder with its files", async () => {
  vi.mocked(commands.openGameFolder).mockResolvedValue(ok(null));
  renderDetail();
  await pick("Open game folder");
  expect(commands.openGameFolder).toHaveBeenCalledWith("keen4-1");
  // No mod folder for a game.
  await userEvent.click(screen.getByRole("button", { name: "Options" }));
  expect(screen.queryByRole("menuitem", { name: "Open mod folder" })).not.toBeInTheDocument();
});

test("a game's page exports it with its saves", async () => {
  vi.mocked(commands.listJobs).mockResolvedValue([]);
  vi.mocked(commands.exportPreview).mockResolvedValue(
    ok({
      kind: "game",
      name: "Commander Keen 4",
      folder: null,
      zip: null,
      free: null,
      saves: 2,
      variants: 0,
      worlds: 0,
      canIncludeGame: false,
      baseMod: null,
      screenshots: 0,
      videos: 0,
      backups: 0,
      autoBackups: 0,
      archives: 0,
      sizes: {
        main: 1000,
        game: 0,
        baseMod: 0,
        captures: 0,
        backups: 0,
        autoBackups: 0,
        archive: 0,
      },
    }),
  );
  renderDetail();
  await pick("Export…");
  expect(await screen.findByRole("dialog", { name: /Export/ })).toBeInTheDocument();
  expect(await screen.findByText("2 saved games")).toBeInTheDocument();
  expect(commands.exportPreview).toHaveBeenCalledWith("keen4-1", null);
});

test("removing a game offers to export it first and comes back after", async () => {
  vi.mocked(commands.listJobs).mockResolvedValue([]);
  vi.mocked(commands.exportPreview).mockResolvedValue(
    ok({
      kind: "game",
      name: "Commander Keen 4",
      folder: null,
      zip: null,
      free: null,
      saves: 2,
      variants: 0,
      worlds: 0,
      canIncludeGame: false,
      baseMod: null,
      screenshots: 0,
      videos: 0,
      backups: 0,
      autoBackups: 0,
      archives: 0,
      sizes: {
        main: 1000,
        game: 0,
        baseMod: 0,
        captures: 0,
        backups: 0,
        autoBackups: 0,
        archive: 0,
      },
    }),
  );
  renderDetail();
  await pick("Remove…");
  await userEvent.click(await screen.findByRole("button", { name: "Export first…" }));
  expect(await screen.findByText("2 saved games")).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(await screen.findByRole("button", { name: "Export first…" })).toBeInTheDocument();
  expect(commands.removeGame).not.toHaveBeenCalled();
});

test("a game is removed from its page, with its mods if asked", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([
      profile,
      { ...profile, id: "aurora-bliss", modId: "aurora-bliss", label: "Aurora Bliss" },
      { ...profile, id: "other", installId: "keen4-2", modId: "other", label: "Other" },
    ]),
  );
  vi.mocked(commands.removeGame).mockImplementation(async () => {
    vi.mocked(commands.listProfiles).mockResolvedValue(
      ok([{ ...profile, id: "other", installId: "keen4-2", modId: "other", label: "Other" }]),
    );
    return { status: "ok", data: null };
  });
  const client = new QueryClient();
  for (const [id, installId] of [
    ["keen4-1", "keen4-1"],
    ["aurora-bliss", "keen4-1"],
    ["other", "keen4-2"],
  ]) {
    client.setQueryData(["cover", id, installId], { src: `${id}.png`, scrambled: false });
  }
  vi.mocked(commands.listScreenshots).mockImplementation(async (id) =>
    ok(id === "keen4-1" ? [shot("image0001.png", 1), shot("image0002.png", 2)] : []),
  );
  vi.mocked(commands.listVideos).mockImplementation(async (id) =>
    ok(
      id === "aurora-bliss"
        ? [{ ...shot("video0001.avi", 1), size: 1000, duration: null, thumbnail: null }]
        : [],
    ),
  );
  renderDetail(client);
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Options" }));
  // The game's own entry, not also the one for a mod.
  expect(screen.getAllByRole("menuitem", { name: "Remove…" })).toHaveLength(1);
  await user.click(screen.getByRole("menuitem", { name: "Remove…" }));
  const dialog = screen.getByRole("dialog");
  // Only the mod on this copy of the game counts.
  const withMods = within(dialog).getByRole("checkbox", {
    name: /^Also remove .+, the mod played on it$/,
  });
  expect(dialog).toHaveTextContent("Otherwise it moves to another copy");
  // Screenshots and videos go without a backup: the game's, and with its
  // mods theirs.
  expect(await within(dialog).findByText(/This also deletes 2 screenshots\./)).toBeInTheDocument();
  await user.click(withMods);
  expect(
    await within(dialog).findByText(/This also deletes 2 screenshots and 1 video\./),
  ).toBeInTheDocument();
  await user.click(within(dialog).getByRole("button", { name: "Remove" }));
  expect(commands.removeGame).toHaveBeenCalledWith("keen4-1", true, true);
  expect(navigate).toHaveBeenCalledWith({ to: "/" });
  // The game and its mod are gone; the other copy's mod keeps its cover.
  await vi.waitFor(() =>
    expect(client.getQueryData(["cover", "keen4-1", "keen4-1"])).toBeUndefined(),
  );
  expect(client.getQueryData(["cover", "aurora-bliss", "keen4-1"])).toBeUndefined();
  expect(client.getQueryData(["cover", "other", "keen4-2"])).toBeDefined();
});

test("without DOSBox, Play is red and says why", async () => {
  vi.mocked(commands.runtimeStatus).mockResolvedValue(ok({ ...ready, active: null }));
  renderDetail();
  const play = await screen.findByRole("button", { name: "DOSBox missing" });
  expect(play).toBeDisabled();
  expect(play.className).toContain("text-danger");
  expect(screen.getByText("BloogBase needs DOSBox Staging to start games.")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Download DOSBox Staging 0.83.0" })).toBeEnabled();
});

test("a mod waiting for its game says which one and can't be played", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([
      {
        ...profile,
        installId: null,
        modId: "aurora-bliss",
        label: "Aurora Bliss",
        missingGame: "Commander Keen 4 (v1.4 EGA)",
        missingVersions: [],
      },
    ]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  renderDetail();
  expect(await screen.findByText("Needs Commander Keen 4 (v1.4 EGA)")).toBeInTheDocument();
  expect(
    screen.getByText("Add Commander Keen 4 (v1.4 EGA) to your library to play this mod."),
  ).toBeInTheDocument();
  // The way to the game stands where Play would.
  expect(screen.getByRole("button", { name: "Add game" })).toBeEnabled();
  expect(screen.queryByRole("button", { name: "Play" })).toBeNull();
  expect(screen.queryByText(/^Runs on/)).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "Options" }));
  // The mod's own entry, not also the one for a game.
  expect(screen.getAllByRole("menuitem", { name: "Remove…" })).toHaveLength(1);

  // Removing it doesn't mention a game that stays.
  await userEvent.click(screen.getByRole("menuitem", { name: "Remove…" }));
  const dialog = screen.getByRole("dialog");
  expect(dialog).toHaveTextContent("The mod’s files are deleted.");
  expect(dialog).not.toHaveTextContent("The game itself stays");
});

const FIND_OWNED = "Find my games on Steam and GOG";

const waiting: Profile = {
  ...profile,
  installId: null,
  versionId: null,
  modId: "aurora-bliss",
  label: "Aurora Bliss",
  missingGame: "Commander Keen 4 (v1.4 EGA)",
  missingVersions: [],
};

test("a mod waiting for a shareware episode leads to the free download", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([waiting]));
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.freeGames).mockResolvedValue(
    ok([{ gameId: "keen4", versionId: "keen4-v14e-sw", setup: true, size: 1, installed: false }]),
  );
  renderDetail();
  expect(await screen.findByText("Get Keen 4 (free)")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Add game" })).toBeNull();
});

test("a mod waiting for any other game opens the add dialog", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([waiting]));
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Add game" }));
  expect(
    screen.getByRole("dialog", { name: "Add Commander Keen 4 (v1.4 EGA)" }),
  ).toBeInTheDocument();
  expect(screen.queryByText(/\(free\)/)).toBeNull();
  expect(screen.getByRole("button", { name: FIND_OWNED })).toBeInTheDocument();
});

test("a mod waiting for Keen 6, which isn't sold, isn't sent to Steam and GOG", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([{ ...keen4, id: "keen6" }]);
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...waiting, gameId: "keen6", missingGame: "Commander Keen 6 (v1.4 EGA)" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Add game" }));
  expect(
    screen.getByRole("dialog", { name: "Add Commander Keen 6 (v1.4 EGA)" }),
  ).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: FIND_OWNED })).toBeNull();
});

test("says that F6 and F9 save and load, or why they don't", async () => {
  vi.mocked(commands.profileQuicksave).mockResolvedValue(ok("patchable"));
  renderDetail();
  expect(await screen.findByText("F6 saves at once, F9 loads that save.")).toBeInTheDocument();
  expect(commands.profileQuicksave).toHaveBeenCalledWith("keen4-1");
  cleanup();

  vi.mocked(commands.profileQuicksave).mockResolvedValue(ok("otherVersion"));
  renderDetail();
  expect(
    await screen.findByText("Quicksave (F6/F9) doesn’t work in this version."),
  ).toBeInTheDocument();
  cleanup();

  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.profileQuicksave).mockResolvedValue(ok("modPatches"));
  renderDetail();
  expect(
    await screen.findByText(/Quicksave \(F6\/F9\) doesn’t work in this mod\./),
  ).toBeInTheDocument();
  const reason = screen.getByText(/The mod’s own changes need the very place/);
  expect(reason).not.toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Why?" }));
  expect(reason).toBeVisible();
});

test("says how Keen 1-3 shoot where the setting or the mod changes it", async () => {
  vi.mocked(commands.profileFiring).mockResolvedValue(ok("patchable"));
  renderDetail();
  await screen.findByRole("heading", { name: keen4.title });
  expect(commands.profileFiring).toHaveBeenCalledWith("keen4-1");
  expect(screen.queryByText(/Space/)).toBeNull();
  cleanup();

  vi.mocked(commands.oneButtonFiring).mockResolvedValue(ok(true));
  renderDetail();
  expect(
    await screen.findByText("Space shoots, Enter opens the status window."),
  ).toBeInTheDocument();
  cleanup();

  // A mod's own one-button firing shows with the setting off too.
  vi.mocked(commands.oneButtonFiring).mockResolvedValue(ok(false));
  vi.mocked(commands.profileFiring).mockResolvedValue(ok("builtIn"));
  renderDetail();
  expect(await screen.findByText("This mod already shoots with Space.")).toBeInTheDocument();
  cleanup();

  // Without a version in the library that has it, the text alone.
  vi.mocked(commands.oneButtonFiring).mockResolvedValue(ok(true));
  vi.mocked(commands.profileFiring).mockResolvedValue(ok("otherVersion"));
  renderDetail();
  expect(
    await screen.findByText("One-button firing doesn’t work in this version."),
  ).toBeInTheDocument();
  cleanup();

  // A mod's note names version 1.31, which every mod can fire in; it's there,
  // but the mod can't go on it.
  const old = { versionId: "keen4-1.31" } as Install;
  vi.mocked(commands.listInstalls).mockResolvedValue(ok([old]));
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  renderDetail();
  const version = await screen.findByText("v1.31");
  expect(version.closest("p")).toHaveTextContent(
    "One-button firing doesn’t work in this mod’s version of the game. It works in v1.31.",
  );
  expect(version.tagName).toBe("SPAN");
  cleanup();

  // Without such a copy, the way to one.
  vi.mocked(commands.listInstalls).mockResolvedValue(ok([]));
  renderDetail();
  const get = await screen.findByText(`${keen4.shortTitle} v1.31`, { selector: "p a" });
  expect(get.closest("p")).toHaveTextContent(
    /in this mod’s version of the game\. For that you need .+ v1\.31\.$/,
  );
});

test("says which machine DOSBox runs as for a mod that needs another", async () => {
  renderDetail();
  await screen.findByRole("heading", { name: keen4.title });
  expect(commands.profileMachine).toHaveBeenCalledWith("keen4-1");
  expect(screen.queryByText(/DOSBox runs as/)).toBeNull();
  cleanup();

  vi.mocked(commands.profileMachine).mockResolvedValue(ok("paradiseSvga"));
  renderDetail();
  expect(await screen.findByText(/DOSBox runs as a Paradise SVGA card/)).toBeInTheDocument();
});

test("the title screen is the picture, else the latest screenshot", async () => {
  vi.mocked(commands.listScreenshots).mockResolvedValue(ok([shot("image0001.png", 1_700_000_000)]));
  const { unmount } = renderDetail();
  expect(
    await screen.findByRole("img", { name: `Screenshot of ${profile.label}` }),
  ).toHaveAttribute("src", "asset:///data/profiles/keen4-1/capture/image0001.png");
  unmount();

  vi.mocked(commands.profileCover).mockResolvedValue(
    ok({ path: "/data/cache/covers/keen4-1.png", scrambled: false }),
  );
  const { container, unmount: unmountCover } = renderDetail();
  await vi.waitFor(() =>
    expect(container.querySelector("img")?.getAttribute("src")).toMatch(
      /^asset:\/\/\/data\/cache\/covers\/keen4-1\.png\?v=\d+$/,
    ),
  );
  expect(screen.queryByText(/graphics files don't fit together/)).toBeNull();
  unmountCover();

  // Scrambled graphics, as in Keen Static, get a warning.
  vi.mocked(commands.profileCover).mockResolvedValue(
    ok({ path: "/data/cache/covers/keen4-1.png", scrambled: true }),
  );
  renderDetail();
  expect(await screen.findByText(/graphics files don't fit together/)).toBeInTheDocument();
});

test("no placeholder flashes up while the title screen is read", async () => {
  let resolve!: (v: ReturnType<typeof ok<{ path: string; scrambled: boolean }>>) => void;
  vi.mocked(commands.profileCover).mockReturnValue(new Promise((r) => (resolve = r)));
  const { container } = renderDetail();
  await screen.findByRole("heading", { name: keen4.title });
  // The placeholder shows the episode number.
  expect(container.querySelector(".font-pixel.text-7xl")).toBeNull();
  resolve(ok({ path: "/data/cache/covers/keen4-1.png", scrambled: false }));
  await vi.waitFor(() =>
    expect(container.querySelector("img")?.getAttribute("src")).toMatch(/keen4-1\.png/),
  );
  expect(container.querySelector(".font-pixel.text-7xl")).toBeNull();
});

test("tabs follow the arrow keys", async () => {
  vi.mocked(commands.listScreenshots).mockResolvedValue(ok([]));
  renderDetail();
  // A game without a README opens on its first tab, the saves, its keys next.
  const saves = await screen.findByRole("tab", { name: /^Saves/ });
  expect(screen.getAllByRole("tab").map((x) => x.textContent)).toEqual([
    "Saves 2",
    "Controls",
    "Screenshots",
    "Videos",
    "Notes",
    "Settings",
  ]);
  expect(saves).toHaveAttribute("aria-selected", "true");
  saves.focus();
  await userEvent.keyboard("{ArrowRight}{ArrowRight}");
  const shots = screen.getByRole("tab", { name: /^Screenshots/ });
  expect(shots).toHaveFocus();
  expect(shots).toHaveAttribute("aria-selected", "true");
  expect(await screen.findByText("No screenshots yet")).toBeInTheDocument();
  await userEvent.keyboard("{End}");
  expect(screen.getByRole("tab", { name: "Settings" })).toHaveFocus();
  await userEvent.keyboard("{ArrowRight}");
  expect(screen.getByRole("tab", { name: /^Saves/ })).toHaveFocus();
});

test("the tabs count saves, screenshots and videos, leaving out none", async () => {
  vi.mocked(commands.listScreenshots).mockResolvedValue(
    ok([shot("image0001.png", 1_700_000_000), shot("image0002.png", 1_700_000_100)]),
  );
  renderDetail();
  expect(await screen.findByRole("tab", { name: "Saves 2" })).toBeInTheDocument();
  expect(await screen.findByRole("tab", { name: "Screenshots 2" })).toBeInTheDocument();
  expect(screen.getByRole("tab", { name: "Videos" })).toBeInTheDocument();
});
