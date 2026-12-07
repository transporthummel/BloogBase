import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands, type ExportPreview, type Profile } from "../bindings";
import { ExportDialog } from "./ExportDialog";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("../bindings", () => ({
  commands: {
    exportPreview: vi.fn(),
    exportProfile: vi.fn(),
    openExportFolder: vi.fn(),
    listJobs: vi.fn(() => Promise.resolve([])),
    listGames: vi.fn(() =>
      Promise.resolve([
        { id: "keen4", shortTitle: "Keen 4", versions: [{ id: "keen4-v14e", label: "v1.4 EGA" }] },
      ]),
    ),
    listInstalls: vi.fn(() =>
      Promise.resolve({ status: "ok", data: [{ id: "keen4-1", versionId: "keen4-v14e" }] }),
    ),
  },
}));

const ok = <T,>(data: T) => Promise.resolve({ status: "ok" as const, data });

const profile: Profile = {
  id: "lego-levels",
  installId: "keen4-1",
  gameId: "keen4",
  versionId: null,
  modId: "lego-levels",
  label: "Lego Levels",
  sessionCount: 3,
  playSeconds: 600,
  lastPlayedAt: null,
  addedAt: 1_700_000_000,
  saveCount: 4,
  running: false,
  missingGame: null,
  missingVersions: [],
  standalone: false,
  sourceMod: false,
  saveDirs: [],
  playedOver: { profileId: "lego-keen", name: "Lego Keen" },
  gameProfileId: "keen4-1",
  worlds: false,
  activeWorld: null,
  modStatus: null,
  variantCount: 2,
  activeVariant: null,
  variantChosen: true,
  levelPack: false,
  newLevels: null,
};

const MB = 1_000_000;

const preview: ExportPreview = {
  kind: "mod",
  name: "Lego Levels",
  folder: null,
  zip: null,
  free: null,
  saves: 4,
  variants: 1,
  worlds: 0,
  canIncludeGame: true,
  baseMod: "Lego Keen",
  screenshots: 2,
  videos: 1,
  backups: 3,
  autoBackups: 10,
  archives: 2,
  sizes: {
    main: 2 * MB,
    game: 1 * MB,
    baseMod: 3 * MB,
    captures: 4 * MB,
    backups: 0.5 * MB,
    autoBackups: 1 * MB,
    archive: 2 * MB,
  },
};

function show(p: Profile = profile, version?: string) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const onClose = vi.fn();
  render(
    <QueryClientProvider client={client}>
      <ExportDialog profile={p} version={version} onClose={onClose} />
    </QueryClientProvider>,
  );
  return { onClose };
}

beforeEach(() => {
  localStorage.clear();
  vi.mocked(commands.exportPreview).mockReset();
  vi.mocked(commands.exportProfile).mockReset();
  vi.mocked(commands.openExportFolder).mockReset();
  vi.mocked(open).mockReset();
  vi.mocked(commands.exportPreview).mockImplementation((_, dest) =>
    ok(
      dest === null
        ? preview
        : {
            ...preview,
            folder: `${dest}\\Lego Levels (2)`,
            zip: `${dest}\\Lego Levels (2).zip`,
            free: 100 * MB,
          },
    ),
  );
});

