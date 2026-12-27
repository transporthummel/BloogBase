import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { commands, type SaveDir } from "../bindings";
import { slotFiles } from "./saves";
import { backup, ok, profile, renderDetail, save, stubDetail } from "./ProfileDetail.fixtures";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));
vi.mock("@tanstack/react-router", async () => (await import("./ProfileDetail.mocks")).router);
vi.mock("@uiw/react-codemirror", async () => (await import("./ProfileDetail.mocks")).codeMirror);
vi.mock("../bindings", async () => (await import("./ProfileDetail.mocks")).bindings());

beforeEach(stubDetail);

test("lists saves with their details and backups", async () => {
  renderDetail();
  expect(await screen.findByText("Slot 1 · pabba")).toBeInTheDocument();
  expect(
    await screen.findByText(
      "The Perilous Pit · Score 48,100 · 13 lives · 45 shots · 2 levels done · Hard",
    ),
  ).toBeInTheDocument();
  expect(screen.getByText("Slot 6")).toBeInTheDocument();
  expect(screen.getByText("Couldn’t read the details of this save.")).toBeInTheDocument();
  expect(await screen.findByText("Before playing")).toBeInTheDocument();
  expect(screen.getByText(/1 save \+ settings and high scores/)).toBeInTheDocument();
});

test("says which level a save is in", async () => {
  const at = (file: string, slot: number, level: number | null) => {
    const s = save(file, slot, "x");
    return { ...s, details: { ...s.details!, level, onWorldMap: level === 0 } };
  };
  vi.mocked(commands.listSaves).mockResolvedValue(
    ok([
      at("SAVEGAM0.CK4", 1, 0),
      at("SAVEGAM1.CK4", 2, 7),
      at("SAVEGAM2.CK4", 3, null),
      at("KEEN/SAVEGAM0.CK4", 1, 3),
    ]),
  );
  vi.mocked(commands.levelNames).mockResolvedValue(
    ok([
      { dir: null, number: 0, name: "Shadowlands", worldMap: true },
      { dir: null, number: 3, name: "The Perilous Pit", worldMap: false },
      { dir: "Keen", number: 3, name: "Ruria Peak", worldMap: false },
    ]),
  );
  renderDetail();
  expect(await screen.findByText(/^World map · Score/)).toBeInTheDocument();
  expect(screen.getByText(/^Level 7 · Score/)).toBeInTheDocument();
  expect(screen.getByText(/^Score/)).toBeInTheDocument();
  expect(screen.getByText(/^Ruria Peak · Score/)).toBeInTheDocument();
});

