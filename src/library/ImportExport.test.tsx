import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import {
  commands,
  type ExportSummary,
  type Game,
  type IndexMod,
  type Install,
  type Job,
  type Mod,
} from "../bindings";
import { ImportExport } from "./ImportExport";

const navigate = vi.fn();
vi.mock("@tanstack/react-router", () => ({ useNavigate: () => navigate }));
vi.mock("../bindings", () => ({
  commands: {
    importExport: vi.fn(),
    listGames: vi.fn(),
    listInstalls: vi.fn(),
    listMods: vi.fn(),
    indexMods: vi.fn(),
    installIndexMod: vi.fn(),
    freeGames: vi.fn(),
    installFreeGame: vi.fn(),
    listJobs: vi.fn(),
  },
}));

const ok = <T,>(data: T) => Promise.resolve({ status: "ok" as const, data });

const summary: ExportSummary = {
  kind: "mod",
  name: "Clouds Unseen",
  gameId: "keen4",
  versionId: "keen4-1.4-ega",
  appVersion: "1.5.0",
  exportedAt: 1_764_460_800,
  indexId: "clouds-unseen",
  saves: 5,
  variants: 1,
  worlds: 0,
  captures: 3,
  backups: 2,
  gameToImport: true,
  gameFiles: true,
  existing: null,
  missingBaseMod: null,
  missingGame: false,
  requires: [],
  copies: [],
  changed: 0,
};

const keen4: Game = {
  id: "keen4",
  title: "Commander Keen 4: Secret of the Oracle",
  shortTitle: "Keen 4",
  engine: "galaxy",
  executables: ["KEEN4E.EXE"],
  requiredFiles: [],
  dataFiles: [],
  saves: [],
  stateFiles: [],
  versions: [
    { id: "keen4-1.4-ega", label: "v1.4 EGA", files: {}, shareware: false, original: null },
    { id: "keen4-1.4-cga", label: "v1.4 CGA", files: {}, shareware: false, original: null },
  ],
};

const copy = (id: string, versionId: string): Install => ({
  id,
  gameId: "keen4",
  versionId,
  label: keen4.title,
  source: "folder",
  path: "/x",
  addedAt: 0,
});

function show(s: ExportSummary = summary) {
  const client = new QueryClient();
  const onDone = vi.fn();
  render(
    <QueryClientProvider client={client}>
      <ImportExport
        path={"D:\\Keen\\Clouds Unseen"}
        summary={s}
        onCancel={vi.fn()}
        onDone={onDone}
      />
    </QueryClientProvider>,
  );
  return { onDone };
}

beforeEach(() => {
  vi.mocked(commands.importExport).mockReset();
  vi.mocked(commands.installFreeGame).mockReset();
  vi.mocked(commands.listGames).mockResolvedValue([keen4]);
  vi.mocked(commands.listInstalls).mockReturnValue(ok([]));
  vi.mocked(commands.listMods).mockReturnValue(ok([]));
  vi.mocked(commands.indexMods).mockReturnValue(ok([]));
  vi.mocked(commands.installIndexMod).mockReset();
  vi.mocked(commands.freeGames).mockReturnValue(ok([]));
  vi.mocked(commands.listJobs).mockResolvedValue([]);
  navigate.mockReset();
});

test("imports an export with what the player ticked and opens its page", async () => {
  const user = userEvent.setup();
  vi.mocked(commands.importExport).mockReturnValue(ok({ profileId: "clouds-unseen", games: [] }));
  const { onDone } = show();
  expect(screen.getByText("5 saved games")).toBeInTheDocument();
  expect(screen.getByText(/1 other variant/)).toBeInTheDocument();
  expect(screen.getByRole("checkbox", { name: /Add the game/ })).toBeChecked();
  await user.click(screen.getByRole("checkbox", { name: /Screenshots and videos \(3\)/ }));
  expect(screen.getByRole("checkbox", { name: /Backups \(2\)/ })).toBeChecked();
  await user.click(screen.getByRole("button", { name: "Import" }));
  expect(commands.importExport).toHaveBeenCalledWith("D:\\Keen\\Clouds Unseen", {
    withGame: true,
    captures: false,
    backups: true,
    installId: null,
  });
  expect(onDone).toHaveBeenCalled();
  expect(navigate).toHaveBeenCalledWith({
    to: "/profiles/$profileId",
    params: { profileId: "clouds-unseen" },
  });
});

