import { expect, test } from "vitest";
import type { GameKeys } from "../bindings";
import { keysInEffect, padFor, sheetFor } from "./controlSheet";
import { quickSaveAvailable } from "./quicksave";

const noKeys: GameKeys = {
  up: null,
  down: null,
  left: null,
  right: null,
  jump: null,
  pogo: null,
  fire: null,
};
const keen1 = { id: "keen1", engine: "vorticons" } as const;
const keen4 = { id: "keen4", engine: "galaxy" } as const;
const dreams = { id: "kdreams", engine: "dreams" } as const;

const action = (sheet: ReturnType<typeof sheetFor>, name: string) =>
  sheet.actions.find((b) => b.action === name);

test("set keys replace the defaults and are marked", () => {
  const sheet = sheetFor(keen4, false, { ...noKeys, jump: 0x11, left: 0x1e }, true);
  expect(action(sheet, "jump")).toEqual({ keys: ["w"], action: "jump", changed: true });
  expect(action(sheet, "pogo")).toEqual({ keys: ["alt"], action: "pogo" });
  expect(sheet.moving.left).toEqual({ id: "a", changed: true });
  expect(sheet.moving.right).toEqual({ id: "right", changed: false });
});

test("Keen 1 shoots with the Fire key where the patch fits", () => {
  const sheet = sheetFor(keen1, true, { ...noKeys, fire: 0x25 }, true);
  expect(action(sheet, "fire")).toEqual({ keys: ["k"], action: "fire", changed: true });
});

test("without the patch, Keen 1 shoots with Jump and Pogo together", () => {
  const sheet = sheetFor(keen1, false, { ...noKeys, jump: 0x11, pogo: 0x12, fire: 0x25 }, true);
  expect(action(sheet, "fire")).toEqual({ keys: ["w", "e"], action: "fire", changed: true });
});

test("Keen Dreams throws with the Fire key and has no pogo", () => {
  const sheet = sheetFor(dreams, false, { ...noKeys, pogo: 0x12, fire: 0x25 }, true);
  expect(action(sheet, "throw")).toEqual({ keys: ["k"], action: "throw", changed: true });
  expect(action(sheet, "pogo")).toBeUndefined();
});

test("nothing set shows the games' defaults", () => {
  const moving = {
    up: { id: "up", changed: false },
    down: { id: "down", changed: false },
    left: { id: "left", changed: false },
    right: { id: "right", changed: false },
  };
  const galaxy = sheetFor(keen4, false, noKeys, true);
  expect(galaxy.moving).toEqual(moving);
  expect(galaxy.actions).toEqual([
    { keys: ["ctrl"], action: "jump" },
    { keys: ["alt"], action: "pogo" },
    { keys: ["space"], action: "fire" },
  ]);
  expect(action(sheetFor(keen1, true, noKeys, true), "fire")).toEqual({
    keys: ["space"],
    action: "fire",
    changed: true,
  });
  expect(action(sheetFor(keen1, false, noKeys, true), "fire")).toEqual({
    keys: ["ctrl", "alt"],
    action: "fire",
  });
});

test("the Fire key only shows where it's applied", () => {
  const keys = { ...noKeys, jump: 0x11, fire: 0x25 };
  // One-button firing off, so a mod's own patch keeps Space.
  expect(keysInEffect(keys, keen1, null, false).fire).toBeNull();
  expect(keysInEffect(keys, keen1, null, undefined).fire).toBeNull();
  expect(keysInEffect(keys, keen1, null, true).fire).toBe(0x25);
  // Keen 4's special demo has no such key in its file.
  expect(keysInEffect(keys, keen4, "keen4-demo", false)).toEqual({ ...keys, fire: null });
  expect(keysInEffect(keys, keen4, "keen4-1.4-ega", false)).toEqual(keys);
  expect(keysInEffect(keys, dreams, "kdreams-1.13", false)).toEqual(keys);
});

