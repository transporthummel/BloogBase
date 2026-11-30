import { type TFunction } from "i18next";
import type { ErrorKind } from "./bindings";
import { isCommandError } from "./ipc";

/** Error kinds with their own friendly message; everything else is generic. */
const translated: ErrorKind[] = [
  "noGamesFound",
  "alreadyInLibrary",
  "unsupportedSource",
  "archive",
  "network",
  "checksumMismatch",
  "unsupportedPlatform",
  "runtimeMissing",
  "invalidRuntime",
  "runtimeTooOld",
  "busy",
  "alreadyRunning",
  "changingFiles",
  "invalidLocation",
  "invalidSetting",
  "noModFound",
  "incompatibleInstall",
  "missingGame",
  "badSignature",
  "olderIndex",
  "notKeenWikiLink",
  "notAModPage",
  "deadLink",
  "tooLarge",
  "webPage",
  "unsupportedDownload",
  "noSavesFound",
  "otherGame",
  "worldIncomplete",
  "notEnoughSpace",
];

export function errorMessage(t: TFunction, err: unknown): string {
  if (isCommandError(err)) {
    if (translated.includes(err.kind)) {
      // Drops the link markup DownloadError renders as a link.
      return t(`errors.${err.kind}`, { message: err.message }).replace(/<\/?browser>/g, "");
    }
    return t("errors.generic", { message: err.message });
  }
  return t("errors.generic", { message: String(err) });
}
