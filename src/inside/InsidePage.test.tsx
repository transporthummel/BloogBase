import { openUrl } from "@tauri-apps/plugin-opener";
import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands, type LevelThumbnail, type ProfileWorlds } from "../bindings";
import { profile } from "../profile/ProfileDetail.fixtures";
import { routerInstance } from "../profile/ProfileDetail.mocks";
import { notePage } from "../shell/navSection";
import { empty, level, open, reset } from "./InsidePage.fixtures";

vi.mock(
  "@tanstack/react-router",
  async () => (await import("../profile/ProfileDetail.mocks")).router,
);
vi.mock("@tauri-apps/api/core", async () => (await import("./InsidePage.mocks")).core);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("../bindings", async () => (await import("./InsidePage.mocks")).insideBindings());

beforeEach(reset);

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
