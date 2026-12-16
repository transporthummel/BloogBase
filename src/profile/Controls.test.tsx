import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands, type Firing, type Game, type Profile } from "../bindings";
import { ControlsSheet } from "./Controls";
import type { ControlsView } from "./controller";

vi.mock("@tanstack/react-router", () => ({
  Link: ({ children }: { children: React.ReactNode }) => <a>{children}</a>,
}));
vi.mock("../bindings", () => ({
  commands: {
    oneButtonFiring: vi.fn(),
    profileFiring: vi.fn(),
    profileQuicksave: vi.fn(),
    controllerConnected: vi.fn(),
    controllerLayout: vi.fn(),
    gameSettings: vi.fn(),
  },
}));

const ok = <T,>(data: T) => ({ status: "ok" as const, data });

function game(id: string, engine: Game["engine"]): Game {
  return {
    id,
    title: id,
    shortTitle: id,
    engine,
    executables: [],
    requiredFiles: [],
    dataFiles: [],
    saves: [],
    stateFiles: [],
    versions: [],
  };
}

const profile = (modId: string | null = null) =>
  ({ id: "p", modId, gameId: "keen1", label: "Keen" }) as Profile;

/** Once it knows whether a controller is connected. */
async function renderSheet(g: Game, p = profile(), view?: ControlsView) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <ControlsSheet profile={p} game={g} view={view} />
    </QueryClientProvider>,
  );
  await screen.findByText(/window and recordings/i);
}

function setFiring(enabled: boolean, firing: Firing | null) {
  vi.mocked(commands.oneButtonFiring).mockResolvedValue(ok(enabled));
  vi.mocked(commands.profileFiring).mockResolvedValue(ok(firing));
}

/** The keys shown for an action, e.g. "Ctrl+Alt". */
function keysFor(action: string) {
  const row = screen.getByText(action).closest("li")!;
  return [...row.querySelectorAll("kbd")].map((k) => k.textContent).join("+");
}

beforeEach(() => {
  setFiring(false, null);
  vi.mocked(commands.profileQuicksave).mockResolvedValue(ok("patchable"));
  vi.mocked(commands.controllerConnected).mockResolvedValue(null);
  vi.mocked(commands.controllerLayout).mockResolvedValue(ok(null));
  vi.mocked(commands.gameSettings).mockResolvedValue(
    ok({
      sound: false,
      music: null,
      device: null,
      scoreBox: null,
      keys: { up: null, down: null, left: null, right: null, jump: null, pogo: null, fire: null },
    }),
  );
});

