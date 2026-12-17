import type { Engine, Firing, Game, GameKeys } from "../bindings";
import type { NamedButton } from "../gamepad/buttons";
import { keyId } from "../settings/scancodes";

/** Keys pressed together, e.g. `["ctrl", "alt"]`. Letters and digits stand for themselves. */
export type Chord = string[];

export interface Binding {
  keys: Chord;
  /** Under `controls.action` (`controls.cheat` for cheats). */
  action: string;
  /** BloogBase changed it from what the game shipped with: its settings or one-button firing. */
  changed?: boolean;
}

/** A game's default keys and its known cheats, all usable without start parameters. */
export interface Sheet {
  engine: Engine;
  /** What the movement keys do, under `controls.move`. */
  move: Engine;
  /** The movement keys. */
  moving: Record<"up" | "down" | "left" | "right", { id: string; changed: boolean }>;
  actions: Binding[];
  game: Binding[];
  window: Binding[];
  cheats: Binding[];
  /** Cheats held with F10, and the keys that allow them first, if any. */
  debug?: { enable?: Chord; cheats: Binding[] };
}

/**
 * Whether Space shoots (and Enter opens the status window) in Keen 1-3:
 * through BloogBase's one-button firing, or a mod that does it itself.
 */
export function spaceFires(enabled: boolean | undefined, firing: Firing | null | undefined) {
  return firing === "builtIn" || (firing === "patchable" && !!enabled);
}

/**
 * The keys from the settings as far as they reach this game: Keen 1-3's Fire
 * key goes in with one-button firing, and Keen 4's special demo has none.
 */
export function keysInEffect(
  keys: GameKeys,
  game: Pick<Game, "engine">,
  versionId: string | null,
  oneButtonFiring: boolean | undefined,
): GameKeys {
  const noFire = (game.engine === "vorticons" && !oneButtonFiring) || versionId === "keen4-demo";
  return noFire ? { ...keys, fire: null } : keys;
}

/**
 * The keys from the games' own help and source code (Keen 1's HELPTEXT,
 * Keen Dreams' source), the cheats from KeenWiki. Cheats that need a start
 * parameter are left out, as BloogBase can't set one. `quicksave`: whether
 * F6 and F9 save and load.
 */