test("exports into a chosen folder with what the player ticked", async () => {
  const user = userEvent.setup();
  vi.mocked(open).mockResolvedValue("D:\\Keen");
  vi.mocked(commands.exportProfile).mockReturnValue(ok("D:\\Keen\\Lego Levels (2)"));
  vi.mocked(commands.openExportFolder).mockReturnValue(ok(null));
  show();

  expect(await screen.findByText(/4 saved games/)).toBeInTheDocument();
  expect(screen.getByText(/1 other variant/)).toBeInTheDocument();
  const exportButton = screen.getByRole("button", { name: "Export" });
  expect(exportButton).toBeDisabled();
  // And says why.
  expect(screen.getByText("Choose a folder first.")).toBeInTheDocument();
  expect(screen.getByText("Always included:")).toBeInTheDocument();
  // The game by its name and version, below a line saying these are a choice.
  expect(
    await screen.findByRole("checkbox", { name: /^The game, Keen 4 v1\.4 EGA \(1 MB\)/ }),
  ).toBeChecked();
  expect(screen.getByRole("group", { name: "Included if you like:" })).toBeInTheDocument();
  expect(screen.getByRole("checkbox", { name: /Lego Keen/ })).toBeChecked();
  expect(screen.getByRole("checkbox", { name: "3 screenshots and videos (4 MB)" })).toBeChecked();
  expect(screen.getByRole("checkbox", { name: "3 backups (500 KB)" })).toBeChecked();
  expect(screen.getByRole("checkbox", { name: /10 automatic backups/ })).not.toBeChecked();
  expect(screen.getByRole("checkbox", { name: /original download \(2 MB/ })).toBeChecked();
  expect(screen.getByRole("checkbox", { name: /DOSBox config file/ })).toBeChecked();
  // Main, game, base mod, captures, backups and the original download.
  expect(screen.getByText(/12\.5 MB/)).toBeInTheDocument();

  await user.click(screen.getByRole("checkbox", { name: /screenshots and videos/ }));
  expect(screen.getByText(/8\.5 MB/)).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Choose folder…" }));
  expect(await screen.findByText("D:\\Keen\\Lego Levels (2)")).toBeInTheDocument();
  expect(screen.getByText(/100 MB free/)).toBeInTheDocument();
  expect(screen.queryByText("Choose a folder first.")).not.toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "Export" }));
  expect(commands.exportProfile).toHaveBeenCalledWith("lego-levels", "D:\\Keen", {
    withGame: true,
    withBaseMod: true,
    captures: false,
    backups: true,
    autoBackups: false,
    archive: true,
    zip: false,
    dosboxConf: true,
  });
  expect(await screen.findByText(/Exported to/)).toBeInTheDocument();
  expect(localStorage.getItem("bloogbase.exportFolder")).toBe("D:\\Keen");
  await user.click(screen.getByRole("button", { name: "Open folder" }));
  expect(commands.openExportFolder).toHaveBeenCalledWith("D:\\Keen\\Lego Levels (2)");
});

