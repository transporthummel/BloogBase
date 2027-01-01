import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands } from "../bindings";
import { ok, profile, renderDetail, stubDetail } from "./ProfileDetail.fixtures";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));
vi.mock("@tanstack/react-router", async () => (await import("./ProfileDetail.mocks")).router);
vi.mock("@uiw/react-codemirror", async () => (await import("./ProfileDetail.mocks")).codeMirror);
vi.mock("../bindings", async () => (await import("./ProfileDetail.mocks")).bindings());

beforeEach(() => {
  stubDetail();
  vi.mocked(commands.profileNote).mockResolvedValue(ok("Secret level: "));
  vi.mocked(commands.setProfileNote).mockResolvedValue(ok(null));
});

const openNotes = async () => {
  await userEvent.click(await screen.findByRole("tab", { name: /^Notes/ }));
  return screen.findByRole("textbox", { name: "Notes" });
};

test("notes save themselves once typing pauses", async () => {
  renderDetail();
  const field = await openNotes();
  expect(field).toHaveValue("Secret level: ");
  expect(screen.queryByText("Saved")).toBeNull();
  await userEvent.type(field, "pyramid");
  await waitFor(() =>
    expect(commands.setProfileNote).toHaveBeenLastCalledWith("keen4-1", "Secret level: pyramid"),
  );
  expect(await screen.findByText("Saved")).toBeVisible();
});

test("leaving the tab while typing saves the notes and keeps them shown", async () => {
  renderDetail();
  await userEvent.type(await openNotes(), "x");
  await userEvent.click(screen.getByRole("tab", { name: /^Saves/ }));
  expect(commands.setProfileNote).toHaveBeenCalledExactlyOnceWith("keen4-1", "Secret level: x");
  expect(await openNotes()).toHaveValue("Secret level: x");
});

test("notes that couldn't be saved say so and are tried again", async () => {
  vi.mocked(commands.setProfileNote).mockResolvedValueOnce({
    status: "error",
    error: { kind: "io", message: "disk full" },
  } as never);
  renderDetail();
  const field = await openNotes();
  await userEvent.type(field, "x");
  expect(await screen.findByRole("alert")).toBeInTheDocument();
  expect(field).toHaveValue("Secret level: x");
  await userEvent.tab();
  await waitFor(() => expect(commands.setProfileNote).toHaveBeenCalledTimes(2));
  expect(commands.setProfileNote).toHaveBeenLastCalledWith("keen4-1", "Secret level: x");
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("a game with several versions says its notes are for all of them", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([profile, { ...profile, id: "keen4-2", installId: "keen4-2" }]),
  );
  renderDetail();
  await openNotes();
  expect(screen.getByText(/all versions of the game/)).toBeInTheDocument();
});

test("the tab says whether there are notes", async () => {
  renderDetail();
  const tab = await screen.findByRole("tab", { name: "Notes (with text)" });
  await userEvent.clear(await openNotes());
  expect(tab).toHaveAccessibleName("Notes");
});
