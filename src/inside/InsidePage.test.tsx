import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import {
  commands,
  type Insight,
  type LevelInfo,
  type LevelThumbnail,
  type Mod,
  type Profile,
  type ProfileWorlds,
} from "../bindings";
import i18n from "../i18n";
import { profile } from "../profile/ProfileDetail.fixtures";
import { routerInstance } from "../profile/ProfileDetail.mocks";
import { notePage } from "../shell/navSection";
import { InsidePage } from "./InsidePage";

vi.mock(
  "@tanstack/react-router",
  async () => (await import("../profile/ProfileDetail.mocks")).router,
);
vi.mock("@tauri-apps/api/core", () => ({
  convertFileSrc: (p: string) => `asset://${p}`,
  Channel: class {
    constructor(public onmessage: (message: unknown) => void) {}
  },
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("../bindings", async () => {
  const { bindings } = await import("../profile/ProfileDetail.mocks");
  const mocked = bindings();
  return {
    ...mocked,
    commands: {
      ...mocked.commands,
      profileInsight: vi.fn(),
      insightMap: vi.fn(),
      insightThumbnails: vi.fn(),
      exportLevelPictures: vi.fn(),
      insightTiles: vi.fn(),
      insightGraphics: vi.fn(),
      insightThings: vi.fn(),
      exportThings: vi.fn(),
      insightSound: vi.fn(),
      exportSounds: vi.fn(),
    },
  };
});

const level = (number: number, more: Partial<LevelInfo> = {}): LevelInfo => ({
  number,
  kind: "level",
  name: null,
  entry: null,
  width: 40,
  height: 30,
  change: null,
  offMap: false,
  characters: [],
  playable: false,
  ...more,
});

const empty: Insight = {
  levels: [],
  newTitle: null,
  contents: null,
  files: { graphics: [], sound: [], texts: [], program: [] },
  texts: [],
  patches: 0,
  knownPatches: [],
  otherPatches: 0,
  tool: null,
  parts: [],
};

function open(
  insight: Insight,
  levelPack = false,
  thumbnails: LevelThumbnail[] = [],
  more: Partial<Profile> = {},
) {
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [{ ...profile, modId: "m", levelPack, ...more }],
  });
  vi.mocked(commands.profileInsight).mockResolvedValue({ status: "ok", data: insight });
  vi.mocked(commands.insightThumbnails).mockImplementation(async (_, __, { onmessage }) => {
    thumbnails.forEach(onmessage);
    return { status: "ok", data: thumbnails.length };
  });
  return render(
    <QueryClientProvider client={new QueryClient()}>
      <InsidePage profileId={profile.id} />
    </QueryClientProvider>,
  );
}

/** The picture in the level dialog, once it's there. */
const picture = () =>
  waitFor(() => {
    const img = screen.getByRole("group", { name: "Picture of the level" }).querySelector("img");
    if (!img) throw new Error("no picture");
    return img;
  });

/** Picks an entry of the export menu, once its folder's name is known. */
async function exportFrom(entry: string, menu = "Export") {
  await userEvent.click(await screen.findByRole("button", { name: menu }));
  const item = await screen.findByRole("menuitem", { name: entry });
  await waitFor(() => expect(item).toBeEnabled());
  await userEvent.click(item);
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(commands.insightThings).mockResolvedValue({
    status: "ok",
    data: { enemies: [], items: [], sprites: false, ownNames: false },
  });
});

test("a mod's levels, with what changed", async () => {
  open(
    {
      ...empty,
      levels: [
        level(0, { kind: "worldMap", name: "Shadowlands", change: "changed" }),
        level(1, { name: "The Attic", entry: "Keen climbs up", change: "changed" }),
        level(2, { change: "same" }),
      ],
      newTitle: true,
    },
    true,
  );
  expect(await screen.findByText("2 levels, 1 of them changed")).toBeVisible();
  expect(screen.getByText("Its own world map")).toBeVisible();
  expect(screen.getByText("Its own title screen")).toBeVisible();
  const attic = screen.getByText("The Attic").closest("li")!;
  expect(within(attic).getByText("changed")).toBeVisible();
  expect(within(attic).getByText("Keen climbs up")).toBeVisible();
  // Keen 1-3 have no names.
  expect(screen.getByText("Level 2").closest("li")).toHaveTextContent("unchanged");
  expect(screen.queryByText("The mod has graphics of its own.")).toBeNull();
});

test("levels that are all new aren't marked one by one", async () => {
  const { unmount } = open({
    ...empty,
    levels: [
      level(1, { change: "new" }),
      level(2, { change: "new" }),
      level(81, { kind: "scene", change: "same" }),
    ],
  });
  expect(await screen.findByText("2 levels, all new")).toBeVisible();
  expect(screen.queryByText("new")).toBeNull();
  unmount();
  // None is the game's, but they aren't all the same either.
  open({ ...empty, levels: [level(1, { change: "changed" }), level(2, { change: "new" })] });
  expect(await screen.findByText("2 levels, 1 of them new and 1 changed")).toBeVisible();
  expect(screen.getByText("changed")).toBeVisible();
  expect(screen.getByText("new")).toBeVisible();
});

test("holds the places of enemies and items until they are read", async () => {
  const names = () =>
    within(screen.getByRole("navigation", { name: "Sections of this page" }))
      .getAllByRole("button")
      .map((b) => b.textContent);
  let read!: (things: Awaited<ReturnType<typeof commands.insightThings>>) => void;
  vi.mocked(commands.insightThings).mockReturnValueOnce(new Promise((done) => (read = done)));
  open({ ...empty, levels: [level(1)] });
  await screen.findByRole("heading", { name: "Items" });
  expect(names()).toEqual(["Levels", "Enemies and characters", "Items", "Graphics"]);
  const thing = { look: 0, image: null, points: null, levels: [] };
  read({
    status: "ok",
    data: { enemies: [{ ...thing, id: "Lick" }], items: [], sprites: true, ownNames: false },
  });
  await screen.findByText("Lick");
  // There are none.
  expect(names()).toEqual(["Levels", "Enemies and characters", "Graphics"]);
});

test("a bar jumps to the sections there are", async () => {
  Element.prototype.scrollIntoView = vi.fn();
  window.matchMedia ??= vi.fn(() => ({ matches: false })) as never;
  open({ ...empty, levels: [level(1)], texts: ["Keen wins!"] });
  const bar = await screen.findByRole("navigation", { name: "Sections of this page" });
  await waitFor(() => expect(within(bar).queryByRole("button", { name: "Items" })).toBeNull());
  const names = within(bar).getAllByRole("button");
  expect(names.map((b) => b.textContent)).toEqual(["Levels", "Graphics", "Texts"]);
  expect(names[0]).toHaveAttribute("aria-current", "location");
  names[2].focus();
  await userEvent.keyboard("{Enter}");
  expect(names[2]).toHaveAttribute("aria-current", "location");
  // Keyboards go on from there.
  expect(screen.getByRole("heading", { name: "Texts" })).toHaveFocus();
});