export function sheetFor(
  game: Pick<Game, "id" | "engine">,
  space: boolean,
  keys: GameKeys,
  quicksave: boolean,
): Sheet {
  const moved = (key: number | null | undefined, id: string) => ({
    id: key == null ? id : keyId(key),
    changed: key != null,
  });
  const moving = {
    up: moved(keys.up, "up"),
    down: moved(keys.down, "down"),
    left: moved(keys.left, "left"),
    right: moved(keys.right, "right"),
  };
  /** A set key, or the game's own. */
  const binding = (key: number | null | undefined, id: string, action: string): Binding =>
    key == null ? { keys: [id], action } : { keys: [keyId(key)], action, changed: true };
  const jump = binding(keys.jump, "ctrl", "jump");
  // On macOS too: BloogBase's mapper file binds DOSBox's hotkeys to Ctrl
  // everywhere (keymap.rs), not to Staging's ⌘ there.
  const window: Binding[] = [
    { keys: ["alt", "enter"], action: "fullscreen" },
    { keys: ["ctrl", "f5"], action: "screenshot" },
    { keys: ["ctrl", "f7"], action: "video" },
  ];
  const quick: Binding[] = quicksave
    ? [
        { keys: ["f6"], action: "quicksave" },
        { keys: ["f9"], action: "quickload" },
      ]
    : [];
  switch (game.engine) {
    case "vorticons":
      return {
        engine: "vorticons",
        move: "vorticons",
        moving,
        actions: [
          jump,
          binding(keys.pogo, "alt", game.id === "keen1" ? "pogoFound" : "pogo"),
          space
            ? { keys: [keyId(keys.fire ?? 0x39)], action: "fire", changed: true }
            : {
                keys: [
                  keys.jump == null ? "ctrl" : keyId(keys.jump),
                  keys.pogo == null ? "alt" : keyId(keys.pogo),
                ],
                action: "fire",
                ...(keys.jump != null || keys.pogo != null ? { changed: true } : {}),
              },
        ],
        game: [
          space
            ? { keys: ["enter"], action: "status", changed: true }
            : { keys: ["space"], action: "status" },
          { keys: ["esc"], action: "menu" },
          { keys: ["f1"], action: "help" },
          { keys: ["f2"], action: "sound" },
          { keys: ["f3"], action: "keys" },
          { keys: ["f5"], action: "save" },
          ...quick,
        ],
        window,
        cheats: [
          { keys: ["c", "t", "space"], action: game.id === "keen1" ? "ctSpaceKeen1" : "ctSpace" },
          { keys: ["g", "o", "d"], action: "god" },
          { keys: ["shiftLeft", "tab"], action: "skip" },
        ],
      };
    case "galaxy":
      return {
        engine: "galaxy",
        move: "galaxy",
        moving,
        actions: [jump, binding(keys.pogo, "alt", "pogo"), binding(keys.fire, "space", "fire")],
        game: [
          { keys: ["enter"], action: "status" },
          { keys: ["esc"], action: "menu" },
          { keys: ["f1"], action: "help" },
          ...quick,
        ],
        window,
        cheats: [{ keys: ["b", "a", "t"], action: "bat" }],
        debug: {
          enable: ["a", "2", "enter"],
          cheats: [
            { keys: ["f10", "g"], action: "god" },
            { keys: ["f10", "i"], action: "items" },
            { keys: ["f10", "j"], action: "jump" },
            { keys: ["f10", "w"], action: "warp" },
            { keys: ["f10", "y"], action: "secrets" },
            { keys: ["f10", "e"], action: "end" },
          ],
        },
      };
    case "dreams":
      return {
        engine: "dreams",
        move: "dreams",
        moving,
        actions: [jump, binding(keys.fire, "alt", "throw")],
        game: [{ keys: ["space"], action: "status" }, { keys: ["esc"], action: "menu" }, ...quick],
        window,
        cheats: [],
        debug: {
          cheats: [
            { keys: ["f10", "g"], action: "god" },
            { keys: ["f10", "i"], action: "itemsDreams" },
            { keys: ["f10", "j"], action: "jump" },
            { keys: ["f10", "w"], action: "warp" },
            { keys: ["f10", "s"], action: "slow" },
          ],
        },
      };
  }
}

/** A button, trigger, stick or the D-pad of an Xbox-layout controller. */
export type PadInput =
  "lt" | "lb" | "view" | "ls" | "dpad" | "rt" | "rb" | "menu" | "y" | "b" | "a" | "x" | "rs";

/** What one input does: a label under `controls.pad` or `controls.action`. */
export interface PadBinding {
  input: PadInput;
  /** E.g. `action.jump` or `pad.confirm`, under `controls`. */
  label: string;
  /** Keys typed with View (and LB) held, for the label's second line. */
  values?: Record<string, string>;
  /** A second line, under `controls.pad`. */
  more?: string;
}

/** Keys typed with View held: up, right, down, left, and pressing the stick. */
export interface PadKeys {
  input: "dpad" | "rs" | "ls";
  keys: string[];
  /** With LB held as well. */
  lb?: string[];
}

/** The controller's layout in a series: playing, and with View held. */
export interface PadSheet {
  play: PadBinding[];
  menu: PadBinding[];
  /** Which direction types which key with View held. */
  menuKeys: PadKeys[];
}

/**
 * The controller as BloogBase's DOSBox mapper file lays it out
 * (`src-tauri/src/keymap.rs`). The buttons press the game's own keys, so a
 * changed key changes nothing here. `space`: one-button firing (see
 * {@link spaceFires}); without it, Keen 1-3 shoot with Jump and Pogo together.
 * `quicksave`: whether F6 and F9 save and load; only then they're bound.
 */
