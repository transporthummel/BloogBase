import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands, type NewLevels } from "../bindings";
import { getNewLevelsShown, setControlsShown } from "../preferences";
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
  setControlsShown("galaxy");
  vi.mocked(commands.launchProfile).mockResolvedValue(ok(null));
});

/** A level pack whose new levels can be played alone. */
function withPack(newLevels: NewLevels) {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "pack", label: "The Pack", levelPack: true, newLevels }]),
  );
}

test("Play starts the new levels, after saying what that does", async () => {
  withPack({ levels: [2, 3, 7], secretExits: [13], pogo: true, start: 2 });
  renderDetail();
  expect(
    await screen.findByText(/Only the new levels are open, the others count as done/),
  ).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Play new levels" }));
  const dialog = await screen.findByRole("dialog", { name: "Only the new levels" });
  expect(dialog).toHaveTextContent("This level pack replaces 3 levels: 2, 3 and 7.");
  expect(dialog).toHaveTextContent("Level 13 stays open too");
  expect(dialog).toHaveTextContent("Keen already has the pogo stick");
  expect(dialog).toHaveTextContent("Keen starts on the world map right by level 2.");
  expect(commands.launchProfile).not.toHaveBeenCalled();
  await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith("keen4-1", null, null, true, "en"),
  );
  expect(getNewLevelsShown()).toEqual(["pack"]);

  // Remembered for this pack: the next start goes right ahead.
  await userEvent.click(screen.getByRole("button", { name: "Play new levels" }));
  await vi.waitFor(() => expect(commands.launchProfile).toHaveBeenCalledTimes(2));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("the dialog comes again unless ticked, and Cancel starts nothing", async () => {
  withPack({ levels: [2], secretExits: [], pogo: false });
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Play new levels" }));
  let dialog = await screen.findByRole("dialog", { name: "Only the new levels" });
  expect(dialog).toHaveTextContent("This level pack replaces level 2.");
  expect(dialog).not.toHaveTextContent("pogo");
  expect(dialog).not.toHaveTextContent("right by");
  await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(commands.launchProfile).not.toHaveBeenCalled();

  await userEvent.click(screen.getByRole("button", { name: "Play new levels" }));
  dialog = await screen.findByRole("dialog", { name: "Only the new levels" });
  await userEvent.click(within(dialog).getByRole("checkbox", { name: "Don't show this again" }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Play" }));
  await vi.waitFor(() => expect(commands.launchProfile).toHaveBeenCalledTimes(1));
  expect(getNewLevelsShown()).toEqual([]);
});

test("the arrow starts all levels, without the dialog", async () => {
  withPack({ levels: [2], secretExits: [], pogo: false });
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "More ways to start" }));
  await userEvent.click(screen.getByRole("menuitem", { name: "All levels" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith("keen4-1", null, null, false, "en"),
  );
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});
