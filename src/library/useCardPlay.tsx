import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useLayoutEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  events,
  type Game,
  type LevelStart,
  type Profile,
  type WorldStart,
} from "../bindings";
import { unwrap } from "../ipc";
import { setNewLevelsShown } from "../preferences";
import { useControlsGate } from "../profile/controlsGate";
import { useNewLevelsGate } from "../profile/newLevelsGate";
import { useVariantGate } from "../profile/variantGate";
import { refreshProfileFiles } from "../profile/refresh";
import { profilesKey } from "./queries";

/**
 * Play for cards of play profiles, as in the library: the keys first on a
 * series' first start, the variant asked for until one is chosen, what
 * playing only a level pack's new levels does. `dialogs` go on the page.
 */
export function useCardPlay(games: Game[] | undefined) {
  const { i18n } = useTranslation();
  const queryClient = useQueryClient();

  useEffect(() => {
    const unlisten = events.playSessionEnded.listen(() =>
      queryClient.invalidateQueries({ queryKey: profilesKey }),
    );
    return () => {
      unlisten.then((f) => f());
    };
  }, [queryClient]);

  const launch = useMutation({
    mutationFn: ({
      profileId,
      world,
      variant,
      onlyNew,
      level,
    }: {
      profileId: string;
      world: WorldStart | null;
      variant: string | null;
      onlyNew: boolean;
      level: LevelStart | null;
    }) => unwrap(commands.launchProfile(profileId, world, variant, onlyNew, level, i18n.language)),
    onSettled: (_, __, { profileId }) => {
      // The arrow beside Play lists the other worlds and variants.
      refreshProfileFiles(queryClient, profileId);
    },
  });
  // The world and variant picked, for once the controls have been shown,
  // and whether a level pack plays only its new levels (Keen 4-6: the
  // level picked).
  const world = useRef<WorldStart | null>(null);
  const variant = useRef<string | null>(null);
  const onlyNew = useRef(false);
  const level = useRef<LevelStart | null>(null);
  // The level pack whose new levels needn't be explained again after this start.
  const explained = useRef<string | null>(null);
  // The first start of a series shows its keys first.
  const gate = useControlsGate((profileId) => {
    if (explained.current !== null) setNewLevelsShown(explained.current);
    launch.mutate({
      profileId,
      world: world.current,
      variant: variant.current,
      onlyNew: onlyNew.current,
      level: level.current,
    });
  });
  // Only a level pack's new levels: what that does or which level, before
  // the controls.
  const gameOf = (profile: Profile) => games?.find((g) => g.id === profile.gameId);
  const newLevels = useNewLevelsGate(
    (profile, picked, shown) => {
      level.current = picked;
      explained.current = shown;
      gate.play(profile, gameOf(profile));
    },
    (profile) => gate.asks(gameOf(profile)),
  );
  // A mod with variants asks which one until the player has chosen (§9.7).
  const variants = useVariantGate(
    (profile, picked) => {
      variant.current = picked;
      newLevels.play(profile, onlyNew.current);
    },
    async (profile) =>
      newLevels.asks(profile, onlyNew.current) || (await gate.asks(gameOf(profile))),
  );
  // The same function on every render, so typing in the library's search
  // doesn't redraw every card: the cards' memo only holds with it.
  const playLatest = useRef(
    (profile: Profile, start: WorldStart | null, pick?: string, only = false) => {
      world.current = start;
      onlyNew.current = only;
      variants.play(profile, pick);
    },
  );
  useLayoutEffect(() => {
    playLatest.current = (profile, start, pick, only = false) => {
      world.current = start;
      onlyNew.current = only;
      variants.play(profile, pick);
    };
  });
  const play = useCallback(
    (profile: Profile, start: WorldStart | null, pick?: string, only?: boolean) =>
      playLatest.current(profile, start, pick, only),
    [],
  );

  return {
    play,
    launch,
    dialogs: (
      <>
        {gate.dialog}
        {newLevels.dialog}
        {variants.dialog}
      </>
    ),
  };
}