export function padFor(engine: Engine, space: boolean, quicksave: boolean): PadSheet {
  const move: PadBinding[] = [
    { input: "ls", label: "pad.move" },
    { input: "dpad", label: "pad.move", more: "diagonal" },
    { input: "menu", label: "action.menu" },
    { input: "view", label: "pad.menuKeys" },
    { input: "rs", label: "pad.screenshot" },
  ];
  const fire = (label: string): PadBinding[] =>
    (["x", "lt", "rt"] as const).map((input) => ({ input, label }));
  const pogo: PadBinding[] = (["b", "lb", "rb"] as const).map((input) => ({
    input,
    label: "action.pogo",
  }));
  const answers: PadBinding[] = [
    { input: "a", label: "pad.confirm" },
    { input: "x", label: "pad.no" },
    { input: "y", label: "pad.yes" },
  ];
  const saves: PadBinding[] = quicksave ? [{ input: "rb", label: "pad.quicksave" }] : [];
  if (engine === "vorticons") {
    return {
      play: [
        { input: "a", label: "action.jump" },
        ...pogo,
        ...fire(space ? "action.fire" : "pad.fireBoth"),
        { input: "y", label: "action.status" },
        ...move,
      ],
      menu: [
        ...answers,
        { input: "b", label: "pad.title" },
        { input: "menu", label: "pad.dos" },
        ...saves,
        ...(quicksave ? [{ input: "lb", label: "pad.quickload" } as const] : []),
        { input: "ls", label: "pad.save" },
        { input: "lt", label: "action.video" },
        { input: "rt", label: "pad.fullscreen" },
        { input: "rs", label: "pad.slots", values: { from: "1", to: "4" }, more: "slot9" },
        { input: "dpad", label: "pad.slots", values: { from: "5", to: "8" } },
        { input: "view", label: "pad.hold" },
      ],
      menuKeys: [
        { input: "rs", keys: ["1", "2", "3", "4", "9"] },
        { input: "dpad", keys: ["5", "6", "7", "8"] },
      ],
    };
  }
  const letters = (from: string, to: string, lb: string): PadBinding => ({
    input: "dpad",
    label: "pad.letters",
    values: { from, to, lb },
    more: "withLb",
  });
  return {
    play: [
      { input: "a", label: "action.jump" },
      ...(engine === "dreams" ? fire("action.throw") : [...pogo, ...fire("action.fire")]),
      { input: "y", label: "action.status" },
      ...move,
    ],
    menu: [
      ...answers,
      { input: "b", label: "pad.back" },
      ...saves,
      quicksave
        ? { input: "lb", label: "pad.quickload", more: "moreLetters" }
        : { input: "lb", label: "pad.moreLetters" },
      { input: "lt", label: "action.video" },
      { input: "rt", label: "pad.fullscreen" },
      letters("A", "D", "O–R"),
      { ...letters("E", "I", "S–W"), input: "rs" },
      { ...letters("J", "N", "X–Z"), input: "ls", more: "withLbSpace" },
      { input: "view", label: "pad.hold" },
    ],
    menuKeys: [
      { input: "dpad", keys: ["a", "b", "c", "d"], lb: ["o", "p", "q", "r"] },
      { input: "rs", keys: ["e", "f", "g", "h", "i"], lb: ["s", "t", "u", "v", "w"] },
      { input: "ls", keys: ["j", "k", "l", "m", "n"], lb: ["x", "y", "z", "space", "backspace"] },
    ],
  };
}

/**
 * DOSBox's window and recording hotkeys on the controller, the same in
 * every series (`HOTKEYS` in `src-tauri/src/keymap.rs`).
 */
export const padWindow: { buttons: NamedButton[]; action: string }[] = [
  { buttons: ["view", "rt"], action: "fullscreen" },
  { buttons: ["r3"], action: "screenshot" },
  { buttons: ["view", "lt"], action: "video" },
];

/** QuickSave and QuickLoad on the controller, the same in every series (`QUICKSAVE` there). */
export const padQuick: { buttons: NamedButton[]; action: string }[] = [
  { buttons: ["view", "rb"], action: "quicksave" },
  { buttons: ["view", "lb"], action: "quickload" },
];
