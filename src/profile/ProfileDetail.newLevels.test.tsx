import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands, type NewLevels } from "../bindings";
import { getNewLevelsShown, setControlsShown, setNewLevelsShown } from "../preferences";
import { ok, profile, renderDetail, stubDetail } from "./ProfileDetail.fixtures";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));
vi.mock("@tanstack/react-router", async () => (await import("./ProfileDetail.mocks")).router);
vi.mock("@uiw/react-codemirror", async () => (await import("./ProfileDetail.mocks")).codeMirror);
vi.mock("../bindings", async () => (await import("./ProfileDetail.mocks")).bindings());

beforeEach(() => {
  stubDetail();
  localStorage.removeItem("bloogbase.newLevelsShown");
  localStorage.removeItem("bloogbase.lastLevels");
  setControlsShown("galaxy");
  vi.mocked(commands.launchProfile).mockResolvedValue(ok(null));
});

/** A level pack whose new levels can be played alone. */
function withPack(newLevels: NewLevels, saveCount = 0) {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "pack", label: "The Pack", levelPack: true, newLevels, saveCount }]),
  );
}

test("Play starts the new levels, after saying what that does", async () => {
  withPack({ levels: [2, 3, 7], secretExits: [13], pogo: true, start: 2 });
  renderDetail();
  expect(
    await screen.findByText(
      /“New levels” plays only the pack's 3 new levels, the others count as done/,
    ),
  ).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "New levels" }));
  const dialog = await screen.findByRole("dialog", { name: "Only the new levels" });
  expect(within(dialog).getByText("Choose “New Game” in the game's menu.")).toBeInTheDocument();
  // A line each.
  expect(
    within(dialog)
      .getAllByRole("listitem")
      .map((li) => li.textContent),
  ).toEqual([
    "This pack has 3 new levels.",
    "All the others are already done on the world map.",
    "Keen starts right next to a new level.",
    "One old level stays open too: its secret exit takes you to a new one.",
    "Keen's pogo stick is already packed.",
    "If the new levels don't lead to the ending, the run is over once they're done.",
  ]);
  expect(commands.launchProfile).not.toHaveBeenCalled();
  await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith("keen4-1", null, null, true, null, "en"),
  );
  expect(getNewLevelsShown()).toEqual(["pack"]);

  // Remembered for this pack: the next start goes right ahead.
  await userEvent.click(screen.getByRole("button", { name: "New levels" }));
  await vi.waitFor(() => expect(commands.launchProfile).toHaveBeenCalledTimes(2));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("the dialog comes again unless ticked, and Cancel starts nothing", async () => {
  withPack({ levels: [2], secretExits: [], pogo: false });
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "New levels" }));
  let dialog = await screen.findByRole("dialog", { name: "Only the new levels" });
  expect(dialog).toHaveTextContent("This pack has one new level.");
  expect(dialog).not.toHaveTextContent("pogo");
  expect(dialog).not.toHaveTextContent("right next to");
  await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(commands.launchProfile).not.toHaveBeenCalled();

  await userEvent.click(screen.getByRole("button", { name: "New levels" }));
  dialog = await screen.findByRole("dialog", { name: "Only the new levels" });
  await userEvent.click(within(dialog).getByRole("checkbox", { name: "Don't show this again" }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
  await vi.waitFor(() => expect(commands.launchProfile).toHaveBeenCalledTimes(1));
  expect(getNewLevelsShown()).toEqual([]);
});

test("Details gives the levels' numbers", async () => {
  withPack({ levels: [2, 3, 7], secretExits: [13], pogo: false });
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Details" }));
  const dialog = await screen.findByRole("dialog", { name: "Only the new levels" });
  expect(dialog).toHaveTextContent("New in this pack: levels 2, 3 and 7.");
  expect(dialog).toHaveTextContent("Level 13 stays open too");
});

