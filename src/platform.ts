/** Whether BloogBase runs on macOS, where keys are named as on Mac keyboards. */
export function isMac() {
  return /Mac/.test(navigator.userAgent);
}

/** Whether BloogBase runs on Windows, the only system with notices over the game. */
export function isWindows() {
  return /Windows/.test(navigator.userAgent);
}

/** The i18next context of texts that name keys: their `_mac` variant on macOS. */
export function keysContext() {
  return isMac() ? "mac" : undefined;
}