test("whole games in folders are picked in tabs", async () => {
  const dir = (id: string, name: string) => ({ dir: id, name, oldRoot: false, translations: {} });
  open({ ...empty, levels: [level(1, { name: "Keen's" })], parts: ["KEEN", "CRAIG"] }, false, [], {
    saveDirs: [dir("KEEN", "Keen"), dir("CRAIG", "Craig")],
  });
  expect(await screen.findByRole("tab", { name: "Keen", selected: true })).toBeVisible();
  expect(screen.getByText("Keen's")).toBeVisible();
  vi.mocked(commands.profileInsight).mockResolvedValue({
    status: "ok",
    data: { ...empty, levels: [level(1, { name: "Craig's" })], parts: ["KEEN", "CRAIG"] },
  });
  await userEvent.click(screen.getByRole("tab", { name: "Craig" }));
  expect(await screen.findByText("Craig's")).toBeVisible();
  expect(commands.profileInsight).toHaveBeenLastCalledWith(profile.id, "CRAIG");
  await waitFor(() => expect(commands.insightThings).toHaveBeenLastCalledWith(profile.id, "CRAIG"));
});

test("Back goes back to the page it was opened from", async () => {
  notePage(0, `/profiles/${profile.id}`);
  open({ ...empty, levels: [level(1)] });
  await userEvent.click(await screen.findByRole("button", { name: "Back" }));
  expect(routerInstance.history.back).toHaveBeenCalledOnce();
  // Opened from elsewhere, a link leads there.
  notePage(0, "/");
});

test("texts stay folded away until asked for", async () => {
  open({ ...empty, levels: [level(1)], texts: ["Keen wins!"], patches: 3, tool: "Abiathar 2.9" });
  const button = await screen.findByRole("button", { name: /1 text/ });
  // A mod's page doesn't name a game's version.
  expect(screen.getByText("What's inside?")).toBeVisible();
  expect(screen.queryByText("Keen wins!")).toBeNull();
  await userEvent.click(button);
  expect(screen.getByText("Keen wins!")).toBeVisible();
  expect(screen.getByText(/Abiathar 2.9/)).toBeVisible();
});

test("only levels with a name show their number beside it", async () => {
  const levels = [level(1, { name: "Border Village" }), level(81, { kind: "scene" })];
  open({ ...empty, levels });
  const named = await screen.findByText("Border Village");
  expect(named.closest("li")).toHaveTextContent(/^1Border Village/);
  expect(screen.getByText("Ending").closest("li")).not.toHaveTextContent("81");
});

test("further scenes of a Keen 1-3 mod aren't called levels", async () => {
  const scene = { kind: "scene" as const };
  open({ ...empty, levels: [level(1), level(81, scene), level(82, scene), level(83, scene)] });
  const second = await screen.findByText("Another scene 2");
  expect(second.closest("li")).toHaveTextContent("Not a level to play");
  expect(screen.getByText("Another scene 1")).toBeVisible();
  expect(screen.queryByText(/Level 8/)).toBeNull();
});

test("levels show a small picture once it's drawn", async () => {
  const image = "data:image/png;base64,small";
  open({ ...empty, levels: [level(1), level(2)] }, false, [{ number: 2, image }]);
  const second = await screen.findByRole("button", { name: /Level 2/ });
  await waitFor(() => expect(second.querySelector("img")).toHaveAttribute("src", image));
  // One that can't be drawn keeps its place.
  expect(screen.getByRole("button", { name: /Level 1/ }).querySelector("img")).toBeNull();
});

test("small pictures come one by one, the last even after the command is done", async () => {
  open({ ...empty, levels: [level(1), level(2)] });
  let send: (t: LevelThumbnail) => void = () => {};
  let finish: (count: number) => void = () => {};
  vi.mocked(commands.insightThumbnails).mockImplementation((_, __, { onmessage }) => {
    send = onmessage;
    return new Promise((resolve) => {
      finish = (data) => resolve({ status: "ok", data });
    });
  });
  const first = await screen.findByRole("button", { name: /Level 1/ });
  const second = screen.getByRole("button", { name: /Level 2/ });
  const drawing = (button: HTMLElement) => button.querySelector(".animate-pulse") !== null;
  await waitFor(() => expect(drawing(first)).toBe(true));
  act(() => send({ number: 1, image: "data:1" }));
  await waitFor(() => expect(first.querySelector("img")).toHaveAttribute("src", "data:1"));
  expect(drawing(first)).toBe(false);
  expect(drawing(second)).toBe(true);
  await act(async () => finish(2));
  expect(drawing(second)).toBe(true);
  act(() => send({ number: 2, image: "data:2" }));
  await waitFor(() => expect(second.querySelector("img")).toHaveAttribute("src", "data:2"));
  await waitFor(() => expect(drawing(second)).toBe(false));
});

test("the current world is in the heading, with what it was made with", async () => {
  const world = { id: 6, name: "Mine", seed: 666, options: { startammo: 15 } };
  const worlds = (more: object) =>
    vi.mocked(commands.profileWorlds).mockResolvedValue({
      status: "ok",
      data: {
        definition: { options: [{ id: "startammo", type: "number", label: { en: "Ammo" } }] },
        active: 6,
        worlds: [
          { id: 5, name: "Other", seed: 5, options: {} },
          { ...world, ...more },
        ],
      } as unknown as ProfileWorlds,
    });
  const heading = () => screen.findByRole("heading", { level: 1 });
  const shown = { ...empty, levels: [level(1)] };
  worlds({});
  const { unmount } = open(shown, false, [], { label: "Random", worlds: true });
  await waitFor(async () => expect(await heading()).toHaveTextContent("Random (Mine)"));
  expect((await screen.findByText("666")).closest("p")).toHaveTextContent("Seed: 666 · Ammo: 15");
  unmount();
  // Named after its seed, the heading says it already.
  worlds({ name: null });
  open(shown, false, [], { label: "Random", worlds: true });
  await waitFor(async () => expect(await heading()).toHaveTextContent("Random (Seed 666)"));
  expect(await screen.findByText("Ammo: 15")).toBeVisible();
});

