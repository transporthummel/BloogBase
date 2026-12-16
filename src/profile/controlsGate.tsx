import { useState } from "react";
import type { Game, Profile } from "../bindings";
import { getControlsShown, setControlsShown } from "../preferences";
import { controllerConnected, type ControlsView } from "./controller";
import { ControlsDialog } from "./Controls";

/** The controls to show before the game's first start, or null if they've been shown. */
async function viewToShow(game: Game): Promise<ControlsView | null> {
  const view: ControlsView = (await controllerConnected()) ? "controller" : "keyboard";
  return getControlsShown(view).includes(game.engine) ? null : view;
}

/**
 * Starts a game or mod, first showing the controls if its series hasn't
 * been played with BloogBase on this device (or the player asked to see
 * them again). With a controller connected, that's the controller's layout,
 * remembered apart from the keys. Render `dialog` somewhere on the page.
 */
export function useControlsGate(start: (profileId: string) => void) {
  const [pending, setPending] = useState<{
    profile: Profile;
    game: Game;
    view: ControlsView;
  } | null>(null);
  async function play(profile: Profile, game: Game | undefined) {
    const view = game ? await viewToShow(game) : null;
    if (game && view) setPending({ profile, game, view });
    else start(profile.id);
  }
  const dialog = pending && (
    <ControlsDialog
      profile={pending.profile}
      game={pending.game}
      view={pending.view}
      onClose={() => setPending(null)}
      onStart={(remember) => {
        if (remember) setControlsShown(pending.game.engine, pending.view);
        setPending(null);
        start(pending.profile.id);
      }}
    />
  );
  /** Whether `play` would show the controls first. */
  const asks = async (game: Game | undefined) => !!game && (await viewToShow(game)) !== null;
  return { play, asks, dialog };
}
