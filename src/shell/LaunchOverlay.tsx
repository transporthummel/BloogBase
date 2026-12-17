import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, events, type Profile } from "../bindings";
import { useGames } from "../catalog";
import { Cover } from "../library/Cover";
import { Face } from "../gamepad/FaceButton";
import { padLayout } from "../gamepad/buttons";
import { standardPad } from "../gamepad/usePad";
import { useCover } from "../library/covers";
import { byVersion, gameVersionLabels } from "../library/gameVersions";
import { useProfiles } from "../library/queries";
import { useVariants, variantName } from "../profile/variants";
import { Bloog } from "../ui/Bloog";

/** Should DOSBox never say its window is up, the overlay goes anyway. */
const GIVE_UP_MS = 15_000;

/**
 * Covers the seconds between Play and DOSBox's window (mostly its graphics
 * setup) with the game's title screen. A click takes it away early, Escape
 * (B on a controller) calls the start off.
 */
export function LaunchOverlay() {
  // With the variant asked for: the profile list names the one played
  // before until the start has switched it.
  const [starting, setStarting] = useState<{ id: string; variant: string | null } | null>(null);
  const profiles = useProfiles();

  useEffect(() => {
    const done = (id: string) => setStarting((s) => (s?.id === id ? null : s));
    const launches = events.gameLaunch.listen(({ payload }) => {
      if (payload.phase === "starting")
        setStarting({ id: payload.profileId, variant: payload.variant });
      else done(payload.profileId);
    });
    const ends = events.playSessionEnded.listen(({ payload }) => done(payload.profileId));
    return () => {
      launches.then((f) => f());
      ends.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (starting === null) return;
    const timer = setTimeout(() => setStarting(null), GIVE_UP_MS);
    const id = starting.id;
    const cancel = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      e.preventDefault();
      void commands.cancelLaunch(id);
      setStarting(null);
    };
    // Before the search field's Escape, which would empty it.
    window.addEventListener("keydown", cancel, true);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("keydown", cancel, true);
    };
  }, [starting]);

  const profile = profiles.data?.find((p) => p.id === starting?.id);
  if (!profile) return null;
  // A game's other versions, which it's told apart from.
  const versions =
    profile.modId === null
      ? (profiles.data ?? []).filter((p) => p.modId === null && p.gameId === profile.gameId)
      : [];
  return (
    <Starting
      profile={profile}
      versions={versions}
      variant={starting?.variant ?? profile.activeVariant?.id ?? null}
      onClose={() => setStarting(null)}
    />
  );
}

function Starting({
  profile,
  versions,
  variant,
  onClose,
}: {
  profile: Profile;
  /** A game's versions, `profile` among them. */
  versions: Profile[];
  variant: string | null;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const games = useGames();
  // B on a controller, else Escape.
  const [pad] = useState(() => (standardPad() ? padLayout() : null));
  const cover = useCover(profile.id, profile.installId, variant);
  const game = games.data?.find((g) => g.id === profile.gameId);
  // The variant starting in brackets, as in DOSBox's window title; for a
  // game with several versions, the version.
  const variants = useVariants(profile);
  const starting =
    variant === profile.activeVariant?.id
      ? profile.activeVariant
      : variants.data?.variants.find((v) => v.variant.id === variant)?.variant;
  const version =
    versions.length > 1
      ? gameVersionLabels([...versions].sort(byVersion(game)), game, t, i18n.language).get(
          profile.id,
        )
      : undefined;
  const name = starting
    ? `${profile.label} (${variantName(starting, i18n.language)})`
    : version
      ? `${profile.label} (${version})`
      : profile.label;
  return (
    <div
      role="status"
      data-pad-escape
      className="bb-fade fixed inset-0 z-50 flex items-center justify-center bg-bg/60 p-8 backdrop-blur-sm"
      onMouseDown={onClose}
    >
      <div className="bb-rise w-[min(32rem,80vw,90vh)] overflow-hidden rounded-xl border border-border bg-surface shadow-2xl">
        {cover.isPending ? (
          // A variant's cover may still be read from its files; empty until
          // then, so the placeholder doesn't flash up before it.
          <div className="aspect-[4/3] w-full" />
        ) : (
          <Cover
            gameId={profile.gameId}
            game={game}
            src={cover.data?.src}
            onError={cover.onError}
            standalone={profile.sourceMod}
            className="block aspect-[4/3] w-full text-6xl"
          />
        )}
        <div className="h-0.5 overflow-hidden bg-surface-raised">
          <div className="bb-sweep h-full w-1/3 bg-accent" />
        </div>
        <div className="flex items-center gap-3 px-4 py-3">
          <Bloog className="bb-hop size-6 shrink-0" />
          <span className="line-clamp-2 text-sm text-muted">{t("launch.starting", { name })}</span>
          <span className="ml-auto flex shrink-0 items-center gap-1.5 text-xs text-muted">
            {pad ? (
              <Face button="b" layout={pad} />
            ) : (
              <kbd className="rounded border border-border px-1.5 py-0.5 font-sans font-semibold">
                {t("launch.escape")}
              </kbd>
            )}
            {t("launch.cancel")}
          </span>
        </div>
      </div>
    </div>
  );
}
