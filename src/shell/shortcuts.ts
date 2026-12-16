import type { TFunction } from "i18next";
import { useEffect } from "react";
import { isEditable, isPadKey } from "../gamepad/actions";
import { writeField } from "../gamepad/keyboard/edit";
import { isMac } from "../platform";

/** Whether a dialog or menu is open: the page behind it keeps still. */
function overlayOpen(doc: Document) {
  return doc.querySelector('[role="dialog"], [role="menu"]') !== null;
}

/** The sidebar's pages that have a shortcut: Ctrl+1, Ctrl+2, Ctrl+,. */
export type ShortcutPage = "/" | "/discover" | "/settings";

const PAGES: Record<string, ShortcutPage> = { "1": "/", "2": "/discover", ",": "/settings" };

/**
 * How a shortcut with Ctrl (⌘ on macOS) reads, and as `aria-keyshortcuts`:
 * "Strg+1" and "Control+1". `key` is the digit, letter or sign.
 */
export function shortcut(t: TFunction, key: string): { label: string; aria: string } {
  return isMac()
    ? { label: `⌘${key}`, aria: `Meta+${key}` }
    : { label: `${t("controls.key.ctrl")}+${key}`, aria: `Control+${key}` };
}

export interface ShortcutActions {
  /** A page back, as the controller's B. */
  goBack: () => void;
  /** To one of the sidebar's pages. */
  open: (page: ShortcutPage) => void;
}

/**
 * The app's keyboard shortcuts beside F11 (`FullscreenButton`), with Ctrl
 * being ⌘ on macOS:
 * - Ctrl+F puts the focus in the page's search field. It's taken on pages
 *   without one too, so the WebView's own find bar never opens.
 * - Ctrl+1, Ctrl+2 and Ctrl+, open the library, Discover and Settings.
 * - Escape in a search field empties it; when it's empty, leaves it.
 * - Backspace outside a text field goes a page back.
 * None while a dialog or menu is open. True if it took the key.
 */
export function handleShortcut(e: KeyboardEvent, actions: ShortcutActions): boolean {
  if (e.defaultPrevented || isPadKey(e)) return false;
  const doc = e.target instanceof Node ? (e.target.ownerDocument ?? document) : document;
  const mod = isMac() ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
  const plain = !(e.altKey || e.ctrlKey || e.metaKey || e.shiftKey);
  if (mod && !e.altKey && !e.shiftKey) {
    const key = e.key.toLowerCase();
    const page = PAGES[key];
    if (key !== "f" && !page) return false;
    e.preventDefault();
    if (overlayOpen(doc)) return true;
    if (page) {
      if (!e.repeat) actions.open(page);
      return true;
    }
    const field = doc.querySelector<HTMLInputElement>('main input[type="search"]');
    field?.focus();
    field?.select();
    return true;
  }
  if (!plain || overlayOpen(doc)) return false;
  if (e.key === "Escape" && e.target instanceof HTMLInputElement && e.target.type === "search") {
    e.preventDefault();
    if (e.target.value === "") e.target.blur();
    else writeField(e.target, { value: "", start: 0, end: 0, maxLength: -1 });
    return true;
  }
  if (
    e.key === "Backspace" &&
    !e.repeat &&
    !(e.target instanceof Element && isEditable(e.target))
  ) {
    e.preventDefault();
    actions.goBack();
    return true;
  }
  return false;
}

export function useShortcuts(actions: ShortcutActions) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => void handleShortcut(e, actions);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [actions]);
}