test("level 0 of a mod without a world map is a level", async () => {
  // As Skater Squirrel, whose levels follow each other.
  const at = (file: string) => {
    const s = save(file, 1, "x");
    return { ...s, details: { ...s.details!, level: 0, onWorldMap: true } };
  };
  vi.mocked(commands.listSaves).mockResolvedValue(
    ok([at("SAVEGAM0.CK4"), at("KEEN/SAVEGAM0.CK4")]),
  );
  vi.mocked(commands.levelNames).mockResolvedValue(
    ok([
      { dir: null, number: 0, name: "Skater's First Foray", worldMap: false },
      { dir: "KEEN", number: 0, name: null, worldMap: false },
    ]),
  );
  renderDetail();
  expect(await screen.findByText(/^Skater's First Foray · Score/)).toBeInTheDocument();
  expect(screen.getByText(/^Level 0 · Score/)).toBeInTheDocument();
  expect(screen.queryByText(/World map/)).not.toBeInTheDocument();
});

test("a save says its level's number where the names can't be read", async () => {
  vi.mocked(commands.levelNames).mockRejectedValue(new Error("no files"));
  renderDetail();
  expect(await screen.findByText(/^Level 3 · Score/)).toBeInTheDocument();
});

test("saves sharing a slot show their file names", async () => {
  // As Foray in the Forest: its two builds save as .CKS and .CKC.
  vi.mocked(commands.listSaves).mockResolvedValue(
    ok([
      save("SAVEGAM0.CKC", 1, null),
      save("SAVEGAM0.CKS", 1, "pabba"),
      save("SAVEGAM1.CKS", 2, null),
    ]),
  );
  renderDetail();
  expect(await screen.findByText("Slot 1 (SAVEGAM0.CKS) · pabba")).toBeInTheDocument();
  expect(screen.getByText("Slot 1 (SAVEGAM0.CKC)")).toBeInTheDocument();
  expect(screen.getByText("Slot 2")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Delete Slot 1 (SAVEGAM0.CKC)" })).toBeInTheDocument();
});

test("a launcher's saves are grouped under the names of its folders", async () => {
  // As Revival of Bliss: Keen, Craig and the epilogue each save in a folder.
  const saveDirs: SaveDir[] = [
    { dir: "KEEN", name: "Keen" },
    { dir: "CRAIG", name: "Craig", oldRoot: true },
    { dir: "FUTURE", name: "Epilogue", translations: { de: { name: "Epilog" } } },
  ];
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([{ ...profile, saveDirs }]));
  vi.mocked(commands.listSaves).mockResolvedValue(
    ok([
      save("KEEN/SAVEGAM0.CK4", 1, "pabba"),
      save("CRAIG/SAVEGAM0.CK4", 1, null),
      save("CRAIG/SAVEGAM4.CK4", 5, "boss"),
    ]),
  );
  vi.mocked(commands.backupSaves).mockResolvedValue(ok([save("CRAIG/SAVEGAM0.CK4", 1, "old")]));
  renderDetail();
  const keen = (await screen.findByRole("heading", { name: "Keen" })).closest("section")!;
  expect(within(keen).getByText("Slot 1 · pabba")).toBeInTheDocument();
  const craig = screen.getByRole("heading", { name: "Craig" }).closest("section")!;
  // Each folder numbers its own slots.
  expect(within(craig).getByText("Slot 1")).toBeInTheDocument();
  expect(within(craig).getByText("Slot 5 · boss")).toBeInTheDocument();
  expect(screen.queryByRole("heading", { name: "Epilogue" })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Delete Craig · Slot 1" })).toBeInTheDocument();

  await userEvent.click(screen.getByRole("button", { name: "Restore Before playing" }));
  const dialog = screen.getByRole("dialog");
  expect(await within(dialog).findByText("Craig · Slot 1 · old")).toBeInTheDocument();
  expect(within(dialog).getByText("Replaces Craig · Slot 1; it’s backed up first.")).toBeVisible();
  await userEvent.selectOptions(within(dialog).getByLabelText("Into"), "CRAIG/SAVEGAM2.CK4");
  expect(within(dialog).queryByText(/^Replaces/)).not.toBeInTheDocument();
});

test("deleting a save asks first and can be undone", async () => {
  vi.mocked(commands.deleteSave).mockImplementation(async () => {
    vi.mocked(commands.listBackups).mockResolvedValue(
      ok([{ ...backup, id: 12, reason: "beforeDelete" }, backup]),
    );
    return ok(12);
  });
  vi.mocked(commands.restoreBackup).mockResolvedValue(ok(true));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Delete Slot 1 · pabba" }));
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText(/backed up first/)).toBeInTheDocument();
  await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
  expect(commands.deleteSave).toHaveBeenCalledWith("keen4-1", "SAVEGAM0.CK4");
  expect(await screen.findByText(/^Save deleted\./)).toBeInTheDocument();

  await userEvent.click(screen.getByRole("button", { name: "Undo" }));
  expect(commands.restoreBackup).toHaveBeenCalledWith(12, "SAVEGAM0.CK4", null, false);
  expect(await screen.findByText("Save brought back.")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Undo" })).not.toBeInTheDocument();
});

test("deleting a save can't be undone once its backup is deleted too", async () => {
  vi.mocked(commands.deleteSave).mockResolvedValue(ok(7));
  vi.mocked(commands.deleteBackup).mockImplementation(async () => {
    vi.mocked(commands.listBackups).mockResolvedValue(ok([]));
    return ok(null);
  });
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Delete Slot 1 · pabba" }));
  await userEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Delete" }));
  expect(await screen.findByRole("button", { name: "Undo" })).toBeInTheDocument();

  await userEvent.click(screen.getByRole("button", { name: "Delete backup Before playing" }));
  await userEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Delete" }));
  await vi.waitFor(() =>
    expect(screen.queryByRole("button", { name: "Undo" })).not.toBeInTheDocument(),
  );
  expect(screen.getByText("Save deleted.")).toBeInTheDocument();
});

test("automatic backups sit in a closed group below the user's own", async () => {
  vi.mocked(commands.listBackups).mockResolvedValue(
    ok([{ ...backup, id: 8, reason: null, label: "Boss", auto: false }, backup]),
  );
  renderDetail();
  const group = (await screen.findByText("Automatic backups (1)")).closest("details")!;
  expect(group).not.toHaveAttribute("open");
  expect(within(group).getByText("Before playing")).toBeInTheDocument();
  expect(within(group).queryByText("Boss")).not.toBeInTheDocument();
  expect(screen.getByText("Boss")).toBeInTheDocument();
});

test("backs up everything with a label", async () => {
  vi.mocked(commands.createBackup).mockResolvedValue(ok({ ...backup, id: 8 }));
  renderDetail();
  await userEvent.type(await screen.findByLabelText("Label for the backup"), "Boss");
  await userEvent.click(screen.getByRole("button", { name: "Back up all" }));
  expect(commands.createBackup).toHaveBeenCalledWith("keen4-1", "Boss", null);
  expect(await screen.findByText("Backup made.")).toBeInTheDocument();
});

test("restores one save into another slot and warns about what it replaces", async () => {
  vi.mocked(commands.backupSaves).mockResolvedValue(ok([save("SAVEGAM0.CK4", 1, "old")]));
  vi.mocked(commands.restoreBackup).mockResolvedValue(ok(true));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Restore Before playing" }));
  const dialog = screen.getByRole("dialog");
  expect(await within(dialog).findByText("Slot 1 · old")).toBeInTheDocument();
  // Slot 1 holds "pabba" now.
  expect(within(dialog).getByText("Replaces Slot 1 · pabba; it’s backed up first.")).toBeVisible();
  expect(within(dialog).getByLabelText(/Also reset settings and high scores/)).not.toBeChecked();

  await userEvent.selectOptions(within(dialog).getByLabelText("Into"), "SAVEGAM2.CK4");
  expect(within(dialog).queryByText(/^Replaces/)).not.toBeInTheDocument();
  await userEvent.click(within(dialog).getByRole("button", { name: "Restore this save" }));
  expect(commands.restoreBackup).toHaveBeenCalledWith(7, "SAVEGAM0.CK4", "SAVEGAM2.CK4", false);
  expect(
    await screen.findByText("Restored. What was there before was backed up."),
  ).toBeInTheDocument();
});

test("restores all saves, and settings and high scores only if asked", async () => {
  vi.mocked(commands.backupSaves).mockResolvedValue(ok([save("SAVEGAM0.CK4", 1, "old")]));
  vi.mocked(commands.restoreBackup).mockResolvedValue(ok(true));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Restore Before playing" }));
  const dialog = screen.getByRole("dialog");
  await userEvent.click(await within(dialog).findByRole("button", { name: "Restore all saves" }));
  expect(commands.restoreBackup).toHaveBeenLastCalledWith(7, null, null, false);

  await userEvent.click(await screen.findByRole("button", { name: "Restore Before playing" }));
  const again = screen.getByRole("dialog");
  await userEvent.click(within(again).getByLabelText(/Also reset settings and high scores/));
  await userEvent.click(within(again).getByRole("button", { name: "Restore everything" }));
  expect(commands.restoreBackup).toHaveBeenLastCalledWith(7, null, null, true);
});

test("restores an earlier version of a save", async () => {
  vi.mocked(commands.listSaves).mockResolvedValue(
    ok([{ ...save("SAVEGAM0.CK4", 1, "pabba"), versions: 2 }, save("SAVEGAM5.CK4", 6, null)]),
  );
  vi.mocked(commands.saveVersions).mockResolvedValue(
    ok([
      { backupId: 9, save: save("SAVEGAM0.CK4", 1, "before boss") },
      { backupId: 7, save: save("savegam0.ck4", 1, "start") },
    ]),
  );
  vi.mocked(commands.restoreBackup).mockResolvedValue(ok(true));
  renderDetail();
  // Only the save with earlier versions offers them.
  const open = await screen.findByRole("button", { name: "Earlier versions of Slot 1 · pabba" });
  expect(open).toHaveTextContent("2 earlier versions");
  expect(screen.getAllByRole("button", { name: /earlier versions/i })).toHaveLength(1);

  await userEvent.click(open);
  const dialog = screen.getByRole("dialog", { name: "Earlier versions of Slot 1 · pabba" });
  expect(await within(dialog).findByText("Slot 1 · before boss")).toBeInTheDocument();
  expect(commands.saveVersions).toHaveBeenCalledWith("keen4-1", "SAVEGAM0.CK4");
  await userEvent.click(within(dialog).getAllByRole("button", { name: /Restore the version/ })[1]);
  expect(commands.restoreBackup).toHaveBeenCalledWith(7, "savegam0.ck4", null, false);
  expect(await screen.findByText(/^Earlier version restored/)).toBeInTheDocument();
});

test("imports the saves of an old copy straight from a folder, not as a backup", async () => {
  const folder = String.raw`C:\Games\KEEN4`;
  vi.mocked(openDialog).mockResolvedValue(folder);
  vi.mocked(commands.folderSaves).mockResolvedValue(
    ok({ saves: [save("SAVEGAM3.CK4", 4, "old")], settings: 1, loose: false }),
  );
  // Only settings to replace: nothing was backed up.
  vi.mocked(commands.restoreFolder).mockResolvedValue(ok(false));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Import from folder…" }));
  expect(openDialog).toHaveBeenCalledWith({ directory: true });
  expect(commands.folderSaves).toHaveBeenCalledWith("keen4-1", folder);
  const dialog = await screen.findByRole("dialog", { name: "Import saves from “KEEN4”" });
  expect(within(dialog).getByText("Slot 4 · old")).toBeInTheDocument();
  expect(within(dialog).queryByLabelText("Part")).not.toBeInTheDocument();
  expect(within(dialog).getByLabelText(/Also reset settings and high scores/)).not.toBeChecked();
  await userEvent.click(within(dialog).getByRole("button", { name: "Restore all saves" }));
  expect(commands.restoreFolder).toHaveBeenCalledWith("keen4-1", folder, null, null, null, false);
  expect(await screen.findByText("Saves imported.")).toBeInTheDocument();
  expect(commands.importBackup).not.toHaveBeenCalled();
});

test("saves from a folder that names no part of a launcher go into the part chosen", async () => {
  const saveDirs: SaveDir[] = [
    { dir: "KEEN", name: "Keen" },
    { dir: "CRAIG", name: "Craig", oldRoot: true },
  ];
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([{ ...profile, saveDirs }]));
  vi.mocked(commands.listSaves).mockResolvedValue(ok([save("CRAIG/SAVEGAM0.CK4", 1, "mine")]));
  const folder = String.raw`C:\Downloads\saves`;
  vi.mocked(openDialog).mockResolvedValue(folder);
  vi.mocked(commands.folderSaves).mockResolvedValue(
    ok({ saves: [save("SAVEGAM0.CK4", 1, "forum")], settings: 0, loose: true }),
  );
  vi.mocked(commands.restoreFolder).mockResolvedValue(ok(true));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Import from folder…" }));
  const dialog = await screen.findByRole("dialog", { name: "Import saves from “saves”" });
  // Nothing goes anywhere before the part is chosen.
  expect(within(dialog).getByRole("button", { name: "Restore all saves" })).toBeDisabled();
  expect(within(dialog).getByRole("button", { name: "Restore this save" })).toBeDisabled();
  await userEvent.selectOptions(within(dialog).getByLabelText("Part"), "CRAIG");
  expect(within(dialog).getByText("Craig · Slot 1 · forum")).toBeInTheDocument();
  expect(
    within(dialog).getByText("Replaces Craig · Slot 1 · mine; it’s backed up first."),
  ).toBeVisible();
  await userEvent.click(within(dialog).getByRole("button", { name: "Restore all saves" }));
  expect(commands.restoreFolder).toHaveBeenCalledWith(
    "keen4-1",
    folder,
    "CRAIG",
    null,
    null,
    false,
  );
});

test("save actions are locked while the game runs", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([{ ...profile, running: true }]));
  renderDetail();
  expect(await screen.findByText(/The game is running/)).toBeInTheDocument();
  expect(await screen.findByRole("button", { name: "Delete Slot 1 · pabba" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Restore Before playing" })).toBeDisabled();
});

test("slot files follow the episode's numbering", () => {
  expect(slotFiles("galaxy", "SAVEGAM3.CK4").map((s) => [s.file, s.slot])[0]).toEqual([
    "SAVEGAM0.CK4",
    1,
  ]);
  expect(slotFiles("vorticons", "saved1.ck1")[8]).toEqual({ file: "saved9.ck1", slot: 9 });
  expect(slotFiles("dreams", "SAVEGM0.KDR")).toHaveLength(6);
});