test("offers the folder the last export went into", async () => {
  const user = userEvent.setup();
  localStorage.setItem("bloogbase.exportFolder", "D:\\Keen");
  vi.mocked(open).mockResolvedValue(null);
  show();
  expect(await screen.findByText("D:\\Keen\\Lego Levels (2)")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Export" })).toBeEnabled();
  // Another opens there.
  await user.click(screen.getByRole("button", { name: "Choose another folder…" }));
  expect(open).toHaveBeenCalledWith(expect.objectContaining({ defaultPath: "D:\\Keen" }));
});

test("a folder remembered that's gone is as none", async () => {
  localStorage.setItem("bloogbase.exportFolder", "F:\\Pulled");
  // No folder there: the preview has none.
  vi.mocked(commands.exportPreview).mockReturnValue(ok(preview));
  show();
  expect(await screen.findByText("Choose a folder first.")).toBeInTheDocument();
  expect(await screen.findByRole("button", { name: "Choose folder…" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Export" })).toBeDisabled();
});

test("won't export where there isn't room", async () => {
  const user = userEvent.setup();
  vi.mocked(open).mockResolvedValue("E:\\");
  vi.mocked(commands.exportPreview).mockImplementation((_, dest) =>
    ok(dest === null ? preview : { ...preview, folder: "E:\\Lego Levels", free: 6 * MB }),
  );
  show();
  await user.click(await screen.findByRole("button", { name: "Choose folder…" }));
  expect(await screen.findByText(/isn’t enough free space/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Export" })).toBeDisabled();
  // Less to copy makes room.
  await user.click(screen.getByRole("checkbox", { name: /screenshots and videos/ }));
  await user.click(screen.getByRole("checkbox", { name: /Lego Keen/ }));
  expect(screen.queryByText(/isn’t enough free space/)).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Export" })).toBeEnabled();
});

test("a game offers only what it has", async () => {
  vi.mocked(commands.exportPreview).mockReturnValue(
    ok({
      ...preview,
      kind: "game",
      name: "Commander Keen 4",
      saves: 0,
      variants: 0,
      canIncludeGame: false,
      baseMod: null,
      screenshots: 0,
      videos: 0,
      autoBackups: 0,
      archives: 0,
    }),
  );
  show({ ...profile, modId: null, playedOver: null, label: "Commander Keen 4" });
  expect(await screen.findByText(/Copies the game/)).toBeInTheDocument();
  // Backups, the DOSBox config, and a ZIP file instead of a folder.
  expect(await screen.findAllByRole("checkbox")).toHaveLength(3);
  expect(screen.getByRole("checkbox", { name: /^3 backups/ })).toBeChecked();
  // No "0 saved games".
  expect(screen.queryByRole("list")).not.toBeInTheDocument();
});

test("exports into one ZIP file when asked", async () => {
  const user = userEvent.setup();
  vi.mocked(open).mockResolvedValue("D:\\Keen");
  vi.mocked(commands.exportProfile).mockReturnValue(ok("D:\\Keen\\Lego Levels (2).zip"));
  show();
  await user.click(await screen.findByRole("checkbox", { name: /ZIP file/ }));
  // Packed, it takes less.
  expect(screen.getByText(/Size before compression: 12\.5 MB/)).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Choose folder…" }));
  expect(await screen.findByText("D:\\Keen\\Lego Levels (2).zip")).toBeInTheDocument();
  expect(screen.getByText("It goes into this file:")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Export" }));
  expect(commands.exportProfile).toHaveBeenCalledWith(
    "lego-levels",
    "D:\\Keen",
    expect.objectContaining({ zip: true }),
  );
});

test("Escape doesn't leave an export under way", async () => {
  const user = userEvent.setup();
  vi.mocked(open).mockResolvedValue("D:\\Keen");
  let finish: (v: { status: "ok"; data: string }) => void = () => {};
  vi.mocked(commands.exportProfile).mockReturnValue(new Promise((r) => (finish = r)));
  const { onClose } = show();
  await user.click(await screen.findByRole("button", { name: "Choose folder…" }));
  await screen.findByText("D:\\Keen\\Lego Levels (2)");
  await user.click(screen.getByRole("button", { name: "Export" }));
  await user.keyboard("{Escape}");
  expect(onClose).not.toHaveBeenCalled();
  finish({ status: "ok", data: "D:\\Keen\\Lego Levels (2)" });
  expect(await screen.findByText(/Exported to/)).toBeInTheDocument();
  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalled();
});

test("a game's version is in the title, as when removing it, and goes alone", async () => {
  show({ ...profile, modId: null, label: "Commander Keen 4" }, "v1.4 EGA");
  expect(
    await screen.findByRole("heading", { name: "Export Commander Keen 4 (v1.4 EGA)" }),
  ).toBeInTheDocument();
  expect(
    await screen.findByText(
      /^Copies version v1\.4 EGA with its saved games.*without the other versions/,
    ),
  ).toBeInTheDocument();
});

test("with nothing else to choose, the DOSBox config is the one choice", async () => {
  const user = userEvent.setup();
  vi.mocked(open).mockResolvedValue("D:\\Keen");
  vi.mocked(commands.exportPreview).mockReturnValue(
    ok({
      ...preview,
      kind: "game",
      folder: "D:\\Keen\\Commander Keen 4",
      canIncludeGame: false,
      baseMod: null,
      screenshots: 0,
      videos: 0,
      backups: 0,
      autoBackups: 0,
      archives: 0,
    }),
  );
  show({ ...profile, modId: null, playedOver: null, label: "Commander Keen 4" });
  // The ZIP option and the config.
  expect(await screen.findAllByRole("checkbox")).toHaveLength(2);
  expect(screen.getByRole("group", { name: "Included if you like:" })).toBeInTheDocument();
  await user.click(screen.getByRole("checkbox", { name: /DOSBox config file/ }));
  await user.click(screen.getByRole("button", { name: "Choose folder…" }));
  await screen.findByText("D:\\Keen\\Commander Keen 4");
  await user.click(screen.getByRole("button", { name: "Export" }));
  expect(commands.exportProfile).toHaveBeenCalledWith(
    "lego-levels",
    "D:\\Keen",
    expect.objectContaining({ dosboxConf: false }),
  );
});

test("a game's version without saves says it has none", async () => {
  vi.mocked(commands.exportPreview).mockReturnValue(ok({ ...preview, kind: "game", saves: 0 }));
  show({ ...profile, modId: null, label: "Commander Keen 4" }, "v1.4 EGA");
  expect(
    await screen.findByText(/It has no saved games, and those of the other versions/),
  ).toBeInTheDocument();
});