const pad = (sheet: ReturnType<typeof padFor>["play"], input: string) =>
  sheet.filter((b) => b.input === input).map((b) => b.label);

test("the window keys are those of BloogBase's mapper file, Ctrl on macOS too", () => {
  // keymap.rs: hand_scrshot "key 62 mod1", hand_video "key 64 mod1".
  expect(sheetFor(keen4, false, noKeys, true).window.map((b) => b.keys)).toEqual([
    ["alt", "enter"],
    ["ctrl", "f5"],
    ["ctrl", "f7"],
  ]);
});

test("the controller fires where the keyboard does", () => {
  expect(pad(padFor("galaxy", false, true).play, "x")).toEqual(["action.fire"]);
  expect(pad(padFor("vorticons", true, true).play, "rt")).toEqual(["action.fire"]);
  expect(pad(padFor("vorticons", false, true).play, "lt")).toEqual(["pad.fireBoth"]);
  const dreams = padFor("dreams", false, true).play;
  expect(pad(dreams, "x")).toEqual(["action.throw"]);
  expect(pad(dreams, "b")).toEqual([]);
});

test("each input has one job per layout", () => {
  for (const engine of ["vorticons", "galaxy", "dreams"] as const) {
    for (const quicksave of [true, false]) {
      const sheet = padFor(engine, true, quicksave);
      for (const layer of [sheet.play, sheet.menu]) {
        const inputs = layer.map((b) => b.input);
        expect(new Set(inputs).size).toBe(inputs.length);
      }
    }
  }
});

test("pressing the right stick takes a screenshot, View+LT records, in every series", () => {
  // keymap.rs: HOTKEYS.
  for (const engine of ["vorticons", "galaxy", "dreams"] as const) {
    const sheet = padFor(engine, true, true);
    expect(pad(sheet.play, "rs")).toEqual(["pad.screenshot"]);
    expect(pad(sheet.menu, "lt")).toEqual(["action.video"]);
    expect(pad(sheet.menu, "rt")).toEqual(["pad.fullscreen"]);
  }
});

test("View with the bumpers saves and loads, where there's QuickSave", () => {
  // keymap.rs: QUICKSAVE.
  for (const engine of ["vorticons", "galaxy", "dreams"] as const) {
    expect(pad(padFor(engine, true, true).menu, "rb")).toEqual(["pad.quicksave"]);
    expect(pad(padFor(engine, true, true).menu, "lb")).toEqual(["pad.quickload"]);
    expect(pad(padFor(engine, true, false).menu, "rb")).toEqual([]);
  }
  expect(padFor("galaxy", true, true).menu.find((b) => b.input === "lb")?.more).toBe("moreLetters");
  expect(pad(padFor("galaxy", true, false).menu, "lb")).toEqual(["pad.moreLetters"]);
  expect(pad(padFor("vorticons", true, false).menu, "lb")).toEqual([]);
});

test("Keen 1-3's save menu is on View+L3", () => {
  for (const quicksave of [true, false]) {
    expect(pad(padFor("vorticons", true, quicksave).menu, "ls")).toEqual(["pad.save"]);
  }
});

test.each([
  ["patchable", true],
  ["builtIn", true],
  ["modsOwn", true],
  ["otherVersion", false],
  ["modPatches", false],
  [null, false],
  [undefined, false],
] as const)("QuickSave %s: available %s", (status, available) => {
  expect(quickSaveAvailable(status)).toBe(available);
});

test("the keyboard lists F6 and F9, where there's QuickSave", () => {
  for (const game of [keen1, keen4, dreams]) {
    const keys = (quicksave: boolean) =>
      sheetFor(game, true, noKeys, quicksave)
        .game.filter((b) => ["f6", "f9"].includes(b.keys[0]))
        .map((b) => [b.keys, b.action]);
    expect(keys(true)).toEqual([
      [["f6"], "quicksave"],
      [["f9"], "quickload"],
    ]);
    expect(keys(false)).toEqual([]);
  }
});
