import { afterEach, describe, expect, it, vi } from "vitest";
import { closeKeyboard, openKeyboard, setKeyboardHandler } from "./keyboard/store";
import { padAction } from "./usePad";

vi.mock("../bindings", () => ({ commands: {} }));

/** Places `el` at x/y; jsdom lays nothing out. */
function at(el: Element, x: number, y: number) {
  el.getBoundingClientRect = () => new DOMRect(x, y, 100, 30);
}

function page(html: string) {
  document.body.innerHTML = html;
  return (id: string) => document.getElementById(id) as HTMLElement;
}

afterEach(() => {
  closeKeyboard();
  setKeyboardHandler(null);
  document.body.innerHTML = "";
});

describe("padAction", () => {
  it("ticks on a move and bumps where there's nothing further", () => {
    const get = page(`<main><button id="a">a</button><button id="b">b</button></main>`);
    at(get("a"), 0, 0);
    at(get("b"), 0, 50);
    get("a").focus();
    expect(padAction("down", () => {})).toBe("move");
    expect(document.activeElement).toBe(get("b"));
    expect(padAction("down", () => {})).toBe("bump");
  });

  it("bumps at a number field's end", () => {
    const get = page(`<main><input id="n" type="number" min="1" max="2" value="1"></main>`);
    get("n").focus();
    expect(padAction("right", () => {})).toBe("move");
    expect(padAction("right", () => {})).toBe("bump");
  });

  it("rises on A", () => {
    const get = page(`<main><button id="a">a</button></main>`);
    const click = vi.fn();
    get("a").addEventListener("click", click);
    get("a").focus();
    expect(padAction("activate", () => {})).toBe("activate");
    expect(click).toHaveBeenCalledOnce();
  });

  it("falls on B, and bumps with nowhere to go back to", () => {
    page(`<main></main>`);
    expect(padAction("back", () => true)).toBe("back");
    expect(padAction("back", () => false)).toBe("bump");
    // A dialog closes, whatever the page.
    page(`<div role="dialog"><button>x</button></div>`);
    expect(padAction("back", () => false)).toBe("back");
  });

  it("sweeps on LB/RB, and bumps without tabs", () => {
    page(`<main><div role="tablist">
      <button role="tab" aria-selected="true">1</button>
      <button role="tab" aria-selected="false">2</button></div></main>`);
    expect(padAction("rb", () => {})).toBe("tab");
    page(`<main></main>`);
    expect(padAction("lb", () => {})).toBe("bump");
  });

  it("has nothing for buttons without a meaning", () => {
    page(`<main></main>`);
    expect(padAction("x", () => {})).toBeNull();
  });

  it("gives the on-screen keyboard's buttons the quiet tick", () => {
    const get = page(`<main><input id="t" type="text"></main>`);
    const handler = vi.fn();
    setKeyboardHandler(handler);
    openKeyboard(get("t") as HTMLInputElement);
    expect(padAction("left", () => {})).toBe("key");
    expect(padAction("activate", () => {})).toBe("key");
    expect(padAction("menu", () => {})).toBe("activate");
    expect(padAction("back", () => {})).toBe("back");
    expect(handler).toHaveBeenCalledTimes(4);
  });
});