test("the keyboard view says where the keys for all games are set, and sets them right there", async () => {
  await renderSheet(game("keen4", "galaxy"));
  expect(screen.getByText(/The keys for all games are set in Settings/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Set keys…" }));
  expect(await screen.findByRole("dialog", { name: "Keys for all games" })).toBeInTheDocument();
});

test("the controller view has no pointer to the keys", async () => {
  await renderSheet(game("keen4", "galaxy"), profile(), "controller");
  expect(screen.queryByRole("button", { name: "Set keys…" })).not.toBeInTheDocument();
});

test("Keen 1-3 shoot with Ctrl and Alt, Space opens the status window", async () => {
  setFiring(false, "patchable");
  await renderSheet(game("keen1", "vorticons"));
  expect(keysFor("Pogo on and off, once you've found it")).toBe("Alt");
  expect(keysFor("Shoot")).toBe("Ctrl+Alt");
  expect(keysFor("Status window")).toBe("Space");
  expect(keysFor("Sound on and off")).toBe("F2");
  expect(keysFor("Save the game")).toBe("F5");
  // The patch fits but is off: a pointer to the setting.
  expect(await screen.findByText("Turn it on in Settings.")).toBeInTheDocument();
});

test("with one-button firing on, Space shoots and Enter opens the status window", async () => {
  setFiring(true, "patchable");
  await renderSheet(game("keen2", "vorticons"));
  await vi.waitFor(() => expect(keysFor("Shoot")).toBe("Space"));
  expect(keysFor("Status window")).toBe("Enter");
  expect(keysFor("Pogo on and off")).toBe("Alt");
  expect(screen.queryByText("Turn it on in Settings.")).not.toBeInTheDocument();
});

test("a mod that shoots with Space shows it with the setting off", async () => {
  setFiring(false, "builtIn");
  await renderSheet(game("keen3", "vorticons"), profile("mod"));
  await vi.waitFor(() => expect(keysFor("Shoot")).toBe("Space"));
  expect(screen.getByText(/Mods may change keys and cheats/)).toBeInTheDocument();
});

test("cheats are folded away, and Keen 4-6 list the debug mode's", async () => {
  await renderSheet(game("keen4", "galaxy"));
  expect(keysFor("Shoot")).toBe("Space");
  expect(keysFor("Status window")).toBe("Enter");
  const cheats = screen.getByText("Cheat codes").closest("details")!;
  expect(cheats).not.toHaveAttribute("open");
  await userEvent.click(screen.getByText("Cheat codes"));
  expect(cheats).toHaveAttribute("open");
  expect(keysFor("All gems, 99 shots and an extra life")).toBe("B+A+T");
  expect(within(cheats).getByText(/First turn on debug mode with/)).toBeInTheDocument();
  expect(keysFor("God mode: nothing can hurt Keen")).toBe("F10+G");
});

test("Keen Dreams throws Flower Power and has F10 cheats without a debug mode", async () => {
  await renderSheet(game("kdreams", "dreams"));
  expect(keysFor("Throw Flower Power")).toBe("Alt");
  expect(keysFor("Status window")).toBe("Space");
  expect(screen.queryByText("Shoot")).not.toBeInTheDocument();
  expect(screen.getByText("Hold F10 and press:")).toBeInTheDocument();
  expect(commands.profileFiring).not.toHaveBeenCalled();
});

/** What the drawing says an input does, from the list for screen readers. */
const padSays = (input: string) =>
  screen
    .getAllByRole("listitem")
    .map((li) => li.textContent ?? "")
    .filter((text) => text.startsWith(`${input}: `));

test("a connected controller opens the controller view", async () => {
  vi.mocked(commands.controllerConnected).mockResolvedValue("xbox");
  await renderSheet(game("keen4", "galaxy"));
  expect(screen.getByRole("button", { name: "Controller" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect(padSays("A")).toEqual(["A: Jump"]);
  expect(padSays("LB")).toEqual(["LB: Pogo on and off"]);
  expect(padSays("RT")).toEqual(["RT: Shoot"]);
  // The window keys are the controller's here; no cheats.
  expect(keysFor("Window or full screen")).toBe("View+RT");
  expect(keysFor("Screenshot")).toBe("R3");
  expect(keysFor("Start or stop a video")).toBe("View+LT");
  expect(screen.queryByText("Cheat codes")).not.toBeInTheDocument();

  await userEvent.click(screen.getByRole("button", { name: "Keyboard" }));
  expect(keysFor("Shoot")).toBe("Space");
  expect(keysFor("Window or full screen")).toBe("Alt+Enter");
});

test("a PlayStation controller gets its own names", async () => {
  vi.mocked(commands.controllerConnected).mockResolvedValue("playstation");
  await renderSheet(game("keen5", "galaxy"));
  expect(padSays("Cross")).toEqual(["Cross: Jump"]);
  expect(padSays("L1")).toEqual(["L1: Pogo on and off"]);
  expect(padSays("R2")).toEqual(["R2: Shoot"]);
  expect(padSays("Share")).toEqual(["Share: Hold: menu keys"]);
  expect(keysFor("Start or stop a video")).toBe("Share+L2");
  await userEvent.click(screen.getByRole("button", { name: "Menus (hold Share)" }));
  expect(padSays("D-pad")).toEqual(["D-pad: Letters A–D, with L1: O–R"]);
  expect(screen.getByText("With Share held, you type:")).toBeInTheDocument();
});

test("the layout chosen in the settings names the buttons", async () => {
  vi.mocked(commands.controllerLayout).mockResolvedValue(ok("playstation"));
  await renderSheet(game("keen4", "galaxy"), profile(), "controller");
  expect(padSays("Cross")).toEqual(["Cross: Jump"]);
});

test("without a controller, the keyboard comes first", async () => {
  await renderSheet(game("keen4", "galaxy"));
  expect(screen.getByRole("button", { name: "Keyboard" })).toHaveAttribute("aria-pressed", "true");
});

test("the menu layout of Keen 1-3 has the save slots", async () => {
  await renderSheet(game("keen1", "vorticons"), profile(), "controller");
  expect(commands.controllerConnected).not.toHaveBeenCalled();
  expect(padSays("X")).toEqual(["X: Shoot (Jump + Pogo)"]);
  await userEvent.click(screen.getByRole("button", { name: "Menus (hold View)" }));
  expect(padSays("Right stick")).toEqual(["Right stick: Save slot 1–4, press: save slot 9"]);
  expect(padSays("Menu")).toEqual(["Menu: Quit to DOS (D)"]);
});

test("the menus of Keen 4-6 type letters", async () => {
  await renderSheet(game("keen5", "galaxy"), profile(), "controller");
  await userEvent.click(screen.getByRole("button", { name: "Menus (hold View)" }));
  expect(padSays("D-pad")).toEqual(["D-pad: Letters A–D, with LB: O–R"]);
  const typed = screen.getByRole("table");
  expect(within(typed).getByRole("row", { name: /Left stick \+ LB/ })).toHaveTextContent(
    "Left stick + LBXYZSpaceBackspace",
  );
});

test("on a Mac, keys are named as on its keyboard and F-keys get a note about fn", async () => {
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)",
  );
  setFiring(false, "patchable");
  await renderSheet(game("keen1", "vorticons"));
  expect(keysFor("Shoot")).toBe("⌃ control+⌥ option");
  // BloogBase's mapper file puts DOSBox's hotkeys on Ctrl on a Mac too.
  expect(keysFor("Screenshot")).toBe("⌃ control+F5");
  expect(keysFor("Start or stop a video")).toBe("⌃ control+F7");
  expect(screen.getByText(/press the F-keys with fn/)).toBeInTheDocument();
  vi.restoreAllMocks();
});

test("elsewhere there's no note about fn", async () => {
  await renderSheet(game("keen4", "galaxy"));
  expect(keysFor("Screenshot")).toBe("Ctrl+F5");
  expect(screen.queryByText(/press the F-keys with fn/)).not.toBeInTheDocument();
});

test("on a Mac, the controller's texts name its keys", async () => {
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Macintosh)");
  await renderSheet(game("keen5", "galaxy"), profile(), "controller");
  await userEvent.click(screen.getByRole("button", { name: "Menus (hold View)" }));
  expect(padSays("A")).toEqual(["A: Confirm (↩ return)"]);
  expect(padSays("Left stick").join()).toContain("space, ⌫ delete");
  vi.restoreAllMocks();
});

test("a mod with QuickSave of its own shows it on both", async () => {
  vi.mocked(commands.profileQuicksave).mockResolvedValue(ok("modsOwn"));
  await renderSheet(game("keen4", "galaxy"), profile("foray"), "controller");
  await userEvent.click(screen.getByRole("button", { name: "Menus (hold View)" }));
  expect(padSays("RB")).toEqual(["RB: Quicksave (F6)"]);
  expect(padSays("LB")).toEqual(["LB: Quickload (F9), Hold: more letters"]);
  await userEvent.click(screen.getByRole("button", { name: "Keyboard" }));
  expect(keysFor("Quicksave")).toBe("F6");
  expect(keysFor("Quickload")).toBe("F9");
});

const LAST_SLOT = "Quicksave always writes over the last slot in the save menu.";

test("both views say which slot QuickSave writes over", async () => {
  await renderSheet(game("keen4", "galaxy"));
  expect(screen.getByText(LAST_SLOT)).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Controller" }));
  expect(screen.getByText(LAST_SLOT)).toBeInTheDocument();
});

test("in Keen 1-3, the note says QuickSave needs the world map", async () => {
  await renderSheet(game("keen1", "vorticons"));
  expect(screen.getByText(/only works on the world map/)).toBeInTheDocument();
  expect(screen.getByText(/writes over the last slot/)).toBeInTheDocument();
});

test("the controller view shows QuickSave without switching to its menus", async () => {
  await renderSheet(game("keen4", "galaxy"), profile(), "controller");
  expect(
    screen.getByRole("heading", { name: "Quicksave, window and recordings" }),
  ).toBeInTheDocument();
  expect(keysFor("Quicksave")).toBe("View+RB");
  expect(keysFor("Quickload")).toBe("View+LB");
});

test("a mod's own QuickSave picks its slot itself", async () => {
  vi.mocked(commands.profileQuicksave).mockResolvedValue(ok("modsOwn"));
  await renderSheet(game("keen4", "galaxy"), profile("foray"));
  expect(screen.queryByText(LAST_SLOT)).toBeNull();
});

test("without QuickSave, neither shows it", async () => {
  vi.mocked(commands.profileQuicksave).mockResolvedValue(ok("otherVersion"));
  await renderSheet(game("keen4", "galaxy"), profile(), "controller");
  await userEvent.click(screen.getByRole("button", { name: "Menus (hold View)" }));
  expect(padSays("RB")).toEqual([]);
  expect(padSays("LB")).toEqual(["LB: Hold: more letters"]);
  await userEvent.click(screen.getByRole("button", { name: "Keyboard" }));
  expect(screen.queryByText(/Quicksave|Quickload/)).toBeNull();
});

test("a QuickSave status that can't be told shows the rest", async () => {
  vi.mocked(commands.profileQuicksave).mockRejectedValue(new Error("no profile"));
  await renderSheet(game("keen4", "galaxy"));
  expect(keysFor("Shoot")).toBe("Space");
  expect(screen.queryByText("Quicksave")).toBeNull();
});
