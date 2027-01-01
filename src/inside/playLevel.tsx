import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useContext, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  events,
  type LevelDifficulty,
  type LevelInfo,
  type LevelStart,
  type Profile,
} from "../bindings";
import { useGames } from "../catalog";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { useUpdatingMods } from "../jobs/queries";
import { CharacterChoice } from "../profile/CharacterChoice";
import { useControlsGate } from "../profile/controlsGate";
import { DifficultyChoice } from "../profile/DifficultyChoice";
import { refreshProfileFiles } from "../profile/refresh";
import { StartButton } from "../profile/StartButton";
import { InstallRuntimeButton } from "../runtime/InstallRuntimeButton";
import { useRuntimeStatus } from "../runtime/queries";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Notice } from "../ui/Notice";
import { InView } from "./InView";
import { PartShown } from "./part";

/**
 * Starts one level of a game or mod on its own, once the player has said
 * how: Keen 4-6 and Keen Dreams how hard, as a level pack's new ones start,
 * and as whom, where a mod has several characters; Keen 1 with the pogo or without. Keen 2 and 3 have nothing to ask and start at
 * once. `dialogs` and `blocked` (why none can
 * start) go on the page, `error` with its level. `onLaunch` runs once all is
 * said, not when the player calls it off.
 */
export function usePlayLevel(
  profile: Profile,
  title: (level: LevelInfo) => string,
  onLaunch: () => void,
) {
  const { t, i18n } = useTranslation();
  const part = useContext(PartShown);
  const queryClient = useQueryClient();
  const game = useGames().data?.find((g) => g.id === profile.gameId);
  const runtime = useRuntimeStatus();
  const updating = useUpdatingMods().has(profile.modId ?? "");
  const [asking, setAsking] = useState<{ level: LevelInfo; more: boolean } | null>(null);
  // Both stay for the next level played.
  const [difficulty, setDifficulty] = useState<LevelDifficulty>("normal");
  const [pogo, setPogo] = useState(true);
  const [character, setCharacter] = useState<string | null>(null);
  const asksPogo = profile.gameId === "keen1";
  const asksNothing = profile.gameId === "keen2" || profile.gameId === "keen3";

  useEffect(() => {
    const unlisten = events.playSessionEnded.listen(() =>
      refreshProfileFiles(queryClient, profile.id),
    );
    return () => {
      unlisten.then((f) => f());
    };
  }, [queryClient, profile.id]);

  const launch = useMutation({
    // As the variant shown, which is the one played.
    mutationFn: (start: LevelStart) =>
      unwrap(commands.launchProfile(profile.id, null, null, true, start, i18n.language)),
    onSettled: () => refreshProfileFiles(queryClient, profile.id),
  });
  // What to start once the controls have been shown.
  const picked = useRef<LevelStart | null>(null);
  // The first start of a series shows its keys first.
  const gate = useControlsGate(() => {
    if (!picked.current) return;
    onLaunch();
    launch.mutate(picked.current);
  });

  /**
   * Asks how, unless the button said so: `on` is the difficulty on it, and
   * who plays still has to be asked where there's a choice.
   */
  async function play(level: LevelInfo, on?: LevelDifficulty | null) {
    if (asksNothing) return start(level);
    if (on) setDifficulty(on);
    if (on && level.characters.length < 2) return start(level, on);
    setAsking({ level, more: await gate.asks(game) });
  }
  /** Who plays `level`: the one picked last if they can, else the first. */
  const playing = ({ characters }: LevelInfo) =>
    characters.find((c) => c === character) ?? characters[0];
  function start(level: LevelInfo, on = difficulty) {
    const who = playing(level);
    setAsking(null);
    picked.current = {
      level: level.number,
      part,
      ...(asksPogo ? { pogo } : asksNothing ? {} : { difficulty: on }),
      ...(who && { character: who }),
    };
    void gate.play(profile, game);
  }

  // Why no level can start, as the game's or mod's page says it.
  const noDosbox = !!runtime.data && !runtime.data.active;
  const blocked =
    profile.missingGame != null ? (
      <Notice>{t("mods.waitingHint", { game: profile.missingGame })}</Notice>
    ) : noDosbox ? (
      <div className="grid justify-items-start gap-2">
        <Notice>{t("runtime.missingHint")}</Notice>
        {runtime.data?.downloadAvailable && (
          <InstallRuntimeButton
            label={t("runtime.install", { version: runtime.data.pinnedVersion })}
          />
        )}
      </div>
    ) : profile.running ? (
      <Notice>{t("inside.playAfterGame")}</Notice>
    ) : updating ? (
      <Notice>{t("inside.playAfterUpdate")}</Notice>
    ) : null;

  return {
    play,
    /** Whether `play` opens a dialog. */
    asks: !asksNothing,
    canPlay:
      !!runtime.data?.active &&
      profile.missingGame === null &&
      !profile.running &&
      !updating &&
      !launch.isPending,
    blocked,
    /** What kept level `number` from starting, if it was the last one tried. */
    error: (number: number) =>
      launch.error &&
      launch.variables?.level === number && (
        <InView>
          <Notice tone="error">{errorMessage(t, launch.error)}</Notice>
        </InView>
      ),
    dialogs: (
      <>
        {asking && (
          <Dialog
            title={t("inside.playLevel", { name: title(asking.level) })}
            onClose={() => setAsking(null)}
            footer={
              <div className="flex justify-end gap-3">
                <Button variant="ghost" onClick={() => setAsking(null)}>
                  {t("common.cancel")}
                </Button>
                <StartButton more={asking.more} onClick={() => start(asking.level)} />
              </div>
            }
          >
            <div
              className="grid gap-4"
              // Enter on a choice starts, as in a form. Not the Enter still
              // held down from opening the dialog.
              onKeyDown={(e) => {
                if (e.key !== "Enter" || e.repeat) return;
                e.preventDefault();
                start(asking.level);
              }}
            >
              <p className="text-sm text-muted">{t("inside.playIntro")}</p>
              {playing(asking.level) && (
                <CharacterChoice
                  characters={asking.level.characters}
                  value={playing(asking.level)}
                  onChange={setCharacter}
                />
              )}
              {asksPogo ? (
                <label className="flex items-center gap-2 justify-self-start text-sm">
                  <input
                    type="checkbox"
                    checked={pogo}
                    onChange={(e) => setPogo(e.target.checked)}
                    data-autofocus
                  />
                  {t("inside.withPogo")}
                </label>
              ) : (
                <DifficultyChoice value={difficulty} onChange={setDifficulty} autoFocus />
              )}
            </div>
          </Dialog>
        )}
        {gate.dialog}
      </>
    ),
  };
}
