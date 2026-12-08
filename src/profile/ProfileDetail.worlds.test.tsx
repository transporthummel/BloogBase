import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands } from "../bindings";
import {
  backup,
  ok,
  randomiser,
  renderDetail,
  stubDetail,
  withWorlds,
} from "./ProfileDetail.fixtures";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));
vi.mock("@tanstack/react-router", async () => (await import("./ProfileDetail.mocks")).router);
vi.mock("@uiw/react-codemirror", async () => (await import("./ProfileDetail.mocks")).codeMirror);
vi.mock("../bindings", async () => (await import("./ProfileDetail.mocks")).bindings());

beforeEach(stubDetail);

test("a mod with worlds opens on them, the first tab", async () => {
  withWorlds();
  vi.mocked(commands.modReadmes).mockResolvedValue(
    ok([{ file: "README.TXT", text: "Hello.", html: false, pdf: false, word: false }]),
  );
  renderDetail();
  const tab = await screen.findByRole("tab", { name: "Worlds 2" });
  expect(tab).toHaveAttribute("aria-selected", "true");
  expect(screen.getAllByRole("tab")[0]).toBe(tab);
  expect(screen.getAllByRole("tab")[1]).toHaveTextContent("Readme");
});

test("a mod with worlds continues the one played last, or starts a new one with a seed", async () => {
  withWorlds();
  renderDetail();
  expect(await screen.findByText("Random worlds")).toBeInTheDocument();
  await userEvent.click(await screen.findByRole("button", { name: "Continue world" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith(
      "keen4-1",
      { type: "continue", id: 2 },
      null,
      false,
      null,
      "en",
    ),
  );

  await userEvent.click(screen.getByRole("button", { name: "More ways to start" }));
  await userEvent.click(screen.getByRole("menuitem", { name: "New world…" }));
  const dialog = await screen.findByRole("dialog", { name: "Start new world" });
  // The last world's options come back.
  expect(within(dialog).getByRole("checkbox", { name: "Start with the pogo stick" })).toBeChecked();
  const ammo = within(dialog).getByRole("spinbutton", { name: "Starting ammo" });
  expect(ammo).toHaveValue(15);
  const seed = within(dialog).getByRole("textbox", { name: "Seed" });
  await userEvent.type(seed, "70000");
  expect(within(dialog).getByText("A whole number from 0 to 65535.")).toBeInTheDocument();
  expect(within(dialog).getByRole("button", { name: "Start" })).toBeDisabled();
  await userEvent.clear(seed);
  await userEvent.type(seed, "12345");
  await userEvent.clear(ammo);
  await userEvent.type(ammo, "20");
  await userEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenLastCalledWith(
      "keen4-1",
      {
        type: "new",
        seed: 12345,
        options: { startpogo: 1, startammo: 20 },
      },
      null,
      false,
      null,
      "en",
    ),
  );
});

test("the arrow beside Continue offers five worlds, favourites first, each by last start", async () => {
  withWorlds();
  const others = Array.from({ length: 6 }, (_, i) => ({
    ...randomiser.worlds[1],
    id: 10 + i,
    name: `World ${i}`,
    lastPlayedAt: 1_690_000_000 + i,
    favourite: i === 0 || i === 2,
  }));
  vi.mocked(commands.profileWorlds).mockResolvedValue(
    ok({ ...randomiser, worlds: [randomiser.worlds[0], ...others] }),
  );
  renderDetail();
  await screen.findByRole("button", { name: "Continue world" });
  await vi.waitFor(() => expect(commands.profileWorlds).toHaveBeenCalled());
  await userEvent.click(screen.getByRole("button", { name: "More ways to start" }));
  const items = await screen.findAllByRole("menuitem");
  // The world Continue starts isn't repeated; the oldest non-favourite is left out.
  expect(items.map((i) => i.textContent)).toEqual([
    "New world…",
    "World 2",
    "World 0",
    "World 5",
    "World 4",
    "World 3",
  ]);
  await userEvent.click(items[2]);
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith(
      "keen4-1",
      { type: "continue", id: 10 },
      null,
      false,
      null,
      "en",
    ),
  );
});

test("without a world going on, the arrow beside New world offers the others", async () => {
  withWorlds(null);
  vi.mocked(commands.profileWorlds).mockResolvedValue(
    ok({
      ...randomiser,
      worlds: randomiser.worlds.map((w) => ({ ...w, active: false })),
      active: null,
    }),
  );
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "More ways to start" }));
  const items = await screen.findAllByRole("menuitem");
  expect(items.map((i) => i.textContent)).toEqual(["Seed 4711", "Hard one"]);
  await userEvent.click(items[1]);
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith(
      "keen4-1",
      { type: "continue", id: 1 },
      null,
      false,
      null,
      "en",
    ),
  );
  await userEvent.click(screen.getByRole("button", { name: "New world…" }));
  expect(await screen.findByRole("dialog", { name: "Start new world" })).toBeInTheDocument();
});

test("a new world with a seed and options already played continues that one", async () => {
  withWorlds();
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "More ways to start" }));
  await userEvent.click(screen.getByRole("menuitem", { name: "New world…" }));
  const dialog = await screen.findByRole("dialog", { name: "Start new world" });
  await userEvent.type(within(dialog).getByRole("textbox", { name: "Seed" }), "12");
  // "Hard one" was made with the defaults; the last options aren't those.
  expect(within(dialog).getByRole("button", { name: "Start" })).toBeInTheDocument();
  await userEvent.click(
    within(dialog).getByRole("checkbox", { name: "Start with the pogo stick" }),
  );
  const ammo = within(dialog).getByRole("spinbutton", { name: "Starting ammo" });
  await userEvent.clear(ammo);
  await userEvent.type(ammo, "0");
  expect(within(dialog).getByText(/is “Hard one”, which you already have/)).toBeInTheDocument();
  await userEvent.click(within(dialog).getByRole("button", { name: "Continue world" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith(
      "keen4-1",
      { type: "continue", id: 1 },
      null,
      false,
      null,
      "en",
    ),
  );
});

