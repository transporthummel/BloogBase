import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import { commands } from "../bindings";
import { unwrap } from "../ipc";
import { activate, back, move, scroller, scrollPage, switchTab, toggleNav } from "./actions";
import { keyboardAction } from "./keyboard/store";
import { type PadAction, padReader } from "./pad";
import { type PadSound, padSoundsKey, playPadSound, setPadSoundLevel } from "./sounds";

/** Pixels per second at full deflection of the right stick. */
const SCROLL_SPEED = 1500;

/** The first pad with the standard layout; others we can't read reliably. */
export function standardPad(): Gamepad | null {
  try {
    return navigator.getGamepads?.().find((p) => p?.connected && p.mapping === "standard") ?? null;
  } catch {
    return null;
  }
}

/** The Gamepad API's id of that pad, which names its maker. */
export function padId(): string | null {
  return standardPad()?.id ?? null;
}

/**
 * Does what a button means and says which sound goes with it; none for
 * what has no meaning yet. The on-screen keyboard, while open, takes every
 * button.
 */
export function padAction(a: PadAction, goBack: () => boolean | void): PadSound | null {
  if (keyboardAction(a)) return a === "back" ? "back" : a === "menu" ? "activate" : "key";
  if (a === "activate") {
    activate();
    return "activate";
  }
  if (a === "back") return back(goBack) ? "back" : "bump";
  if (a === "up" || a === "down" || a === "left" || a === "right") {
    return move(a) ? "move" : "bump";
  }
  if (a === "lb" || a === "rb") return switchTab(a === "lb" ? -1 : 1) ? "tab" : "bump";
  if (a === "lt" || a === "rt") return scrollPage(a === "lt" ? -1 : 1) ? "move" : "bump";
  if (a === "view" || a === "menu") return toggleNav() ? "tab" : "bump";
  // X, Y and L3 only mean something on the keyboard so far.
  return null;
}

/**
 * Drives the app with a controller (plans/app-controller.md): reads the pad
 * once a frame while one is connected and the window has the focus, so
 * input meant for DOSBox never arrives here, and bleeps along
 * (plans/controller-sounds.md). `goBack` is B with nothing open to close;
 * false if there was nowhere to go.
 */
export function usePad(goBack: () => boolean | void) {
  const back$ = useRef(goBack);
  useEffect(() => {
    back$.current = goBack;
  });
  const level = useQuery({
    queryKey: padSoundsKey,
    queryFn: () => unwrap(commands.padSounds()),
  }).data;
  useEffect(() => {
    if (level) setPadSoundLevel(level);
  }, [level]);

  useEffect(() => {
    if (typeof navigator.getGamepads !== "function") return;
    const read = padReader();
    let frame = 0;
    let last = 0;

    const loop = (now: number) => {
      const pad = document.hasFocus() ? standardPad() : null;
      const { actions, scroll } = read(pad, now);
      for (const a of actions) {
        const sound = padAction(a, () => back$.current());
        if (sound) playPadSound(sound, now);
      }
      const dt = Math.min(now - last, 50) / 1000;
      last = now;
      const by = SCROLL_SPEED * dt;
      if (scroll.y) scroller()?.scrollBy({ top: scroll.y * by, behavior: "instant" });
      if (scroll.x) {
        scroller(document, true)?.scrollBy({ left: scroll.x * by, behavior: "instant" });
      }
      frame = requestAnimationFrame(loop);
    };
    const start = () => {
      if (frame || !standardPad()) return;
      last = performance.now();
      frame = requestAnimationFrame(loop);
    };
    const stop = () => {
      if (standardPad()) return;
      cancelAnimationFrame(frame);
      frame = 0;
      read(null, 0);
    };
    // The mouse takes over: the focus ring goes back to the browser's rules.
    const mouse = () => delete document.documentElement.dataset.input;

    window.addEventListener("gamepadconnected", start);
    window.addEventListener("gamepaddisconnected", stop);
    document.addEventListener("pointerdown", mouse, true);
    start();
    return () => {
      window.removeEventListener("gamepadconnected", start);
      window.removeEventListener("gamepaddisconnected", stop);
      document.removeEventListener("pointerdown", mouse, true);
      cancelAnimationFrame(frame);
    };
  }, []);
}
