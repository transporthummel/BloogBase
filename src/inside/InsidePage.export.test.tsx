import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands, type Mod, type Profile, type ProfileWorlds } from "../bindings";
import i18n from "../i18n";
import { profile } from "../profile/ProfileDetail.fixtures";
import { empty, exportFrom, level, open, reset } from "./InsidePage.fixtures";

vi.mock(
  "@tanstack/react-router",
  async () => (await import("../profile/ProfileDetail.mocks")).router,
);
vi.mock("@tauri-apps/api/core", async () => (await import("./InsidePage.mocks")).core);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("../bindings", async () => (await import("./InsidePage.mocks")).insideBindings());

beforeEach(reset);

test("exports the pictures of all levels into a folder named after the mod", async () => {
  vi.mocked(commands.listMods).mockResolvedValue({
    status: "ok",
    data: [{ id: "m", version: "1.2" } as Mod],
  });
  vi.mocked(commands.profileWorlds).mockResolvedValue({
    status: "ok",
    data: {
      definition: {},
      active: 6,
      worlds: [{ id: 6, name: "Mine", seed: 666, options: {} }],
    } as unknown as ProfileWorlds,
  });
  vi.mocked(commands.exportLevelPictures).mockResolvedValue({
    status: "ok",
    data: { folder: "D:\\Pictures\\Random", levels: 3, missing: 1 },
  });
  const levels = [
    level(1, { name: "The Attic" }),
    level(2),
    level(80, { kind: "worldMap" }),
    level(81, { kind: "scene" }),
    level(90, { kind: "scene" }),
  ];
  open({ ...empty, levels }, false, [{ number: 1, image: "data:x" }], {
    label: "Random",
    worlds: true,
    activeVariant: { id: "easy", name: "Easy" } as Profile["activeVariant"],
  });
  expect(await screen.findByRole("heading", { name: "Random (Easy, Mine)" })).toBeVisible();
  // Calling the folder dialog off exports nothing.
  vi.mocked(openDialog).mockResolvedValueOnce(null);
  await exportFrom("Level pictures…");
  expect(commands.exportLevelPictures).not.toHaveBeenCalled();
  vi.mocked(openDialog).mockResolvedValueOnce("D:\\Pictures");
  await exportFrom("Level pictures…");
  expect(await screen.findByText(/Exported 3 levels to/)).toBeVisible();
  expect(screen.getByText(/can't draw 1 level,/)).toBeVisible();
  vi.mocked(commands.openExportFolder).mockResolvedValue({ status: "ok", data: null });
  await userEvent.click(screen.getByRole("button", { name: "Open folder" }));
  expect(commands.openExportFolder).toHaveBeenCalledWith("D:\\Pictures\\Random");
  expect(commands.exportLevelPictures).toHaveBeenCalledWith(
    profile.id,
    "easy",
    [
      { number: 1, name: "The Attic" },
      { number: 2, name: "Level 2" },
      { number: 80, name: "World map" },
      { number: 81, name: "Ending" },
      { number: 90, name: "Title and menus" },
    ],
    "D:\\Pictures",
    "Random (v1.2, Easy, Seed 666)",
  );
});

test("exports have English names in the German app too", async () => {
  await i18n.changeLanguage("de");
  try {
    vi.mocked(commands.listMods).mockResolvedValue({ status: "ok", data: [{ id: "m" } as Mod] });
    vi.mocked(commands.profileWorlds).mockResolvedValue({
      status: "ok",
      data: {
        definition: {},
        active: 2,
        worlds: [{ id: 2, name: null, seed: null, options: {} }],
      } as unknown as ProfileWorlds,
    });
    vi.mocked(commands.exportLevelPictures).mockResolvedValue({
      status: "ok",
      data: { folder: "D:\\K", levels: 1, missing: 0 },
    });
    vi.mocked(commands.exportSounds).mockResolvedValue({
      status: "ok",
      data: { folder: "D:\\K", files: 2 },
    });
    vi.mocked(openDialog).mockResolvedValue("D:\\");
    open(
      {
        ...empty,
        levels: [level(80, { kind: "worldMap" })],
        sounds: {
          sounds: { total: 1, own: null },
          music: { total: 1, own: null },
          soundList: [{ number: 3, id: null, name: null, own: null, adlib: true, speaker: false }],
          musicList: [{ number: 1, title: null, levels: [], own: null, seconds: 13 }],
        },
      },
      false,
      [{ number: 80, image: "data:x" }],
      {
        label: "Random",
        worlds: true,
        activeVariant: {
          id: "easy",
          name: "Easy",
          translations: { de: { name: "Leicht" } },
        } as unknown as Profile["activeVariant"],
      },
    );
    await exportFrom("Levelbilder…", "Exportieren");
    await screen.findByText(/1 Level exportiert nach/);
    expect(vi.mocked(commands.exportLevelPictures).mock.calls[0].slice(2)).toEqual([
      [{ number: 80, name: "World map" }],
      "D:\\",
      "Random (Easy, World 2)",
    ]);
    await exportFrom("Geräusche und Musik…", "Exportieren");
    await screen.findByText(/2 Dateien exportiert nach/);
    expect(vi.mocked(commands.exportSounds).mock.calls[0].slice(2)).toEqual([
      [
        { kind: "music", number: 1, name: "Piece 1", folder: "Music" },
        { kind: "adlib", number: 3, name: "Sound 3", folder: "Sounds (AdLib)" },
      ],
      "D:\\",
      "Random (Easy, World 2) - Sounds and music",
    ]);
  } finally {
    await i18n.changeLanguage("en");
  }
});

test("a game's folder has its version", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([
    { id: "keen4", versions: [{ id: "v14", label: "v1.4 EGA" }] },
  ] as never);
  vi.mocked(commands.exportLevelPictures).mockResolvedValue({
    status: "ok",
    data: { folder: "D:\\K", levels: 1, missing: 0 },
  });
  vi.mocked(openDialog).mockResolvedValueOnce("D:\\");
  open({ ...empty, levels: [level(1)] }, false, [{ number: 1, image: "data:x" }], {
    label: "Commander Keen 4",
    modId: null,
    gameId: "keen4",
    versionId: "v14",
  });
  expect(await screen.findByText("What's inside? · v1.4 EGA")).toBeVisible();
  await exportFrom("Level pictures…");
  await screen.findByText(/Exported 1 level to/);
  expect(vi.mocked(commands.exportLevelPictures).mock.calls[0][4]).toBe(
    "Commander Keen 4 (v1.4 EGA)",
  );
});

test("exports music, and sounds as from each card that has them", async () => {
  vi.mocked(commands.listMods).mockResolvedValue({
    status: "ok",
    data: [{ id: "m", version: "1.2" } as Mod],
  });
  vi.mocked(commands.exportSounds).mockResolvedValue({
    status: "ok",
    data: { folder: "D:\\Sounds\\Random", files: 3 },
  });
  open(
    {
      ...empty,
      sounds: {
        sounds: { total: 2, own: null },
        music: { total: 1, own: null },
        soundList: [
          { number: 0, id: null, name: null, own: null, adlib: true, speaker: true },
          { number: 7, id: null, name: "JUMP", own: null, adlib: false, speaker: false },
        ],
        musicList: [{ number: 1, title: "Ancients", levels: [], own: null, seconds: 13 }],
      },
    },
    false,
    [],
    { label: "Random" },
  );
  vi.mocked(openDialog).mockResolvedValueOnce("D:\\Sounds");
  await exportFrom("Sounds and music…");
  expect(await screen.findByText(/Exported 3 files to/)).toBeVisible();
  expect(commands.exportSounds).toHaveBeenCalledWith(
    profile.id,
    null,
    [
      { kind: "music", number: 1, name: "Ancients", folder: "Music" },
      { kind: "adlib", number: 0, name: "Sound 0", folder: "Sounds (AdLib)" },
      { kind: "speaker", number: 0, name: "Sound 0", folder: "Sounds (PC Speaker)" },
    ],
    "D:\\Sounds",
    "Random (v1.2) - Sounds and music",
  );
});

test("exports pictures of characters and items with English names", async () => {
  await i18n.changeLanguage("de");
  try {
    vi.mocked(commands.listMods).mockResolvedValue({ status: "ok", data: [{ id: "m" } as Mod] });
    const image = "data:image/png;base64,x";
    const levels = [{ level: 1, easy: 1, normal: 1, hard: 1 }];
    const thing = { look: 0, image, points: null, levels };
    vi.mocked(commands.insightThings).mockResolvedValue({
      status: "ok",
      data: {
        enemies: [
          { ...thing, id: "Commander Keen", levels: [] },
          // Without a picture.
          { ...thing, id: "heart", image: null },
        ],
        items: [
          { ...thing, id: "points500", points: 500 },
          { ...thing, id: "points500", points: 500, look: 1 },
          { ...thing, id: "raygun" },
          { ...thing, id: "drop" },
        ],
        sprites: true,
        ownNames: false,
      },
    });
    vi.mocked(commands.exportThings).mockResolvedValue({
      status: "ok",
      data: { folder: "D:\\K", files: 5 },
    });
    vi.mocked(openDialog).mockResolvedValueOnce("D:\\");
    open(empty, false, [], { label: "Random" });
    await exportFrom("Figuren und Gegenstände…", "Exportieren");
    expect(await screen.findByText(/5 Bilder exportiert nach/)).toBeVisible();
    expect(commands.exportThings).toHaveBeenCalledWith(
      profile.id,
      null,
      [
        { id: "Commander Keen", look: 0, name: "Commander Keen", folder: "Enemies and characters" },
        { id: "points500", look: 0, name: "500 points", folder: "Items" },
        { id: "points500", look: 1, name: "500 points", folder: "Items" },
        { id: "raygun", look: 0, name: "Raygun", folder: "Items" },
        { id: "drop", look: 0, name: "Drop", folder: "Items" },
      ],
      "D:\\",
      "Random - Characters and items",
    );
  } finally {
    await i18n.changeLanguage("en");
  }
});
