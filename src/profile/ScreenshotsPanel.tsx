import { useTranslation } from "react-i18next";
import { commands, type Profile } from "../bindings";
import { unwrap } from "../ipc";
import { CapturesPanel } from "./CapturesPanel";
import { buttonName } from "../gamepad/buttons";
import { usePadLayout } from "./controller";
import { keyLabel } from "./keyLabel";
import { screenshotSrc, screenshotsKey, useScreenshotsOf } from "./captures";

/** DOSBox's screenshot hotkey, as BloogBase's mapper file binds it on every system. */
function hotkey(t: (key: string) => string): string {
  return `${keyLabel("ctrl", t)} + F5`;
}

/**
 * Screenshots the player took in DOSBox, with a viewer (§8.3); of a game
 * with several versions, of all of them (`versions`, by profile id).
 */
export function ScreenshotsPanel({
  profile,
  versions,
}: {
  profile: Profile;
  versions?: Map<string, string>;
}) {
  const { t } = useTranslation();
  // keymap.rs: pressing the right stick.
  const pad = buttonName(usePadLayout(), "r3");
  return (
    <CapturesPanel
      profile={profile}
      kind="screenshots"
      hotkey={hotkey(t)}
      padHotkey={pad}
      captures={useScreenshotsOf(versions ? [...versions.keys()] : [profile.id])}
      versions={versions}
      queryKey={screenshotsKey}
      remove={(shot) => unwrap(commands.deleteScreenshot(shot.profileId, shot.file))}
      tile={(shot) => (
        <img
          src={screenshotSrc(shot)}
          alt=""
          loading="lazy"
          className="aspect-[4/3] w-full object-contain [image-rendering:pixelated]"
        />
      )}
      viewer={(shot) => (
        <img
          src={screenshotSrc(shot)}
          alt={t("screenshots.alt", { game: profile.label })}
          className="max-h-[70vh] w-full rounded bg-black object-contain [image-rendering:pixelated]"
        />
      )}
    />
  );
}