test("says what an import replaces or misses", () => {
  show({
    ...summary,
    existing: "clouds-unseen",
    gameToImport: false,
    missingBaseMod: { name: "Lego Keen", indexId: null },
    changed: 2,
  });
  expect(screen.getByText(/in your library already/)).toBeInTheDocument();
  expect(screen.getByText(/2 files of the mod changed/)).toBeInTheDocument();
  expect(screen.getByText(/needs Lego Keen/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Import" })).toBeDisabled();
  expect(screen.queryByRole("checkbox", { name: /Add the game/ })).not.toBeInTheDocument();
});

const game: ExportSummary = {
  ...summary,
  kind: "game",
  name: "Commander Keen in Keen Dreams (v1.13)",
  gameId: "dreams",
  versionId: "dreams-1.13",
  indexId: null,
  variants: 0,
  captures: 0,
  backups: 0,
};

test("brings a game's export with its game, not asking", async () => {
  const user = userEvent.setup();
  vi.mocked(commands.importExport).mockReturnValue(ok({ profileId: "dreams-1", games: [] }));
  show(game);
  expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Import" }));
  expect(commands.importExport).toHaveBeenCalledWith("D:\\Keen\\Clouds Unseen", {
    withGame: true,
    captures: false,
    backups: false,
    installId: null,
  });
});

test("can't import a game's export that makes no game into a library without it", () => {
  show({ ...game, gameToImport: false, missingGame: true });
  expect(screen.getByText(/no copy of Commander Keen in Keen Dreams/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Import" })).toBeDisabled();
});

const waiting: ExportSummary = {
  ...summary,
  gameToImport: false,
  gameFiles: false,
  missingGame: true,
};

test("gets a free copy of the game a mod waits for, as when installed", async () => {
  const user = userEvent.setup();
  vi.mocked(commands.freeGames).mockReturnValue(
    ok([{ gameId: "keen4", versionId: "keen4-1.4-ega", setup: true, size: 1, installed: false }]),
  );
  vi.mocked(commands.installFreeGame).mockResolvedValue({
    id: 7,
    kind: "freeGame",
    subject: "keen4-1.4-ega",
    phase: "done",
    received: 1,
    total: 1,
    error: null,
  });
  vi.mocked(commands.importExport).mockReturnValue(ok({ profileId: "clouds-unseen", games: [] }));
  show({ ...waiting, requires: ["keen4-1.4-ega"] });
  expect(await screen.findByText("With Keen 4 v1.4 EGA (shareware)")).toBeInTheDocument();
  expect(screen.queryByText(/the mod waits for it/)).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Import" }));
  expect(commands.installFreeGame).toHaveBeenCalledWith("keen4-1.4-ega");
  await vi.waitFor(() => expect(commands.importExport).toHaveBeenCalled());
});

test("says a mod waits for its game when no free one fits", async () => {
  vi.mocked(commands.freeGames).mockReturnValue(
    ok([{ gameId: "keen4", versionId: "keen4-1.4-ega", setup: true, size: 1, installed: false }]),
  );
  show({ ...waiting, requires: ["keen4-1.2-ega"] });
  expect(await screen.findByText(/the mod waits for it/)).toBeInTheDocument();
  expect(screen.queryByText(/shareware/)).not.toBeInTheDocument();
});

test("says a mod waits for the game its export brought too little of", async () => {
  vi.mocked(commands.freeGames).mockReturnValue(
    ok([{ gameId: "keen4", versionId: "keen4-1.4-ega", setup: true, size: 1, installed: false }]),
  );
  show({ ...waiting, gameFiles: true });
  expect(await screen.findByText(/the mod waits for it/)).toBeInTheDocument();
  expect(screen.queryByText(/shareware/)).not.toBeInTheDocument();
});

test("puts a mod on the copy of its game it fits, as when installed", async () => {
  const user = userEvent.setup();
  vi.mocked(commands.listInstalls).mockReturnValue(
    ok([
      copy("keen4-1", "keen4-1.4-cga"),
      copy("keen4-2", "keen4-1.4-ega"),
      copy("keen4-3", "keen4-1.0"),
    ]),
  );
  vi.mocked(commands.importExport).mockReturnValue(ok({ profileId: "clouds-unseen", games: [] }));
  show({ ...summary, gameToImport: false, copies: ["keen4-2", "keen4-1"] });
  const playOn = await screen.findByRole("combobox", { name: "Play with" });
  expect(playOn).toHaveValue("keen4-2");
  expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([
    "Keen 4 (v1.4 EGA)",
    "Keen 4 (v1.4 CGA)",
  ]);
  await user.selectOptions(playOn, "keen4-1");
  await user.click(screen.getByRole("button", { name: "Import" }));
  expect(commands.importExport).toHaveBeenCalledWith(
    "D:\\Keen\\Clouds Unseen",
    expect.objectContaining({ installId: "keen4-1" }),
  );
});

test("leaves a mod in the library on its copy", async () => {
  vi.mocked(commands.listInstalls).mockReturnValue(
    ok([copy("keen4-1", "keen4-1.4-cga"), copy("keen4-2", "keen4-1.4-ega")]),
  );
  show({
    ...summary,
    gameToImport: false,
    existing: "clouds-unseen",
    copies: ["keen4-2", "keen4-1"],
  });
  await screen.findByText(/in your library already/);
  expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
});

const fromIndex = (id: string, more: Partial<IndexMod["entry"]> = {}): IndexMod => ({
  entry: {
    id,
    name: id,
    game: "keen4",
    requires: [],
    authors: [],
    added: "2026-01-01",
    type: "episode",
    links: {},
    downloads: [{ url: "https://x/y.zip", sha256: "00", size: 1 }],
    recipe: { type: "episode" },
    ...more,
  },
  modId: null,
  updateAvailable: false,
  new: false,
});

const doneJob = (kind: Job["kind"], subject: string): Job => ({
  id: 9,
  kind,
  subject,
  phase: "done",
  received: 1,
  total: 1,
  error: null,
});

test("installs the mod it's played over from the mod list first", async () => {
  const user = userEvent.setup();
  vi.mocked(commands.listInstalls).mockReturnValue(ok([copy("keen4-1", "keen4-1.4-ega")]));
  vi.mocked(commands.indexMods).mockReturnValue(ok([fromIndex("lego-keen")]));
  vi.mocked(commands.installIndexMod).mockImplementation(async () => {
    vi.mocked(commands.listMods).mockReturnValue(ok([{ id: "lego", indexId: "lego-keen" } as Mod]));
    return doneJob("mod", "lego-keen");
  });
  vi.mocked(commands.importExport).mockReturnValue(ok({ profileId: "lego-levels", games: [] }));
  show({
    ...summary,
    name: "Lego Levels",
    gameToImport: false,
    missingBaseMod: { name: "Lego Keen", indexId: "lego-keen" },
    copies: ["keen4-1"],
  });
  expect(
    await screen.findByText("Played over Lego Keen, which is installed with it"),
  ).toBeInTheDocument();
  expect(screen.queryByText(/needs Lego Keen/)).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Import" }));
  expect(commands.installIndexMod).toHaveBeenCalledWith("lego-keen", "keen4-1", false, null);
  await vi.waitFor(() =>
    expect(commands.importExport).toHaveBeenCalledWith(
      "D:\\Keen\\Clouds Unseen",
      expect.objectContaining({ installId: "keen4-1" }),
    ),
  );
});

test("levels over a mod from the list that needs no game need none either", async () => {
  const user = userEvent.setup();
  vi.mocked(commands.freeGames).mockReturnValue(
    ok([{ gameId: "keen4", versionId: "keen4-1.4-ega", setup: true, size: 1, installed: false }]),
  );
  vi.mocked(commands.indexMods).mockReturnValue(ok([fromIndex("episode-x", { standalone: true })]));
  vi.mocked(commands.installIndexMod).mockResolvedValue(doneJob("mod", "episode-x"));
  vi.mocked(commands.importExport).mockReturnValue(ok({ profileId: "rooms", games: [] }));
  show({
    ...waiting,
    missingBaseMod: { name: "Episode X", indexId: "episode-x" },
  });
  await screen.findByText("Played over Episode X, which is installed with it");
  expect(screen.queryByText(/shareware/)).not.toBeInTheDocument();
  expect(screen.queryByText(/the mod waits for it/)).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Import" }));
  expect(commands.installIndexMod).toHaveBeenCalledWith("episode-x", null, true, null);
  await vi.waitFor(() => expect(commands.importExport).toHaveBeenCalled());
  expect(commands.installFreeGame).not.toHaveBeenCalled();
});

test("gets the free version the mod below needs, then that mod on it", async () => {
  const user = userEvent.setup();
  vi.mocked(commands.freeGames).mockReturnValue(
    ok([
      { gameId: "keen4", versionId: "keen4-1.4-ega", setup: true, size: 1, installed: false },
      { gameId: "keen4", versionId: "keen4-1.4-cga", setup: true, size: 1, installed: false },
    ]),
  );
  vi.mocked(commands.installFreeGame).mockImplementation(async () => {
    vi.mocked(commands.listInstalls).mockReturnValue(ok([copy("keen4-1", "keen4-1.4-cga")]));
    return doneJob("freeGame", "keen4-1.4-cga");
  });
  vi.mocked(commands.indexMods).mockReturnValue(
    ok([fromIndex("lego-keen", { requires: ["keen4-1.4-cga"] })]),
  );
  vi.mocked(commands.installIndexMod).mockResolvedValue(doneJob("mod", "lego-keen"));
  vi.mocked(commands.importExport).mockReturnValue(ok({ profileId: "lego-levels", games: [] }));
  show({ ...waiting, missingBaseMod: { name: "Lego Keen", indexId: "lego-keen" } });
  expect(await screen.findByText("With Keen 4 v1.4 CGA (shareware)")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Import" }));
  expect(commands.installFreeGame).toHaveBeenCalledWith("keen4-1.4-cga");
  await vi.waitFor(() =>
    expect(commands.installIndexMod).toHaveBeenCalledWith("lego-keen", "keen4-1", false, null),
  );
  await vi.waitFor(() =>
    expect(commands.importExport).toHaveBeenCalledWith(
      "D:\\Keen\\Clouds Unseen",
      expect.objectContaining({ installId: "keen4-1" }),
    ),
  );
});
