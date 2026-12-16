import { afterEach, expect, test, vi } from "vitest";
import { sendKey } from "../gamepad/actions";
import { handleShortcut, shortcut } from "./shortcuts";
import type { TFunction } from "i18next";

afterEach(() => {
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});

function press(target: Element, key: string, init: KeyboardEventInit = {}) {
  const actions = { goBack: vi.fn(), open: vi.fn() };
  const e = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...init });
  target.addEventListener("keydown", (ev) => handleShortcut(ev as KeyboardEvent, actions), {
    once: true,
  });
  target.dispatchEvent(e);
  return { ...actions, taken: e.defaultPrevented };
}

function page() {
  document.body.innerHTML = `<main><input type="search" value="keen"><button>Play</button></main>`;
  return {
    search: document.querySelector("input")!,
    button: document.querySelector("button")!,
  };
}

test("Ctrl+F puts the focus in the page's search field, with its text selected", () => {
  const { search, button } = page();
  expect(press(button, "f", { ctrlKey: true }).taken).toBe(true);
  expect(document.activeElement).toBe(search);
  expect([search.selectionStart, search.selectionEnd]).toEqual([0, 4]);
});

test("on macOS it's ⌘F, and Ctrl+F is left alone", () => {
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Macintosh)");
  const { search, button } = page();
  expect(press(button, "f", { ctrlKey: true }).taken).toBe(false);
  press(button, "F", { metaKey: true });
  expect(document.activeElement).toBe(search);
  expect(press(button, ",", { metaKey: true }).open).toHaveBeenCalledWith("/settings");
});

test("Ctrl+F is taken without a search field too, so the WebView's find bar stays shut", () => {
  document.body.innerHTML = "<main><button>Play</button></main>";
  expect(press(document.querySelector("button")!, "f", { ctrlKey: true }).taken).toBe(true);
});

test("Backspace goes back, but not in a text field", () => {
  const { search, button } = page();
  expect(press(button, "Backspace").goBack).toHaveBeenCalledOnce();
  const inField = press(search, "Backspace");
  expect(inField.goBack).not.toHaveBeenCalled();
  expect(inField.taken).toBe(false);
});

test("neither while a dialog is open", () => {
  const { search, button } = page();
  document.body.insertAdjacentHTML("beforeend", '<div role="dialog"></div>');
  expect(press(button, "Backspace").goBack).not.toHaveBeenCalled();
  press(button, "f", { ctrlKey: true });
  expect(document.activeElement).not.toBe(search);
  expect(press(button, "1", { ctrlKey: true }).open).not.toHaveBeenCalled();
});

test("Ctrl+1, Ctrl+2 and Ctrl+, open the library, Discover and Settings, from text fields too", () => {
  const { search, button } = page();
  expect(press(button, "1", { ctrlKey: true }).open).toHaveBeenCalledWith("/");
  expect(press(search, "2", { ctrlKey: true }).open).toHaveBeenCalledWith("/discover");
  expect(press(button, ",", { ctrlKey: true }).open).toHaveBeenCalledWith("/settings");
  expect(press(button, "3", { ctrlKey: true }).taken).toBe(false);
  expect(press(button, "1", { ctrlKey: true, repeat: true }).open).not.toHaveBeenCalled();
});

test("Escape in a search field empties it, then leaves it", () => {
  const { search } = page();
  const typed = vi.fn();
  search.addEventListener("input", typed);
  search.focus();
  expect(press(search, "Escape").taken).toBe(true);
  expect(search.value).toBe("");
  expect(typed).toHaveBeenCalledOnce();
  expect(document.activeElement).toBe(search);
  press(search, "Escape");
  expect(document.activeElement).not.toBe(search);
});

test("Backspace with a modifier, held or from the controller is no shortcut", () => {
  const { button } = page();
  expect(press(button, "Backspace", { altKey: true }).goBack).not.toHaveBeenCalled();
  expect(press(button, "Backspace", { repeat: true }).goBack).not.toHaveBeenCalled();
  const actions = { goBack: vi.fn(), open: vi.fn() };
  button.addEventListener("keydown", (ev) => handleShortcut(ev, actions), { once: true });
  sendKey(button, "Backspace");
  expect(actions.goBack).not.toHaveBeenCalled();
});

test("a shortcut reads as on the keyboard, and as ARIA names it", () => {
  const t = (() => "Strg") as unknown as TFunction;
  expect(shortcut(t, "1")).toEqual({ label: "Strg+1", aria: "Control+1" });
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Macintosh)");
  expect(shortcut(t, "F")).toEqual({ label: "⌘F", aria: "Meta+F" });
});
