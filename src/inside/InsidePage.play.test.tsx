import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands } from "../bindings";
import { profile } from "../profile/ProfileDetail.fixtures";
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
