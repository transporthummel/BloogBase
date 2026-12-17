import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { commands, type GameLaunch, type LaunchPhase, type PlaySessionEnded } from "../bindings";
import { playPadSound } from "../gamepad/sounds";
import { LaunchOverlay } from "./LaunchOverlay";

vi.mock("../gamepad/sounds", () => ({ playPadSound: vi.fn() }));

const listeners: {
  launch?: (e: { payload: GameLaunch }) => void;
  ended?: (e: { payload: PlaySessionEnded }) => void;
} = {};

vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));

vi.mock("../bindings", () => ({
  commands: {
    listProfiles: vi.fn(),
    listGames: vi.fn(),
    profileCover: vi.fn(),
    listVariants: vi.fn(),
    cancelLaunch: vi.fn(),
  },
  events: {
    gameLaunch: {
      listen: vi.fn((f) => {
        listeners.launch = f;
        return Promise.resolve(() => {});
      }),
    },
    playSessionEnded: {
      listen: vi.fn((f) => {
        listeners.ended = f;
        return Promise.resolve(() => {});
      }),
    },
  },
}));

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [{ id: "pak-een", label: "Pak Een", gameId: "keen4", installId: "keen4-1" }],
  } as never);
  vi.mocked(commands.listGames).mockResolvedValue([] as never);
  vi.mocked(commands.profileCover).mockResolvedValue({ status: "ok", data: null });
});

function launch(phase: LaunchPhase, variant: string | null = null) {
  act(() => listeners.launch!({ payload: { profileId: "pak-een", phase, variant } }));
}

function renderOverlay() {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <LaunchOverlay />
    </QueryClientProvider>,
  );
}

test("covers the start until the window is up", async () => {
  renderOverlay();
  launch("starting");
  expect(await screen.findByRole("status")).toHaveTextContent("Starting Pak Een…");
  launch("shown");
  expect(screen.queryByRole("status")).not.toBeInTheDocument();
});

test("shows the cover of the variant starting, not of the one played before", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [
      {
        id: "pak-een",
        label: "Pak Een",
        gameId: "keen4",
        installId: "keen4-1",
        activeVariant: { id: "easy" },
      },
    ],
  } as never);
  vi.mocked(commands.profileCover).mockImplementation(async (_, variant) => ({
    status: "ok",
    data: { path: `C:/covers/${variant}.png`, scrambled: false },
  }));
  renderOverlay();
  launch("starting", "hard");
  const status = await screen.findByRole("status");
  // Nothing until the cover is there: no placeholder flashes up before it.
  expect(status).not.toHaveTextContent(/^4/);
  await vi.waitFor(() => expect(status.querySelector("img")?.src).toContain("hard.png"));
  expect(commands.profileCover).not.toHaveBeenCalledWith("pak-een", "easy");
});

test("names the variant starting in brackets", async () => {
  const variant = (id: string, name: string, de: string) => ({
    id,
    name,
    translations: { de: { name: de, description: null } },
  });
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [
      {
        id: "pak-een",
        label: "Pak Een",
        gameId: "keen4",
        installId: "keen4-1",
        variantCount: 2,
        activeVariant: variant("easy", "Easy", "Leicht"),
      },
    ],
  } as never);
  vi.mocked(commands.listVariants).mockResolvedValue({
    status: "ok",
    data: {
      variants: [
        { variant: variant("hard", "Hard", "Schwer"), active: false },
        { variant: variant("easy", "Easy", "Leicht"), active: true },
      ],
    },
  } as never);
  renderOverlay();
  launch("starting");
  expect(await screen.findByRole("status")).toHaveTextContent("Starting Pak Een (Easy)…");
  launch("shown");
  // Asked for another: that one, before the profile list knows it's played.
  launch("starting", "hard");
  expect(await screen.findByText("Starting Pak Een (Hard)…")).toBeInTheDocument();
});

test("a source mod shows its own placeholder, not its game's episode", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [
      {
        id: "pak-een",
        label: "Pak Een",
        gameId: "kdreams",
        installId: "kd-1",
        standalone: true,
        sourceMod: true,
      },
    ],
  } as never);
  renderOverlay();
  launch("starting");
  const status = await screen.findByRole("status");
  await vi.waitFor(() => expect(status.querySelector(".bg-source")).toHaveTextContent("+"));
  expect(status).not.toHaveTextContent(/^D/);
});

test("goes when the game fails or ends before, or on a click", async () => {
  renderOverlay();
  launch("starting");
  await screen.findByRole("status");
  launch("failed");
  expect(screen.queryByRole("status")).not.toBeInTheDocument();

  launch("starting");
  await screen.findByRole("status");
  act(() =>
    listeners.ended!({
      payload: {
        profileId: "pak-een",
        exitCode: 1,
        seconds: 0,
        message: null,
        startProblem: false,
        noWorld: false,
        repaired: [],
      },
    }),
  );
  expect(screen.queryByRole("status")).not.toBeInTheDocument();

  launch("starting");
  fireEvent.mouseDown(await screen.findByRole("status"));
  expect(screen.queryByRole("status")).not.toBeInTheDocument();
});

test("Escape calls the start off; a click only takes the overlay away", async () => {
  renderOverlay();
  launch("starting");
  fireEvent.mouseDown(await screen.findByRole("status"));
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(commands.cancelLaunch).not.toHaveBeenCalled();

  launch("starting");
  await screen.findByRole("status");
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(commands.cancelLaunch).toHaveBeenCalledWith("pak-een");
  expect(screen.queryByRole("status")).not.toBeInTheDocument();
});

test("a start with the controller plays the jingle, one with the mouse doesn't", async () => {
  renderOverlay();
  launch("starting");
  expect(playPadSound).not.toHaveBeenCalled();
  launch("shown");

  document.documentElement.dataset.input = "pad";
  launch("starting");
  delete document.documentElement.dataset.input;
  expect(playPadSound).toHaveBeenCalledExactlyOnceWith("start");
});

test("names a game's version in brackets when it has several", async () => {
  const game = (id: string, versionId: string, addedAt: number) => ({
    id,
    label: "Commander Keen 4",
    gameId: "keen4",
    installId: id,
    versionId,
    modId: null,
    addedAt,
    lastPlayedAt: null,
  });
  vi.mocked(commands.listGames).mockResolvedValue([
    {
      id: "keen4",
      title: "Commander Keen 4",
      versions: [
        { id: "v14", label: "v1.4 EGA" },
        { id: "v10", label: "v1.0 EGA" },
      ],
    },
  ] as never);
  vi.mocked(commands.listProfiles).mockResolvedValue({
    status: "ok",
    data: [game("pak-een", "v10", 2), game("keen4-2", "v14", 1)],
  } as never);
  renderOverlay();
  launch("starting");
  await vi.waitFor(() =>
    expect(screen.getByRole("status")).toHaveTextContent("Starting Commander Keen 4 (v1.0 EGA)…"),
  );
});
