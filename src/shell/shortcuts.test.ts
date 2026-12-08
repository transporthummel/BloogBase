import { afterEach, expect, test, vi } from "vitest";
import { sendKey } from "../gamepad/actions";
import { handleShortcut } from "./shortcuts";

afterEach(() => {
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});

function press(target: Element, key: string, init: KeyboardEventInit = {}) {
  const goBack = vi.fn();
  const e = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...init });
  target.addEventListener("keydown", (ev) => handleShortcut(ev as KeyboardEvent, goBack), {
    once: true,
  });
  target.dispatchEvent(e);
  return { goBack, taken: e.defaultPrevented };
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
});

test("Backspace with a modifier, held or from the controller is no shortcut", () => {
  const { button } = page();
  expect(press(button, "Backspace", { altKey: true }).goBack).not.toHaveBeenCalled();
  expect(press(button, "Backspace", { repeat: true }).goBack).not.toHaveBeenCalled();
  const goBack = vi.fn();
  button.addEventListener("keydown", (ev) => handleShortcut(ev, goBack), { once: true });
  sendKey(button, "Backspace");
  expect(goBack).not.toHaveBeenCalled();
});
