import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands, type ExportSummary } from "../bindings";
import { ImportExport } from "./ImportExport";

const navigate = vi.fn();
vi.mock("@tanstack/react-router", () => ({ useNavigate: () => navigate }));
vi.mock("../bindings", () => ({ commands: { importExport: vi.fn() } }));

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
  existing: null,
  missingBaseMod: null,
  missingGame: false,
  changed: 0,
};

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
    missingBaseMod: "Lego Keen",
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
  });
});

test("can't import a game's export that makes no game into a library without it", () => {
  show({ ...game, gameToImport: false, missingGame: true });
  expect(screen.getByText(/no copy of Commander Keen in Keen Dreams/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Import" })).toBeDisabled();
});
