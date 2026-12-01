import { screen } from "@testing-library/react";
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

beforeEach(stubDetail);

test("config tab saves the profile layer and shows warnings and the result", async () => {
  vi.mocked(commands.configView).mockResolvedValue(
    ok({
      global: "",
      globalWarnings: [],
      profile: {
        defaults: "[cpu]\ncpu_cycles = 20000\n",
        text: "# mine\n",
        warnings: [],
        effective: [{ section: "cpu", key: "cpu_cycles", value: "20000", layer: "defaults" }],
      },
    }),
  );
  vi.mocked(commands.saveConfig).mockResolvedValue(ok([{ line: 2, kind: "autoexec" }]));
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  // The result is folded away.
  expect(screen.queryByText("[cpu] cpu_cycles")).toBeNull();
  await userEvent.click(await screen.findByRole("button", { name: "What DOSBox gets" }));
  expect(await screen.findByText("[cpu] cpu_cycles")).toBeInTheDocument();
  expect(screen.getByText("BloogBase default")).toBeInTheDocument();

  const editor = await screen.findByRole("textbox", { name: "DOSBox settings for this game" });
  await userEvent.clear(editor);
  await userEvent.type(editor, "[[autoexec]");
  await userEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(commands.saveConfig).toHaveBeenCalledWith("keen4-1", "[autoexec]");
  expect(await screen.findByText(/Line 2: \[autoexec\] is ignored/)).toBeInTheDocument();
});

test("a game's settings tab saves its custom patches and names a reserved line", async () => {
  vi.mocked(commands.configView).mockResolvedValue(
    ok({ global: "", globalWarnings: [], profile: null }),
  );
  vi.mocked(commands.profileCustomPatches).mockResolvedValue(
    ok({ kind: "game", text: "", status: null }),
  );
  vi.mocked(commands.setCustomPatches).mockResolvedValueOnce(
    ok({ line: 2, problem: "reserved", word: "%end" }),
  );
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  // Folded away while there are none.
  const fold = await screen.findByRole("button", { name: "Custom patches" });
  expect(fold).toHaveAttribute("aria-expanded", "false");
  await userEvent.click(fold);
  const field = await screen.findByRole("textbox", { name: "Custom patches" });
  await userEvent.type(field, "%patch $10 $01\n%end");
  await userEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(commands.setCustomPatches).toHaveBeenCalledWith("keen4-1", "%patch $10 $01\n%end");
  expect(
    await screen.findByText("Line 2: BloogBase writes %end itself. Please leave the line out."),
  ).toBeInTheDocument();

  vi.mocked(commands.setCustomPatches).mockResolvedValueOnce(ok(null));
  await userEvent.type(field, "{Backspace}{Backspace}{Backspace}{Backspace}");
  await userEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(commands.setCustomPatches).toHaveBeenLastCalledWith("keen4-1", "%patch $10 $01\n");
  await vi.waitFor(() => expect(commands.profileCustomPatches).toHaveBeenCalledTimes(2));
});

test("a mod's settings tab says whether it gets the game's custom patches", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.configView).mockResolvedValue(
    ok({ global: "", globalWarnings: [], profile: null }),
  );
  vi.mocked(commands.profileCustomPatches).mockResolvedValue(
    ok({
      kind: "mod",
      status: "ownProgram",
      gameProfileId: "keen4-1",
      gameLabel: "Keen 4 v1.4",
    }),
  );
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: "Settings" }));
  expect(
    await screen.findByText(/doesn't get the custom patches of Keen 4 v1\.4: it starts a program/),
  ).toBeInTheDocument();
  expect(screen.getByText("Edit them on the game copy")).toBeInTheDocument();
  expect(screen.queryByRole("textbox", { name: "Custom patches" })).toBeNull();
});