test("exports the pictures of all levels into a folder named after the mod", async () => {
  vi.mocked(commands.listMods).mockResolvedValue({
    status: "ok",
    data: [{ id: "m", version: "1.2" } as Mod],
  });
  vi.mocked(commands.profileWorlds).mockResolvedValue({
    status: "ok",
    data: {
      definition: {},
      active: 6,
      worlds: [{ id: 6, name: "Mine", seed: 666, options: {} }],
    } as unknown as ProfileWorlds,
  });
  vi.mocked(commands.exportLevelPictures).mockResolvedValue({
    status: "ok",
    data: { folder: "D:\\Pictures\\Random", levels: 3, missing: 1 },
  });
  const levels = [
    level(1, { name: "The Attic" }),
    level(2),
    level(80, { kind: "worldMap" }),
    level(81, { kind: "scene" }),
    level(90, { kind: "scene" }),
  ];
  open({ ...empty, levels }, false, [{ number: 1, image: "data:x" }], {
    label: "Random",
    worlds: true,
    activeVariant: { id: "easy", name: "Easy" } as Profile["activeVariant"],
  });
  expect(await screen.findByRole("heading", { name: "Random (Easy, Mine)" })).toBeVisible();
  // Calling the folder dialog off exports nothing.
  vi.mocked(openDialog).mockResolvedValueOnce(null);
  await exportFrom("Level pictures…");
  expect(commands.exportLevelPictures).not.toHaveBeenCalled();
  vi.mocked(openDialog).mockResolvedValueOnce("D:\\Pictures");
  await exportFrom("Level pictures…");
  expect(await screen.findByText(/Exported 3 levels to/)).toBeVisible();
  expect(screen.getByText(/can't draw 1 level,/)).toBeVisible();
  vi.mocked(commands.openExportFolder).mockResolvedValue({ status: "ok", data: null });
  await userEvent.click(screen.getByRole("button", { name: "Open folder" }));
  expect(commands.openExportFolder).toHaveBeenCalledWith("D:\\Pictures\\Random");
  expect(commands.exportLevelPictures).toHaveBeenCalledWith(
    profile.id,
    "easy",
    [
      { number: 1, name: "The Attic" },
      { number: 2, name: "Level 2" },
      { number: 80, name: "World map" },
      { number: 81, name: "Ending" },
      { number: 90, name: "Title and menus" },
    ],
    "D:\\Pictures",
    "Random (v1.2, Easy, Seed 666)",
  );
});

test("a game's summary counts what there is", async () => {
  const thing = { look: 0, image: null, points: null, levels: [] };
  vi.mocked(commands.insightThings).mockResolvedValue({
    status: "ok",
    data: { enemies: [{ ...thing, id: "Lick" }], items: [], sprites: true, ownNames: false },
  });
  const sounds = { sounds: { total: 63, own: null }, music: { total: 0, own: null } };
  open(
    { ...empty, levels: [level(1)], sounds: { ...sounds, soundList: [], musicList: [] } },
    false,
    [],
    { modId: null },
  );
  const list = (await screen.findByText("1 enemy or character")).closest("ul")!;
  expect(
    within(list)
      .getAllByRole("listitem")
      .map((l) => l.textContent),
  ).toEqual(["1 level", "1 enemy or character", "63 sounds"]);
});

test("exports have English names in the German app too", async () => {
  await i18n.changeLanguage("de");
  try {
    vi.mocked(commands.listMods).mockResolvedValue({ status: "ok", data: [{ id: "m" } as Mod] });
    vi.mocked(commands.profileWorlds).mockResolvedValue({
      status: "ok",
      data: {
        definition: {},
        active: 2,
        worlds: [{ id: 2, name: null, seed: null, options: {} }],
      } as unknown as ProfileWorlds,
    });
    vi.mocked(commands.exportLevelPictures).mockResolvedValue({
      status: "ok",
      data: { folder: "D:\\K", levels: 1, missing: 0 },
    });
    vi.mocked(commands.exportSounds).mockResolvedValue({
      status: "ok",
      data: { folder: "D:\\K", files: 2 },
    });
    vi.mocked(openDialog).mockResolvedValue("D:\\");
    open(
      {
        ...empty,
        levels: [level(80, { kind: "worldMap" })],
        sounds: {
          sounds: { total: 1, own: null },
          music: { total: 1, own: null },
          soundList: [{ number: 3, id: null, name: null, own: null, adlib: true, speaker: false }],
          musicList: [{ number: 1, title: null, levels: [], own: null, seconds: 13 }],
        },
      },
      false,
      [{ number: 80, image: "data:x" }],
      {
        label: "Random",
        worlds: true,
        activeVariant: {
          id: "easy",
          name: "Easy",
          translations: { de: { name: "Leicht" } },
        } as unknown as Profile["activeVariant"],
      },
    );
    await exportFrom("Levelbilder…", "Exportieren");
    await screen.findByText(/1 Level exportiert nach/);
    expect(vi.mocked(commands.exportLevelPictures).mock.calls[0].slice(2)).toEqual([
      [{ number: 80, name: "World map" }],
      "D:\\",
      "Random (Easy, World 2)",
    ]);
    await exportFrom("Geräusche und Musik…", "Exportieren");
    await screen.findByText(/2 Dateien exportiert nach/);
    expect(vi.mocked(commands.exportSounds).mock.calls[0].slice(2)).toEqual([
      [
        { kind: "music", number: 1, name: "Piece 1", folder: "Music" },
        { kind: "adlib", number: 3, name: "Sound 3", folder: "Sounds (AdLib)" },
      ],
      "D:\\",
      "Random (Easy, World 2) - Sounds and music",
    ]);
  } finally {
    await i18n.changeLanguage("en");
  }
});

test("a game's folder has its version", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([
    { id: "keen4", versions: [{ id: "v14", label: "v1.4 EGA" }] },
  ] as never);
  vi.mocked(commands.exportLevelPictures).mockResolvedValue({
    status: "ok",
    data: { folder: "D:\\K", levels: 1, missing: 0 },
  });
  vi.mocked(openDialog).mockResolvedValueOnce("D:\\");
  open({ ...empty, levels: [level(1)] }, false, [{ number: 1, image: "data:x" }], {
    label: "Commander Keen 4",
    modId: null,
    gameId: "keen4",
    versionId: "v14",
  });
  expect(await screen.findByText("What's inside? · v1.4 EGA")).toBeVisible();
  await exportFrom("Level pictures…");
  await screen.findByText(/Exported 1 level to/);
  expect(vi.mocked(commands.exportLevelPictures).mock.calls[0][4]).toBe(
    "Commander Keen 4 (v1.4 EGA)",
  );
});

test("a level's map opens only when it's picked", async () => {
  vi.mocked(commands.insightMap).mockResolvedValue({
    status: "ok",
    data: "data:image/png;base64,x",
  });
  open({ ...empty, levels: [level(1, { name: "The Attic", entry: "Keen climbs up" })] });
  const card = await screen.findByRole("button", { name: /The Attic/ });
  expect(commands.insightMap).not.toHaveBeenCalled();
  await userEvent.click(card);
  const dialog = screen.getByRole("dialog", { name: "The Attic" });
  const map = await picture();
  // Its size only here; the list has no room for it.
  expect(within(dialog).getByText("Keen climbs up · 40 × 30 tiles")).toBeVisible();
  expect(screen.getAllByText(/40 × 30/)).toHaveLength(1);
  expect(within(dialog).getByText("Level 1")).toBeVisible();
  expect(map).toHaveAttribute("src", "data:image/png;base64,x");
  expect(commands.insightMap).toHaveBeenCalledWith(profile.id, null, 1, "normal");
  expect(within(dialog).getByRole("group", { name: "Picture of the level" })).toHaveFocus();
  const twice = within(dialog).getByRole("button", { name: "Double size" });
  await userEvent.click(twice);
  expect(twice).toHaveAttribute("aria-pressed", "true");
  await userEvent.click(within(dialog).getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("arrows lead from level to level", async () => {
  vi.mocked(commands.insightMap).mockImplementation((_, __, n) =>
    Promise.resolve({ status: "ok", data: n === 2 ? null : `data:image/png;base64,${n}` }),
  );
  open({ ...empty, levels: [level(1), level(2), level(4)] });
  await userEvent.click(await screen.findByRole("button", { name: /Level 1/ }));
  expect(screen.getByRole("button", { name: "Previous level" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  const next = screen.getByRole("button", { name: "Next level" });
  await userEvent.click(next);
  expect(screen.getByRole("dialog", { name: "Level 2" })).toBeVisible();
  expect(screen.getByText("Level 2", { selector: "[aria-live]" })).toHaveAttribute(
    "aria-live",
    "polite",
  );
  // One that can't be drawn doesn't end the way.
  expect(await screen.findByText(/can't draw this level/)).toBeVisible();
  expect(next).toHaveFocus();
  await userEvent.click(next);
  const map = await picture();
  expect(map).toHaveAttribute("src", "data:image/png;base64,4");
  // At the end it keeps the focus and leads nowhere.
  expect(next).toHaveAttribute("aria-disabled", "true");
  await userEvent.click(next);
  expect(next).toHaveFocus();
  expect(screen.getByRole("dialog", { name: "Level 4" })).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Previous level" }));
  expect(screen.getByRole("dialog", { name: "Level 2" })).toBeVisible();
});

test("the arrow keys lead from level to level, unless they move the picture", async () => {
  vi.mocked(commands.insightMap).mockResolvedValue({ status: "ok", data: "data:x" });
  open({ ...empty, levels: [level(1), level(2)] });
  await userEvent.click(await screen.findByRole("button", { name: /Level 1/ }));
  // The picture has the focus.
  await userEvent.keyboard("{ArrowLeft}{ArrowRight}");
  expect(await screen.findByRole("dialog", { name: "Level 2" })).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Original size" }));
  act(() => screen.getByRole("group", { name: "Picture of the level" }).focus());
  await userEvent.keyboard("{ArrowLeft}");
  expect(screen.getByRole("dialog", { name: "Level 2" })).toBeVisible();
  // Page Up and Page Down always do.
  await userEvent.keyboard("{PageUp}");
  expect(screen.getByRole("dialog", { name: "Level 1" })).toBeVisible();
  // Everywhere else they do too.
  act(() => screen.getByRole("button", { name: "Original size" }).focus());
  await userEvent.keyboard("{ArrowRight}");
  expect(screen.getByRole("dialog", { name: "Level 2" })).toBeVisible();
});

test("a click on the whole level enlarges it there", async () => {
  vi.mocked(commands.insightMap).mockResolvedValue({ status: "ok", data: "data:x" });
  open({ ...empty, levels: [level(1)] });
  await userEvent.click(await screen.findByRole("button", { name: /Level 1/ }));
  const box = screen.getByRole("group", { name: "Picture of the level" });
  const img = await picture();
  // 1000 × 500, shown at half its size in the middle of 500 × 450.
  Object.defineProperties(img, { naturalWidth: { value: 1000 }, naturalHeight: { value: 500 } });
  img.getBoundingClientRect = () => new DOMRect(0, 0, 500, 450);
  for (const [name, value] of Object.entries({
    scrollWidth: 1000,
    scrollHeight: 500,
    clientWidth: 500,
    clientHeight: 400,
  }))
    Object.defineProperty(box, name, { value });
  // Beside it nothing happens.
  fireEvent.click(img, { clientX: 250, clientY: 20 });
  expect(screen.getByRole("button", { name: "Whole level" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  fireEvent.click(img, { clientX: 300, clientY: 225 });
  expect(screen.getByRole("button", { name: "Original size" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect([box.scrollLeft, box.scrollTop]).toEqual([350, 50]);
});

test("the levels next to the one shown are drawn ahead", async () => {
  let draw = () => {};
  vi.mocked(commands.insightMap).mockImplementation((_, __, n) => {
    const drawn = { status: "ok" as const, data: `data:image/png;base64,${n}` };
    // The last one takes its time.
    if (n !== 3) return Promise.resolve(drawn);
    return new Promise((resolve) => (draw = () => resolve(drawn)));
  });
  open({ ...empty, levels: [level(1), level(2), level(3), level(4)] });
  await userEvent.click(await screen.findByRole("button", { name: /Level 1/ }));
  await waitFor(() =>
    expect(commands.insightMap).toHaveBeenCalledWith(profile.id, null, 2, "normal"),
  );
  expect(commands.insightMap).toHaveBeenCalledTimes(2);
  const next = screen.getByRole("button", { name: "Next level" });
  await userEvent.click(next);
  expect(await picture()).toHaveAttribute("src", "data:image/png;base64,2");
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).queryByRole("status")).toBeNull();
  await userEvent.click(next);
  // Not there yet: the last one stays, with a sign that it loads.
  expect(within(dialog).getByRole("status")).toBeVisible();
  expect(await picture()).toHaveAttribute("src", "data:image/png;base64,2");
  draw();
  await waitFor(() => expect(within(dialog).queryByRole("status")).toBeNull());
});

test("says when a level can't be drawn", async () => {
  vi.mocked(commands.insightMap).mockResolvedValue({ status: "ok", data: null });
  open({ ...empty, levels: [level(1)] });
  await userEvent.click(await screen.findByRole("button", { name: /Level 1/ }));
  expect(await screen.findByText(/can't draw this level/)).toBeVisible();
});

test("tiles are read when their section opens", async () => {
  vi.mocked(commands.insightTiles).mockResolvedValue({
    status: "ok",
    data: { background: ["data:a", "data:b"], foreground: null },
  });
  open({ ...empty, levels: [level(1)] });
  const button = await screen.findByRole("button", { name: /Tiles the levels/ });
  expect(commands.insightTiles).not.toHaveBeenCalled();
  await userEvent.click(button);
  expect(await screen.findByText("Tiles 1")).toBeVisible();
  expect(screen.getByText("Tiles 2")).toBeVisible();
});

test("shows the sprites a mod has of its own and how many", async () => {
  const sheet = { image: "data:s", shown: 214, total: 374, compared: true };
  vi.mocked(commands.insightGraphics).mockResolvedValue({
    status: "ok",
    data: { sprites: sheet, pictures: { image: null, shown: 0, total: 9, compared: true } },
  });
  open({ ...empty, levels: [level(1)] });
  await userEvent.click(await screen.findByRole("button", { name: /characters and items/ }));
  expect(await screen.findByText(/214 of 374 are the mod's own/)).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: /Pictures and menus/ }));
  expect(await screen.findByText(/All of them are the game's/)).toBeVisible();
});

test("a page that can't be read can be tried again", async () => {
  open(empty);
  vi.mocked(commands.profileInsight).mockResolvedValueOnce({
    status: "error",
    error: { kind: "internal", message: "busy" },
  } as never);
  await userEvent.click(await screen.findByRole("button", { name: "Try again" }));
  expect(await screen.findByText(/can't read the levels/)).toBeVisible();
  expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
});

test("says when the levels can't be read", async () => {
  open(empty);
  expect(await screen.findByText(/can't read the levels/)).toBeVisible();
});

test("how many sounds and pieces of music are a mod's own", async () => {
  open({
    ...empty,
    sounds: {
      sounds: { total: 52, own: 12 },
      music: { total: 6, own: 6 },
      soundList: [],
      musicList: [],
    },
  });
  expect(await screen.findByText("52 sounds, 12 of them the mod's own")).toBeVisible();
  expect(screen.getByText("6 pieces of music, all the mod's own")).toBeVisible();
});

test("a game's sounds, without music in Keen 1", async () => {
  open({
    ...empty,
    sounds: {
      sounds: { total: 63, own: null },
      music: { total: 0, own: null },
      soundList: [],
      musicList: [],
    },
  });
  expect(await screen.findByText("63 sounds")).toBeVisible();
  expect(screen.getByRole("heading", { name: "Sounds" })).toBeVisible();
  expect(screen.queryByText(/music/)).toBeNull();
});

const heard = {
  sounds: { total: 2, own: 1 },
  music: { total: 2, own: 1 },
  soundList: [
    { number: 0, id: null, name: null, own: false, adlib: true, speaker: true },
    { number: 7, id: "burp", name: null, own: true, adlib: false, speaker: true },
  ],
  musicList: [
    { number: 1, title: "Shadowlands", levels: [], own: false, seconds: 21 },
    { number: 2, title: null, levels: [], own: true, seconds: 125 },
  ],
};

test("exports music, and sounds as from each card that has them", async () => {
  vi.mocked(commands.listMods).mockResolvedValue({
    status: "ok",
    data: [{ id: "m", version: "1.2" } as Mod],
  });
  vi.mocked(commands.exportSounds).mockResolvedValue({
    status: "ok",
    data: { folder: "D:\\Sounds\\Random", files: 3 },
  });
  open(
    {
      ...empty,
      sounds: {
        sounds: { total: 2, own: null },
        music: { total: 1, own: null },
        soundList: [
          { number: 0, id: null, name: null, own: null, adlib: true, speaker: true },
          { number: 7, id: null, name: "JUMP", own: null, adlib: false, speaker: false },
        ],
        musicList: [{ number: 1, title: "Ancients", levels: [], own: null, seconds: 13 }],
      },
    },
    false,
    [],
    { label: "Random" },
  );
  vi.mocked(openDialog).mockResolvedValueOnce("D:\\Sounds");
  await exportFrom("Sounds and music…");
  expect(await screen.findByText(/Exported 3 files to/)).toBeVisible();
  expect(commands.exportSounds).toHaveBeenCalledWith(
    profile.id,
    null,
    [
      { kind: "music", number: 1, name: "Ancients", folder: "Music" },
      { kind: "adlib", number: 0, name: "Sound 0", folder: "Sounds (AdLib)" },
      { kind: "speaker", number: 0, name: "Sound 0", folder: "Sounds (PC Speaker)" },
    ],
    "D:\\Sounds",
    "Random (v1.2) - Sounds and music",
  );
});

test("exports pictures of characters and items with English names", async () => {
  await i18n.changeLanguage("de");
  try {
    vi.mocked(commands.listMods).mockResolvedValue({ status: "ok", data: [{ id: "m" } as Mod] });
    const image = "data:image/png;base64,x";
    const levels = [{ level: 1, easy: 1, normal: 1, hard: 1 }];
    const thing = { look: 0, image, points: null, levels };
    vi.mocked(commands.insightThings).mockResolvedValue({
      status: "ok",
      data: {
        enemies: [
          { ...thing, id: "Commander Keen", levels: [] },
          // Without a picture.
          { ...thing, id: "heart", image: null },
        ],
        items: [
          { ...thing, id: "points500", points: 500 },
          { ...thing, id: "points500", points: 500, look: 1 },
          { ...thing, id: "raygun" },
          { ...thing, id: "drop" },
        ],
        sprites: true,
        ownNames: false,
      },
    });
    vi.mocked(commands.exportThings).mockResolvedValue({
      status: "ok",
      data: { folder: "D:\\K", files: 5 },
    });
    vi.mocked(openDialog).mockResolvedValueOnce("D:\\");
    open(empty, false, [], { label: "Random" });
    await exportFrom("Figuren und Gegenstände…", "Exportieren");
    expect(await screen.findByText(/5 Bilder exportiert nach/)).toBeVisible();
    expect(commands.exportThings).toHaveBeenCalledWith(
      profile.id,
      null,
      [
        { id: "Commander Keen", look: 0, name: "Commander Keen", folder: "Enemies and characters" },
        { id: "points500", look: 0, name: "500 points", folder: "Items" },
        { id: "points500", look: 1, name: "500 points", folder: "Items" },
        { id: "raygun", look: 0, name: "Raygun", folder: "Items" },
        { id: "drop", look: 0, name: "Drop", folder: "Items" },
      ],
      "D:\\",
      "Random - Characters and items",
    );
  } finally {
    await i18n.changeLanguage("en");
  }
});

test("music and sounds to listen to, the mod's own first", async () => {
  vi.mocked(commands.insightSound).mockResolvedValue({ status: "ok", data: "x.wav" });
  vi.stubGlobal(
    "AudioContext",
    class {
      resume = () => Promise.resolve();
      close = () => Promise.resolve();
    },
  );
  open({ ...empty, sounds: heard });
  const own = await screen.findByRole("list", { name: "Music: The mod's own" });
  expect(within(own).getByRole("listitem")).toHaveTextContent(/Piece 2.*2:05/);
  const games = screen.getByRole("list", { name: "Music: From the game" });
  const row = within(games).getByRole("listitem");
  expect(row).toHaveTextContent(/Shadowlands.*0:21/);
  expect(own.compareDocumentPosition(games)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  vi.mocked(commands.insightSound).mockReturnValueOnce(new Promise(() => {}));
  await userEvent.click(screen.getByRole("button", { name: "Play: Shadowlands" }));
  expect(commands.insightSound).toHaveBeenLastCalledWith(profile.id, null, "music", 1);

  // It stays in reach while the page scrolls.
  const bar = screen.getByRole("region", { name: "Now playing" });
  expect(bar).toHaveTextContent(/Shadowlands.*0:21/);
  await userEvent.click(within(bar).getByRole("button", { name: "Stop the music" }));
  expect(screen.queryByRole("region", { name: "Now playing" })).toBeNull();

  // A failure shows with the piece, not above the list.
  await userEvent.click(screen.getByRole("button", { name: "Play: Shadowlands" }));
  expect((await screen.findByRole("alert")).closest("li")).toBe(row);

  // Open from the start, as one is the mod's own. The AdLib card doesn't play
  // it, the PC speaker does.
  expect(screen.getByRole("button", { name: "Play: Dopefish burps" })).toBeDisabled();
  await userEvent.click(screen.getByRole("button", { name: "Play: Sound 0" }));
  expect(commands.insightSound).toHaveBeenLastCalledWith(profile.id, null, "adlib", 0);
  await userEvent.click(screen.getByRole("button", { name: "PC speaker (in the computer)" }));
  await userEvent.click(screen.getByRole("button", { name: "Play: Dopefish burps" }));
  expect(commands.insightSound).toHaveBeenLastCalledWith(profile.id, null, "speaker", 7);
});

test("music of a Keen 1-3 mod by its file, with its levels", async () => {
  const levels = [
    { level: 2, note: "Carrot Village" },
    { level: 80, note: null },
  ];
  open({
    ...empty,
    sounds: {
      sounds: { total: 1, own: 0 },
      music: { total: 1, own: 1 },
      soundList: [
        { number: 6, id: null, name: "KEENJUMPSND", own: false, adlib: false, speaker: true },
      ],
      musicList: [{ number: 1, title: "mst02", levels, own: true, seconds: 60 }],
    },
  });
  expect(await screen.findByText("Level 2 (Carrot Village) · World map")).toBeVisible();
  // Its patch file may say nothing about sound.
  expect(screen.getByText("Its own sounds or music")).toBeVisible();
  // Folded, as none is the mod's own.
  const fold = screen.getByRole("button", { name: "Listen to the sounds" });
  expect(fold).toHaveAttribute("aria-expanded", "false");
  await userEvent.click(fold);
  // Only the PC speaker plays them: nothing to choose.
  expect(screen.queryByRole("button", { name: /AdLib/ })).toBeNull();
  expect(screen.getByRole("button", { name: "Play: Jump" })).toBeEnabled();
});

test("a game's sounds are open from the start", async () => {
  open(
    {
      ...empty,
      sounds: {
        sounds: { total: 1, own: null },
        music: { total: 0, own: null },
        soundList: [
          { number: 6, id: null, name: "KEENJUMPSND", own: null, adlib: false, speaker: true },
        ],
        musicList: [],
      },
    },
    false,
    [],
    { modId: null },
  );
  const jump = await screen.findByRole("button", { name: "Play: Jump" });
  // What the file calls it stays below.
  expect(jump).toHaveTextContent(/^JumpKEENJUMPSND$/);
});

test("says what sounds without names in the files are for, and folds away mere numbers", async () => {
  const sound = { name: null, own: null, adlib: true, speaker: true };
  const openWith = (ids: (string | null)[]) =>
    open(
      {
        ...empty,
        sounds: {
          sounds: { total: ids.length, own: null },
          music: { total: 0, own: null },
          soundList: ids.map((id, number) => ({ ...sound, number, id })),
          musicList: [],
        },
      },
      false,
      [],
      { modId: null },
    );
  const { unmount } = openWith(["burp", null]);
  expect(await screen.findByRole("button", { name: "Play: Dopefish burps" })).toBeVisible();
  expect(screen.getByRole("button", { name: "Play: Sound 1" })).toBeVisible();
  unmount();
  openWith([null, null]);
  const fold = await screen.findByRole("button", { name: "Listen to the sounds" });
  expect(fold).toHaveAttribute("aria-expanded", "false");
});

test("enemies and items in all levels and in one", async () => {
  const at = (level: number, easy: number, normal = easy, hard = normal) => ({
    level,
    easy,
    normal,
    hard,
  });
  vi.mocked(commands.insightThings).mockResolvedValue({
    status: "ok",
    data: {
      enemies: [
        { id: "Commander Keen", look: 0, image: "data:keen", points: null, levels: [] },
        {
          id: "Lick",
          look: 0,
          image: "data:lick",
          points: null,
          levels: [at(1, 1, 2, 4), at(2, 0, 1, 1)],
        },
      ],
      items: [
        { id: "points100", look: 0, image: null, points: 300, levels: [at(2, 7)] },
        { id: "points100", look: 1, image: null, points: 300, levels: [at(2, 4)] },
        { id: "raygun", look: 0, image: null, points: null, levels: [at(2, 3)] },
      ],
      sprites: true,
      ownNames: false,
    },
  });
  vi.mocked(commands.insightMap).mockResolvedValue({ status: "ok", data: null });
  open({ ...empty, levels: [level(1), level(2)] });
  const lick = (await screen.findByText("Lick")).closest("li")!;
  const keen = screen.getByText("Commander Keen").closest("li")!;
  expect(keen).toHaveTextContent(/^Commander KeenThe player$/);
  expect(lick).toHaveTextContent("Easy 1 · Normal 3 · Hard 5");
  expect(screen.getByText(/names of the original game/)).toBeVisible();
  expect(lick).toHaveTextContent("in 2 levels");
  // As the mod has the points.
  const [points, others] = screen.getAllByText("300 points").map((e) => e.closest("li"));
  expect(points).toHaveTextContent("7 in all");
  // Others of the mod's that give as many.
  expect(others).toHaveTextContent("4 in all");
  await userEvent.click(screen.getByRole("button", { name: /Level 1/ }));
  const here = await screen.findByRole("list", { name: "In this level" });
  expect(within(here).getAllByRole("listitem")).toHaveLength(1);
  expect(here).toHaveTextContent(/^2$/);
  // The name isn't just a tooltip, which needs a mouse.
  await userEvent.click(screen.getByRole("button", { name: "Show names" }));
  expect(here).toHaveTextContent(/^Lick2$/);
  await userEvent.click(screen.getByRole("button", { name: "Next level" }));
  expect(within(here).getByText("Raygun")).toBeVisible();
});

test("names of the mod's own aren't said to be the original game's", async () => {
  vi.mocked(commands.insightThings).mockResolvedValue({
    status: "ok",
    data: {
      enemies: [{ id: "Larvac", look: 0, image: null, points: null, levels: [] }],
      items: [],
      sprites: true,
      ownNames: true,
    },
  });
  open({ ...empty, levels: [level(1)] });
  expect(await screen.findByText("Larvac")).toBeVisible();
  expect(screen.queryByText(/names of the original game/)).toBeNull();
});

test("a level the world map doesn't lead to", async () => {
  open({ ...empty, levels: [level(1), level(2, { offMap: true })] });
  expect(await screen.findByText(/2 levels.* \(1 not on the world map\)/)).toBeVisible();
  expect(await screen.findByRole("button", { name: /Level 2/ })).toHaveTextContent(
    "not on the world map",
  );
  expect(screen.getByRole("button", { name: /Level 1/ })).not.toHaveTextContent("not on");
});

/** A level dialog whose levels have a Lick, as `more` says of the profile. */
async function openLevel(more: Partial<Profile>, sprites = true) {
  const places = [
    { level: 1, easy: 1, normal: 2, hard: 3 },
    { level: 2, easy: 0, normal: 0, hard: 1 },
  ];
  vi.mocked(commands.insightThings).mockResolvedValue({
    status: "ok",
    data: {
      enemies: [{ id: "Lick", look: 0, image: null, points: null, levels: places }],
      items: [],
      sprites,
      ownNames: false,
    },
  });
  vi.mocked(commands.insightMap).mockImplementation((_, __, n, view) =>
    Promise.resolve({ status: "ok", data: `data:${n}-${view}` }),
  );
  open({ ...empty, levels: [level(1), level(2)] }, false, [], more);
  await screen.findByText("Lick");
  await userEvent.click(screen.getByRole("button", { name: /Level 1/ }));
}

test("a level on a difficulty in Keen 4-6, at first on normal", async () => {
  await openLevel({ gameId: "keen4" });
  const choice = screen.getByRole("combobox", { name: "Characters" });
  expect(
    within(choice)
      .getAllByRole("option")
      .map((o) => o.textContent),
  ).toEqual(["None", "On Easy", "On Normal", "On Hard"]);
  expect(await picture()).toHaveAttribute("src", "data:1-normal");
  await userEvent.selectOptions(choice, "On Hard");
  const shows = async (name: string, src: string) => {
    expect(screen.getByRole("dialog", { name })).toBeVisible();
    await waitFor(async () => expect(await picture()).toHaveAttribute("src", src));
  };
  await shows("Level 1", "data:1-hard");
  const here = screen.getByRole("list", { name: "In this level" });
  expect(here).toHaveTextContent("Lick3");
  // It stays for the other levels, and when the dialog opens again.
  await userEvent.click(screen.getByRole("button", { name: "Next level" }));
  await shows("Level 2", "data:2-hard");
  await userEvent.click(screen.getByRole("button", { name: "Close" }));
  await userEvent.click(screen.getByRole("button", { name: /Level 1/ }));
  await shows("Level 1", "data:1-hard");
  await userEvent.selectOptions(screen.getByRole("combobox"), "None");
  await shows("Level 1", "data:1-null");
  expect(screen.getByRole("list", { name: "In this level" })).toHaveTextContent("Lick1–3");
});

test("an enemy that isn't there on a difficulty isn't listed for it", async () => {
  await openLevel({ gameId: "keen4" });
  await userEvent.click(screen.getByRole("button", { name: "Next level" }));
  const here = screen.getByRole("list", { name: "In this level" });
  expect(here).not.toHaveTextContent("Lick");
  await userEvent.selectOptions(screen.getByRole("combobox"), "On Hard");
  expect(here).toHaveTextContent("Lick1");
});

test("Keen 1-3 are the same on every difficulty", async () => {
  await openLevel({ gameId: "keen1" });
  const options = within(screen.getByRole("combobox", { name: "Characters" })).getAllByRole(
    "option",
  );
  expect(options.map((o) => o.textContent)).toEqual(["None", "All"]);
});

test("no choice where there are no known sprites", async () => {
  await openLevel({ gameId: "keen4" }, false);
  expect(screen.queryByRole("combobox")).toBeNull();
  expect(screen.getByRole("list", { name: "In this level" })).toHaveTextContent("Lick1–3");
});

test("the known patches lead to KeenWiki, the others are counted", async () => {
  const url = "https://keenwiki.shikadi.net/wiki/Patch:Dopefish";
  open({
    ...empty,
    patches: 7,
    knownPatches: [
      { name: { en: "The Dopefish never eats Keen", de: "Der Dopefish frisst Keen nie" }, url },
    ],
    otherPatches: 4,
  });
  const known = await screen.findByRole("list", { name: "Known changes to the program" });
  await userEvent.click(
    within(known).getByRole("button", { name: "The Dopefish never eats Keen" }),
  );
  expect(openUrl).toHaveBeenCalledWith(url);
  expect(screen.getByText(/^Plus 4 changes/)).toBeInTheDocument();
  expect(screen.queryByText(/in 7 places/)).toBeNull();
});

test("says that levels can't be started where none can", async () => {
  const { unmount } = open({ ...empty, levels: [level(1)] });
  expect(await screen.findByText("Single levels can't be started here.")).toBeVisible();
  unmount();
  open({ ...empty, levels: [level(1), level(2, { playable: true })] });
  await screen.findByText("Level 2");
  expect(screen.queryByText("Single levels can't be started here.")).toBeNull();
});

test("a level starts on its own, on the difficulty picked", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([]);
  vi.mocked(commands.runtimeStatus).mockResolvedValue({
    status: "ok",
    data: { active: { version: "0.83" } },
  } as never);
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  vi.mocked(commands.insightMap).mockResolvedValue({ status: "ok", data: "data:x" });
  vi.mocked(commands.insightThings).mockResolvedValue({
    status: "ok",
    data: { enemies: [], items: [], sprites: true, ownNames: false },
  });
  const levels = [
    level(0, { kind: "worldMap", name: "Shadowlands" }),
    level(1, { name: "Border Village", playable: true }),
    level(19, { kind: "scene", name: "HighScores", playable: true }),
  ];
  open({ ...empty, levels }, false, [], { gameId: "keen4", modId: null });
  const play = await screen.findByRole("button", { name: "Play level: Border Village" });
  await waitFor(() => expect(play).toBeEnabled());
  expect(screen.getByText(/or play it right away/)).toBeVisible();
  expect(screen.queryByRole("button", { name: /Play level: Shadowlands/ })).toBeNull();
  // The high scores too, which then aren't called no level to play.
  expect(screen.getByRole("button", { name: "Play level: HighScores" })).toBeEnabled();
  expect(screen.queryByText(/Not a level to play/)).toBeNull();
  await userEvent.click(play);
  let dialog = await screen.findByRole("dialog", { name: "Play level: Border Village" });
  expect(within(dialog).getByRole("radio", { name: "Normal" })).toBeChecked();
  await userEvent.click(within(dialog).getByRole("radio", { name: "Hard" }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
  const started = (difficulty: string) =>
    expect(commands.launchProfile).toHaveBeenLastCalledWith(
      profile.id,
      null,
      null,
      true,
      { level: 1, part: null, difficulty },
      expect.anything(),
    );
  await waitFor(() => started("hard"));

  // From its map: as hard as it's shown there.
  await userEvent.click(screen.getByRole("button", { name: /^1?\s*Border Village/ }));
  dialog = await screen.findByRole("dialog", { name: "Border Village" });
  await userEvent.selectOptions(await within(dialog).findByLabelText("Characters"), "easy");
  const fromMap = within(dialog).getByRole("button", { name: "Play level" });
  await waitFor(() => expect(fromMap).toBeEnabled());
  await userEvent.click(fromMap);
  // What the picture shows has no say in it: the one played last is picked.
  expect(await screen.findByRole("radio", { name: "Hard" })).toBeChecked();
  // Called off, the map is still there.
  await userEvent.keyboard("{Escape}");
  expect(screen.queryByRole("radio")).toBeNull();
  expect(screen.getByRole("dialog", { name: "Border Village" })).toBe(dialog);
  expect(fromMap).toHaveFocus();
  await userEvent.click(fromMap);
  await userEvent.click(await screen.findByRole("radio", { name: "Easy" }));
  await userEvent.keyboard("{Enter}");
  await waitFor(() => started("easy"));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a Keen 1 level starts with the pogo or without", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([]);
  vi.mocked(commands.runtimeStatus).mockResolvedValue({
    status: "ok",
    data: { active: { version: "0.83" } },
  } as never);
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  open({ ...empty, levels: [level(5, { playable: true })] }, false, [], {
    gameId: "keen1",
    modId: null,
  });
  const play = await screen.findByRole("button", { name: "Play level: Level 5" });
  await waitFor(() => expect(play).toBeEnabled());
  for (const pogo of [true, false]) {
    await userEvent.click(play);
    const dialog = await screen.findByRole("dialog", { name: "Play level: Level 5" });
    expect(within(dialog).queryByRole("radio")).toBeNull();
    const box = within(dialog).getByRole("checkbox", { name: "With the pogo stick" });
    expect(box).toBeChecked();
    if (!pogo) await userEvent.click(box);
    await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
    await waitFor(() =>
      expect(commands.launchProfile).toHaveBeenLastCalledWith(
        profile.id,
        null,
        null,
        true,
        { level: 5, part: null, pogo },
        expect.anything(),
      ),
    );
    await waitFor(() => expect(play).toBeEnabled());
  }
});

test("a level starts as the character picked, of those who can play it", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([]);
  vi.mocked(commands.runtimeStatus).mockResolvedValue({
    status: "ok",
    data: { active: { version: "0.83" } },
  } as never);
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  const levels = [
    level(1, { playable: true, characters: ["Keen", "Rick"] }),
    level(8, { playable: true, characters: ["Keen"] }),
  ];
  open({ ...empty, levels }, false, [], { gameId: "keen6" });
  const start = async (n: number, pick?: string) => {
    const play = await screen.findByRole("button", { name: `Play level: Level ${n}` });
    await waitFor(() => expect(play).toBeEnabled());
    await userEvent.click(play);
    const dialog = await screen.findByRole("dialog", { name: `Play level: Level ${n}` });
    if (pick) await userEvent.click(within(dialog).getByRole("radio", { name: pick }));
    return dialog;
  };
  const started = async (dialog: HTMLElement, level: number, character: string) => {
    await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
    await waitFor(() =>
      expect(commands.launchProfile).toHaveBeenLastCalledWith(
        profile.id,
        null,
        null,
        true,
        { level, part: null, difficulty: "normal", character },
        expect.anything(),
      ),
    );
  };
  let dialog = await start(1);
  expect(within(dialog).getByRole("radio", { name: "Keen" })).toBeChecked();
  await started(dialog, 1, "Keen");
  await started(await start(1, "Rick"), 1, "Rick");
  // Not Rick's: nothing to pick.
  dialog = await start(8);
  expect(within(dialog).queryByRole("radio", { name: "Keen" })).toBeNull();
  expect(within(dialog).getByText("Keen plays this level.")).toBeInTheDocument();
  await started(dialog, 8, "Keen");
  // From its map too.
  await userEvent.click(screen.getByRole("button", { name: /^Level 1/ }));
  const map = await screen.findByRole("dialog", { name: "Level 1" });
  const fromMap = within(map).getByRole("button", { name: "Play level" });
  await waitFor(() => expect(fromMap).toBeEnabled());
  await userEvent.click(fromMap);
  expect(await screen.findByRole("radio", { name: "Rick" })).toBeChecked();
  // Called off, the map is still there.
  await userEvent.keyboard("{Escape}");
  expect(screen.queryByRole("radio")).toBeNull();
  expect(screen.getByRole("dialog", { name: "Level 1" })).toBe(map);
  expect(fromMap).toHaveFocus();
  await userEvent.keyboard("{Escape}");
  // Rick again where he can.
  dialog = await start(1);
  expect(within(dialog).getByRole("radio", { name: "Rick" })).toBeChecked();
});

test("a Keen Dreams level starts on the difficulty picked", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([]);
  vi.mocked(commands.runtimeStatus).mockResolvedValue({
    status: "ok",
    data: { active: { version: "0.83" } },
  } as never);
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  open({ ...empty, levels: [level(5, { playable: true })] }, false, [], {
    gameId: "kdreams",
    modId: null,
  });
  const play = await screen.findByRole("button", { name: "Play level: Level 5" });
  await waitFor(() => expect(play).toBeEnabled());
  await userEvent.click(play);
  const dialog = await screen.findByRole("dialog", { name: "Play level: Level 5" });
  expect(within(dialog).queryByRole("checkbox")).toBeNull();
  await userEvent.click(within(dialog).getByRole("radio", { name: "Hard" }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
  await waitFor(() =>
    expect(commands.launchProfile).toHaveBeenLastCalledWith(
      profile.id,
      null,
      null,
      true,
      { level: 5, part: null, difficulty: "hard" },
      expect.anything(),
    ),
  );
});

test("a Keen 3 level starts at once", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([]);
  vi.mocked(commands.runtimeStatus).mockResolvedValue({
    status: "ok",
    data: { active: { version: "0.83" } },
  } as never);
  vi.mocked(commands.launchProfile).mockResolvedValue({ status: "ok", data: null });
  open({ ...empty, levels: [level(5, { playable: true })] }, false, [], {
    gameId: "keen3",
    modId: null,
  });
  const play = await screen.findByRole("button", { name: "Play level: Level 5" });
  await waitFor(() => expect(play).toBeEnabled());
  expect(play).not.toHaveAttribute("aria-haspopup");
  await userEvent.click(play);
  await waitFor(() =>
    expect(commands.launchProfile).toHaveBeenLastCalledWith(
      profile.id,
      null,
      null,
      true,
      { level: 5, part: null },
      expect.anything(),
    ),
  );
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("says beside a level why it didn't start", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([]);
  vi.mocked(commands.runtimeStatus).mockResolvedValue({
    status: "ok",
    data: { active: { version: "0.83" } },
  } as never);
  vi.mocked(commands.launchProfile).mockResolvedValue({
    status: "error",
    error: { code: "levelNotPlayable", message: "" },
  } as never);
  const levels = [level(5, { playable: true }), level(6, { playable: true })];
  open({ ...empty, levels }, false, [], { gameId: "keen3", modId: null });
  const play = await screen.findByRole("button", { name: "Play level: Level 6" });
  await waitFor(() => expect(play).toBeEnabled());
  await userEvent.click(play);
  const error = await screen.findByRole("alert");
  expect(error.closest("li")).toBe(play.closest("li"));
});

test("no level starts while the game runs", async () => {
  open({ ...empty, levels: [level(1, { playable: true })] }, false, [], { running: true });
  expect(await screen.findByRole("button", { name: "Play level: Level 1" })).toBeDisabled();
  expect(screen.getByText(/once the game that's running has ended/)).toBeVisible();
  // Over the page too, where its button is.
  await userEvent.click(screen.getByRole("button", { name: /^Level 1/ }));
  const dialog = screen.getByRole("dialog", { name: "Level 1" });
  expect(within(dialog).getByRole("button", { name: "Play level" })).toBeDisabled();
  expect(within(dialog).getByText(/once the game that's running has ended/)).toBeVisible();
});

test("says that levels need DOSBox, with the button to get it", async () => {
  vi.mocked(commands.runtimeStatus).mockResolvedValue({
    status: "ok",
    data: { active: null, downloadAvailable: true, pinnedVersion: "0.83" },
  } as never);
  open({ ...empty, levels: [level(1, { playable: true })] });
  expect(await screen.findByText(/needs DOSBox Staging/)).toBeVisible();
  expect(screen.getByRole("button", { name: "Download DOSBox Staging 0.83" })).toBeEnabled();
});
