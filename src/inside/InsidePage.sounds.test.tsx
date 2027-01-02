import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands } from "../bindings";
import { profile } from "../profile/ProfileDetail.fixtures";
import { empty, open, reset } from "./InsidePage.fixtures";

vi.mock(
  "@tanstack/react-router",
  async () => (await import("../profile/ProfileDetail.mocks")).router,
);
vi.mock("@tauri-apps/api/core", async () => (await import("./InsidePage.mocks")).core);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("../bindings", async () => (await import("./InsidePage.mocks")).insideBindings());

beforeEach(reset);

test("how many sounds and pieces of music are a mod's own", async () => {
  open({
    ...empty,
    sounds: {
      sounds: { total: 52, own: 12 },
      music: { total: 6, own: 6 },
      soundList: [],
      musicList: [],
    },
  });
  expect(await screen.findByText("52 sounds, 12 of them the mod's own")).toBeVisible();
  expect(screen.getByText("6 pieces of music, all the mod's own")).toBeVisible();
});

test("a game's sounds, without music in Keen 1", async () => {
  open({
    ...empty,
    sounds: {
      sounds: { total: 63, own: null },
      music: { total: 0, own: null },
      soundList: [],
      musicList: [],
    },
  });
  expect(await screen.findByText("63 sounds")).toBeVisible();
  expect(screen.getByRole("heading", { name: "Sounds" })).toBeVisible();
  expect(screen.queryByText(/music/)).toBeNull();
});

const heard = {
  sounds: { total: 2, own: 1 },
  music: { total: 2, own: 1 },
  soundList: [
    { number: 0, id: null, name: null, own: false, adlib: true, speaker: true },
    { number: 7, id: "burp", name: null, own: true, adlib: false, speaker: true },
  ],
  musicList: [
    { number: 1, title: "Shadowlands", levels: [], own: false, seconds: 21 },
    { number: 2, title: null, levels: [], own: true, seconds: 125 },
  ],
};

test("music and sounds to listen to, the mod's own first", async () => {
  vi.mocked(commands.insightSound).mockResolvedValue({ status: "ok", data: "x.wav" });
  vi.stubGlobal(
    "AudioContext",
    class {
      resume = () => Promise.resolve();
      close = () => Promise.resolve();
    },
  );
  open({ ...empty, sounds: heard });
  const own = await screen.findByRole("list", { name: "Music: The mod's own" });
  expect(within(own).getByRole("listitem")).toHaveTextContent(/Piece 2.*2:05/);
  const games = screen.getByRole("list", { name: "Music: From the game" });
  const row = within(games).getByRole("listitem");
  expect(row).toHaveTextContent(/Shadowlands.*0:21/);
  expect(own.compareDocumentPosition(games)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  vi.mocked(commands.insightSound).mockReturnValueOnce(new Promise(() => {}));
  await userEvent.click(screen.getByRole("button", { name: "Play: Shadowlands" }));
  expect(commands.insightSound).toHaveBeenLastCalledWith(profile.id, null, "music", 1);

  // It stays in reach while the page scrolls.
  const bar = screen.getByRole("region", { name: "Now playing" });
  expect(bar).toHaveTextContent(/Shadowlands.*0:21/);
  await userEvent.click(within(bar).getByRole("button", { name: "Stop the music" }));
  expect(screen.queryByRole("region", { name: "Now playing" })).toBeNull();

  // A failure shows with the piece, not above the list.
  await userEvent.click(screen.getByRole("button", { name: "Play: Shadowlands" }));
  expect((await screen.findByRole("alert")).closest("li")).toBe(row);

  // Open from the start, as one is the mod's own. The AdLib card doesn't play
  // it, the PC speaker does.
  expect(screen.getByRole("button", { name: "Play: Dopefish burps" })).toBeDisabled();
  await userEvent.click(screen.getByRole("button", { name: "Play: Sound 0" }));
  expect(commands.insightSound).toHaveBeenLastCalledWith(profile.id, null, "adlib", 0);
  await userEvent.click(screen.getByRole("button", { name: "PC speaker (in the computer)" }));
  await userEvent.click(screen.getByRole("button", { name: "Play: Dopefish burps" }));
  expect(commands.insightSound).toHaveBeenLastCalledWith(profile.id, null, "speaker", 7);
});

test("music of a Keen 1-3 mod by its file, with its levels", async () => {
  const levels = [
    { level: 2, note: "Carrot Village" },
    { level: 80, note: null },
  ];
  open({
    ...empty,
    sounds: {
      sounds: { total: 1, own: 0 },
      music: { total: 1, own: 1 },
      soundList: [
        { number: 6, id: null, name: "KEENJUMPSND", own: false, adlib: false, speaker: true },
      ],
      musicList: [{ number: 1, title: "mst02", levels, own: true, seconds: 60 }],
    },
  });
  expect(await screen.findByText("Level 2 (Carrot Village) · World map")).toBeVisible();
  // Its patch file may say nothing about sound.
  expect(screen.getByText("Its own sounds or music")).toBeVisible();
  // Folded, as none is the mod's own.
  const fold = screen.getByRole("button", { name: "Listen to the sounds" });
  expect(fold).toHaveAttribute("aria-expanded", "false");
  await userEvent.click(fold);
  // Only the PC speaker plays them: nothing to choose.
  expect(screen.queryByRole("button", { name: /AdLib/ })).toBeNull();
  expect(screen.getByRole("button", { name: "Play: Jump" })).toBeEnabled();
});

test("a game's sounds are open from the start", async () => {
  open(
    {
      ...empty,
      sounds: {
        sounds: { total: 1, own: null },
        music: { total: 0, own: null },
        soundList: [
          { number: 6, id: null, name: "KEENJUMPSND", own: null, adlib: false, speaker: true },
        ],
        musicList: [],
      },
    },
    false,
    [],
    { modId: null },
  );
  const jump = await screen.findByRole("button", { name: "Play: Jump" });
  // What the file calls it stays below.
  expect(jump).toHaveTextContent(/^JumpKEENJUMPSND$/);
});

test("says what sounds without names in the files are for, and folds away mere numbers", async () => {
  const sound = { name: null, own: null, adlib: true, speaker: true };
  const openWith = (ids: (string | null)[]) =>
    open(
      {
        ...empty,
        sounds: {
          sounds: { total: ids.length, own: null },
          music: { total: 0, own: null },
          soundList: ids.map((id, number) => ({ ...sound, number, id })),
          musicList: [],
        },
      },
      false,
      [],
      { modId: null },
    );
  const { unmount } = openWith(["burp", null]);
  expect(await screen.findByRole("button", { name: "Play: Dopefish burps" })).toBeVisible();
  expect(screen.getByRole("button", { name: "Play: Sound 1" })).toBeVisible();
  unmount();
  openWith([null, null]);
  const fold = await screen.findByRole("button", { name: "Listen to the sounds" });
  expect(fold).toHaveAttribute("aria-expanded", "false");
});