test("without a world played, Play begins one", async () => {
  withWorlds(null);
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "New world…" }));
  const dialog = await screen.findByRole("dialog", { name: "Start new world" });
  await userEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith(
      "keen4-1",
      {
        type: "new",
        seed: null,
        options: { startpogo: 1, startammo: 15 },
      },
      null,
      false,
      null,
      "en",
    ),
  );
});

test("without worlds, the Worlds tab begins the first one", async () => {
  withWorlds(null);
  vi.mocked(commands.profileWorlds).mockResolvedValue(
    ok({ ...randomiser, worlds: [], active: null }),
  );
  renderDetail();
  const empty = (await screen.findByRole("heading", { name: "No worlds yet" })).parentElement!;
  const start = within(empty).getByRole("button", { name: "New world…" });
  await vi.waitFor(() => expect(start).toBeEnabled());
  await userEvent.click(start);
  const dialog = await screen.findByRole("dialog", { name: "Start new world" });
  await userEvent.click(within(dialog).getByRole("button", { name: "Start" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith(
      "keen4-1",
      expect.objectContaining({ type: "new" }),
      null,
      false,
      null,
      "en",
    ),
  );
});

test("a world can be made current without playing it", async () => {
  withWorlds();
  vi.mocked(commands.activateWorld).mockResolvedValue(ok(null));
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: /^Worlds/ }));
  // Greyed out for the one that is already, so the rows line up.
  await screen.findByRole("button", { name: "Make Hard one current without playing" });
  expect(screen.getByRole("button", { name: "Seed 4711 is already current" })).toBeDisabled();
  await userEvent.click(
    screen.getByRole("button", { name: "Make Hard one current without playing" }),
  );
  expect(commands.activateWorld).toHaveBeenCalledWith("keen4-1", 1);
  expect(await screen.findByText(/“Hard one” is current now/)).toBeInTheDocument();
  expect(commands.launchProfile).not.toHaveBeenCalled();
  // Its name does it too.
  vi.mocked(commands.activateWorld).mockClear();
  await userEvent.click(screen.getByRole("button", { name: "Hard one" }));
  expect(commands.activateWorld).toHaveBeenCalledWith("keen4-1", 1);
  expect(screen.queryByRole("button", { name: "Seed 4711" })).not.toBeInTheDocument();
});

test("the Worlds tab lists the worlds and plays, renames and deletes them", async () => {
  withWorlds();
  vi.mocked(commands.setWorldFavourite).mockResolvedValue(ok(null));
  vi.mocked(commands.renameWorld).mockResolvedValue(ok(null));
  vi.mocked(commands.deleteWorld).mockResolvedValue(ok(null));
  renderDetail();
  // Counted, like saves.
  await userEvent.click(await screen.findByRole("tab", { name: "Worlds 2" }));
  const rows = await screen.findAllByRole("listitem");
  expect(rows[0]).toHaveTextContent("Seed 4711");
  expect(rows[0]).toHaveTextContent("Playing");
  expect(rows[0]).toHaveTextContent("Start with the pogo stick · Starting ammo: 15");
  expect(rows[0]).toHaveTextContent("2 saves");
  expect(rows[1]).toHaveTextContent("Hard one");
  // The seed is said once: in the name, else beside it.
  expect(rows[0]).not.toHaveTextContent("Seed: 4711");
  expect(rows[1]).toHaveTextContent("Seed: 12");

  await userEvent.click(screen.getByRole("button", { name: "Play Hard one" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith(
      "keen4-1",
      { type: "continue", id: 1 },
      null,
      false,
      null,
      "en",
    ),
  );
  await userEvent.click(screen.getByRole("button", { name: "Favourite: Hard one" }));
  expect(commands.setWorldFavourite).toHaveBeenCalledWith("keen4-1", 1, true);

  await userEvent.click(screen.getByRole("button", { name: "Rename Seed 4711" }));
  const rename = await screen.findByRole("dialog", { name: "Rename world" });
  await userEvent.type(within(rename).getByRole("textbox", { name: "Name" }), "Mine");
  await userEvent.click(within(rename).getByRole("button", { name: "Save" }));
  expect(commands.renameWorld).toHaveBeenCalledWith("keen4-1", 2, "Mine");

  await userEvent.click(screen.getByRole("button", { name: "Delete Hard one" }));
  const confirm = await screen.findByRole("dialog", { name: "Delete Hard one?" });
  await userEvent.click(within(confirm).getByRole("button", { name: "Delete" }));
  expect(commands.deleteWorld).toHaveBeenCalledWith("keen4-1", 1);
});

test("the Saves tab names the world whose saves it shows", async () => {
  withWorlds();
  vi.mocked(commands.listBackups).mockResolvedValue(ok([{ ...backup, world: 1 }]));
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: /Saves/ }));
  expect(await screen.findByText("Seed 4711")).toBeInTheDocument();
  expect(screen.getByText(/world Hard one/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "All worlds" }));
  expect(screen.getByRole("tab", { name: /^Worlds/ })).toHaveAttribute("aria-selected", "true");
});