test("Details shows what the new levels do again, without starting", async () => {
  withPack({ levels: [2], secretExits: [], pogo: false, start: 2 });
  setNewLevelsShown("pack");
  renderDetail();
  expect(
    await screen.findByText(/“New levels” plays only the pack's new level, the others/),
  ).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Details" }));
  const dialog = await screen.findByRole("dialog", { name: "Only the new levels" });
  expect(dialog).toHaveTextContent("New in this pack: level 2.");
  expect(dialog).toHaveTextContent("right next to level 2");
  expect(within(dialog).queryByRole("checkbox")).not.toBeInTheDocument();
  expect(within(dialog).queryByRole("button", { name: "Play" })).not.toBeInTheDocument();
  await userEvent.click(within(dialog).getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(commands.launchProfile).not.toHaveBeenCalled();
});

test("the arrow starts all levels, without the dialog", async () => {
  withPack({ levels: [2], secretExits: [], pogo: false });
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "More ways to start" }));
  await userEvent.click(screen.getByRole("menuitem", { name: "All levels" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith("keen4-1", null, null, false, null, "en"),
  );
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("a Keen 4-6 pack asks which level and how hard on every start", async () => {
  withPack({
    levels: [3, 9],
    secretExits: [],
    pogo: false,
    oneLevel: true,
    names: ["The Perilous Pit", ""],
    hidden: [9],
  });
  setNewLevelsShown("pack");
  renderDetail();
  expect(
    await screen.findByText("“New levels” starts one of the pack's 2 new levels on its own."),
  ).toBeInTheDocument();
  expect(screen.queryByText(/count as done/)).not.toBeInTheDocument();
  // The dialog says it all on every start.
  expect(screen.queryByRole("button", { name: "Details" })).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "New levels" }));
  let dialog = await screen.findByRole("dialog", { name: "Play a new level" });
  expect(dialog).toHaveTextContent("This level pack changes 2 levels.");
  expect(within(dialog).getByRole("radio", { name: /The Perilous Pit/ })).toBeChecked();
  expect(within(dialog).getByRole("radio", { name: "Normal" })).toBeChecked();
  expect(within(dialog).queryByRole("checkbox")).not.toBeInTheDocument();
  expect(within(dialog).getByText("Level 3")).toBeInTheDocument();
  expect(within(dialog).getByText("Not on the world map")).toBeInTheDocument();
  await userEvent.click(within(dialog).getByRole("radio", { name: /^Level 9/ }));
  await userEvent.click(within(dialog).getByRole("radio", { name: "Hard" }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith(
      "keen4-1",
      null,
      null,
      true,
      { level: 9, difficulty: "hard" },
      "en",
    ),
  );

  // Asked again, with the last choice; Cancel starts nothing.
  await userEvent.click(screen.getByRole("button", { name: "New levels" }));
  dialog = await screen.findByRole("dialog", { name: "Play a new level" });
  expect(within(dialog).getByRole("radio", { name: /^Level 9/ })).toBeChecked();
  expect(within(dialog).getByRole("radio", { name: "Hard" })).toBeChecked();
  await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(commands.launchProfile).toHaveBeenCalledTimes(1);
});

test("Enter starts the level picked", async () => {
  withPack({ levels: [3, 9], secretExits: [], pogo: false, oneLevel: true });
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "New levels" }));
  const dialog = await screen.findByRole("dialog", { name: "Play a new level" });
  expect(within(dialog).getByRole("radio", { name: "Level 3" })).toHaveFocus();
  await userEvent.keyboard("{ArrowDown}{Enter}");
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith(
      "keen4-1",
      null,
      null,
      true,
      { level: 9, difficulty: "normal" },
      "en",
    ),
  );
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("the level picker says how to go on with a save, if there is one", async () => {
  const pack = { levels: [3], secretExits: [], pogo: false, oneLevel: true };
  withPack(pack, 1);
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "New levels" }));
  expect(await screen.findByRole("dialog", { name: "Play a new level" })).toHaveTextContent(
    "To go on with a save, choose “All levels” from the arrow beside “New levels”",
  );
  cleanup();

  withPack(pack);
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "New levels" }));
  expect(await screen.findByRole("dialog", { name: "Play a new level" })).not.toHaveTextContent(
    "go on with a save",
  );
});

test("the hint at the readme names the button as it reads", async () => {
  withPack({ levels: [2], secretExits: [], pogo: false });
  vi.mocked(commands.modReadmes).mockResolvedValue(
    ok([{ file: "README.TXT", text: "Run START.BAT", html: false, pdf: false, word: false }]),
  );
  renderDetail();
  expect(await screen.findByText(/just press “New levels”/)).toBeInTheDocument();
});

test("the dialog says Continue while the controls still follow", async () => {
  localStorage.removeItem("bloogbase.controlsShown");
  withPack({ levels: [2], secretExits: [], pogo: false });
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "New levels" }));
  const dialog = await screen.findByRole("dialog", { name: "Only the new levels" });
  expect(within(dialog).queryByRole("button", { name: "Play" })).toBeNull();
  await userEvent.click(within(dialog).getByRole("button", { name: "Continue" }));
  const controls = await screen.findByRole("dialog", { name: /Keen 4/ });
  expect(commands.launchProfile).not.toHaveBeenCalled();
  await userEvent.click(within(controls).getByRole("button", { name: "Play" }));
  await vi.waitFor(() => expect(commands.launchProfile).toHaveBeenCalledOnce());
  expect(getNewLevelsShown()).toEqual(["pack"]);
});

test("a start cancelled at the controls explains the new levels again", async () => {
  localStorage.removeItem("bloogbase.controlsShown");
  withPack({ levels: [2], secretExits: [], pogo: false });
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "New levels" }));
  const dialog = await screen.findByRole("dialog", { name: "Only the new levels" });
  await userEvent.click(within(dialog).getByRole("button", { name: "Continue" }));
  const controls = await screen.findByRole("dialog", { name: /Keen 4/ });
  await userEvent.click(within(controls).getByRole("button", { name: "Cancel" }));
  expect(getNewLevelsShown()).toEqual([]);
  await userEvent.click(screen.getByRole("button", { name: "New levels" }));
  expect(await screen.findByRole("dialog", { name: "Only the new levels" })).toBeInTheDocument();
});
