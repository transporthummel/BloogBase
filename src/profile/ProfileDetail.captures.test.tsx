import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { commands, type Video } from "../bindings";
import { ok, renderDetail, shot, stubDetail } from "./ProfileDetail.fixtures";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));
vi.mock("@tanstack/react-router", async () => (await import("./ProfileDetail.mocks")).router);
vi.mock("@uiw/react-codemirror", async () => (await import("./ProfileDetail.mocks")).codeMirror);
vi.mock("../bindings", async () => (await import("./ProfileDetail.mocks")).bindings());

beforeEach(stubDetail);

test("screenshots open in a viewer and delete after a second click", async () => {
  vi.mocked(commands.listScreenshots).mockResolvedValue(
    ok([shot("image0002.png", 1_700_000_100), shot("image0001.png", 1_700_000_000)]),
  );
  vi.mocked(commands.deleteScreenshot).mockResolvedValue(ok(null));
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: /^Screenshots/ }));
  const thumbs = await screen.findAllByRole("button", { name: /^Screenshot from/ });
  expect(thumbs).toHaveLength(2);
  await userEvent.click(thumbs[1]);
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText("2 of 2")).toBeInTheDocument();
  expect(within(dialog).getByRole("img")).toHaveAttribute(
    "src",
    "asset:///data/profiles/keen4-1/capture/image0001.png",
  );
  await userEvent.click(within(dialog).getByRole("button", { name: "Newer screenshot" }));
  expect(within(dialog).getByText("1 of 2")).toBeInTheDocument();

  await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
  expect(commands.deleteScreenshot).not.toHaveBeenCalled();
  await userEvent.click(within(dialog).getByRole("button", { name: "Really delete?" }));
  expect(commands.deleteScreenshot).toHaveBeenCalledWith("keen4-1", "image0002.png");
});

test("a tab copies its screenshots to a folder", async () => {
  vi.mocked(commands.listScreenshots).mockResolvedValue(ok([shot("image0001.png", 1)]));
  vi.mocked(openDialog).mockResolvedValue("C:/Keepers");
  vi.mocked(commands.copyCaptures).mockResolvedValue(
    ok({ files: 1, folders: ["C:/Keepers/Keen 4"] }),
  );
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: /^Screenshots/ }));
  await userEvent.click(await screen.findByRole("button", { name: "Copy to a folder…" }));
  // Only screenshots, not the videos too.
  expect(commands.copyCaptures).toHaveBeenCalledWith(["keen4-1"], "screenshot", "C:/Keepers");
  expect(await screen.findByText(/^Copied 1 file to:/)).toHaveTextContent("C:/Keepers/Keen 4");
});

test("videos show their first frame and length, and open in a player", async () => {
  const video = (file: string, takenAt: number, thumbnail: string | null): Video => ({
    file,
    path: `/data/profiles/keen4-1/capture/${file}`,
    takenAt,
    size: 1000,
    duration: thumbnail ? 75 : null,
    thumbnail,
  });
  vi.mocked(commands.listVideos).mockResolvedValue(
    ok([
      video("video0002.avi", 1_700_000_100, null),
      video("video0001.avi", 1_700_000_000, "/thumbs/video0001.avi.png"),
    ]),
  );
  // Nothing recorded yet, so nothing to draw in jsdom.
  vi.mocked(commands.videoIndex).mockResolvedValue(
    ok({ width: 320, height: 200, frameUs: 14_286, frames: [], keyFrames: [], audio: null }),
  );
  vi.mocked(commands.deleteVideo).mockResolvedValue(ok(null));
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: /^Videos/ }));
  const tiles = await screen.findAllByRole("button", { name: /^Video from/ });
  expect(tiles).toHaveLength(2);
  expect(tiles[1]).toHaveTextContent("1:15");
  expect(tiles[1].querySelector("img")).toHaveAttribute("src", "asset:///thumbs/video0001.avi.png");
  expect(tiles[0].querySelector("img")).toBeNull();

  await userEvent.click(tiles[1]);
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByRole("slider", { name: "Position" })).toBeInTheDocument();
  await vi.waitFor(() =>
    expect(commands.videoIndex).toHaveBeenCalledWith("keen4-1", "video0001.avi"),
  );
  expect(within(dialog).getByRole("button", { name: "Play" })).toBeDisabled();
  await userEvent.click(within(dialog).getByRole("button", { name: "Newer video" }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Really delete?" }));
  expect(commands.deleteVideo).toHaveBeenCalledWith("keen4-1", "video0002.avi");
});
