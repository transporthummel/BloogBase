import { useEffect } from "react";
import { isEditable, isPadKey } from "../gamepad/actions";
import { isMac } from "../platform";

/** Whether a dialog or menu is open: the page behind it keeps still. */
function overlayOpen(doc: Document) {
  return doc.querySelector('[role="dialog"], [role="menu"]') !== null;
}

/**
 * The app's keyboard shortcuts beside F11 (`FullscreenButton`):
 * Ctrl+F (⌘F on macOS) puts the focus in the page's search field, Backspace
 * outside a text field goes a page back (`goBack`, as the controller's B).
 * Neither while a dialog or menu is open. Ctrl+F is taken there too, so
 * the WebView's own find bar never opens. True if it took the key.
 */
export function handleShortcut(e: KeyboardEvent, goBack: () => void): boolean {
  if (e.defaultPrevented || isPadKey(e)) return false;
  const doc = e.target instanceof Node ? (e.target.ownerDocument ?? document) : document;
  const mod = isMac() ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
  if (mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "f") {
    e.preventDefault();
    if (overlayOpen(doc)) return true;
    const field = doc.querySelector<HTMLInputElement>('main input[type="search"]');
    field?.focus();
    field?.select();
    return true;
  }
  if (
    e.key === "Backspace" &&
    !e.repeat &&
    !(e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) &&
    !(e.target instanceof Element && isEditable(e.target)) &&
    !overlayOpen(doc)
  ) {
    e.preventDefault();
    goBack();
    return true;
  }
  return false;
}

export function useShortcuts(goBack: () => void) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => void handleShortcut(e, goBack);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [goBack]);
}
