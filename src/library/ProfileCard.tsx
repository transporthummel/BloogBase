import { Link } from "@tanstack/react-router";
import { memo, useCallback } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { type Game, type Profile, type WorldStart } from "../bindings";
import { StatusBadge } from "../discover/StatusBadge";
import { useIndexMods } from "../discover/queries";
import { formatPlayTime } from "../format";
import { RunsOn } from "../mods/RunsOn";
import { GetGame } from "../profile/GetGame";
import { type OtherVersions, usePlayChoices } from "../profile/playChoices";
import { variantName } from "../profile/variants";
import { SeriesLine } from "../series/SeriesLine";
import { episodeTitle, type SeriesPlace } from "../series/series";
import { Badge } from "../ui/Badge";
import { Card } from "../ui/Card";
import { PlayButton } from "../ui/PlayButton";
import { RelativeTime } from "../ui/RelativeTime";
import { SplitButton } from "../ui/SplitButton";
import { Cover } from "./Cover";
import { useCover } from "./covers";
import { gameVersionLabels, versionsInTurn } from "./gameVersions";

// Memoized so a refetch only redraws the cards whose profile changed.
export const ProfileCard = memo(function ProfileCard({
  profile,
  game,
  heading: Heading,
  sharedLabel,
  canPlay,
  updating,
  series,
  versions,
  seriesLine = true,
  large = false,
  lead,
  onPlay,
}: {
  /** For a game with several versions, the current one. */
  profile: Profile;
  game?: Game;
  /** h3 under a group heading. */
  heading: "h2" | "h3";
  /** Another card has the same name. */
  sharedLabel: boolean;
  canPlay: boolean;
  /** An update is swapping the mod's files. */
  updating: boolean;
  /** Its place in a series, the same object while the series don't change. */
  series?: SeriesPlace;
  /**
   * A game's versions, `profile` among them, where it has more than one:
   * the card counts them all. The same array while none changes.
   */
  versions?: Profile[];
  /**
   * Off on the series' own page, which says it already; only the part's
   * number below a heading naming the series.
   */
  seriesLine?: boolean | "number";
  /** Bigger, with more of the cover: the series' page has only a few parts. */
  large?: boolean;
  /** The part of a series to go on with: Play is green and says so. */
  lead?: "continue" | "start";
  /**
   * With the world to play, for a mod that keeps worlds, or a variant;
   * `onlyNew` for a level pack's new levels alone.
   */
  onPlay: (profile: Profile, world: WorldStart | null, variant?: string, onlyNew?: boolean) => void;
}) {
  const { t, i18n } = useTranslation();
  const play = useCallback(
    (world: WorldStart | null, variant?: string, onlyNew?: boolean) =>
      onPlay(profile, world, variant, onlyNew),
    [onPlay, profile],
  );
  // A game's versions add up: the card is the game's.
  const all = versions ?? [profile];
  const stats = {
    running: all.some((p) => p.running),
    sessionCount: all.reduce((n, p) => n + p.sessionCount, 0),
    playSeconds: all.reduce((n, p) => n + p.playSeconds, 0),
    saveCount: all.reduce((n, p) => n + p.saveCount, 0),
    lastPlayedAt: all.reduce<number | null>(
      (at, p) =>
        p.lastPlayedAt != null && (at === null || p.lastPlayedAt > at) ? p.lastPlayedAt : at,
      null,
    ),
  };
  const version = game?.versions.find((v) => v.id === profile.versionId);
  const versionLabel = version?.label ?? t("library.unknownVersion");
  // With several, the one played is a line like a variant's, not a badge.
  const versionName = versions
    ? (gameVersionLabels(versions, game, t, i18n.language).get(profile.id) ?? versionLabel)
    : null;
  // The badge tells copies apart on screen; screen readers hear the version
  // with the name.
  // In a series, the episode's own title below the series' line.
  const title = series ? episodeTitle(series.part, profile.label) : profile.label;
  const name = sharedLabel ? `${title} (${versionLabel})` : title;
  const cover = useCover(profile.id, profile.installId ?? null, profile.activeVariant?.id ?? null);
  // Alpha, beta or abandoned, as the index says now, else the KeenWiki page.
  const status =
    useIndexMods().data?.find((m) => profile.modId !== null && m.modId === profile.modId)?.entry
      .status ?? profile.modStatus;
  return (
    // Only the border colour changes, so nothing inside the card moves.
    <Card className="flex h-full flex-col transition-colors has-[a:hover]:border-accent/35">
      {/* A second way to the same page for the mouse; the title link below
          is the one for keyboards and screen readers. */}
      <Link
        to="/profiles/$profileId"
        params={{ profileId: profile.id }}
        tabIndex={-1}
        aria-hidden
        className="block"
      >
        <Cover
          gameId={profile.gameId}
          game={game}
          src={cover.data?.src}
          onError={cover.onError}
          standalone={profile.sourceMod}
          className={large ? LARGE_COVER : undefined}
        />
      </Link>
      <div className={`flex flex-1 flex-col gap-2 ${large ? "p-4" : "p-3"}`}>
        {/* Room for the title's focus ring, which mustn't cover the lines
            above and below. */}
        <div className="grid gap-1">
          {series && seriesLine && (
            <SeriesLine place={series} link oneLine numberOnly={seriesLine === "number"} />
          )}
          <Heading className={`${large ? "text-base" : "text-sm"} leading-tight font-semibold`}>
            <Link
              to="/profiles/$profileId"
              params={{ profileId: profile.id }}
              // A block, so the focus ring is one box around a wrapped title.
              className="block hover:underline focus-visible:outline-offset-0! pad-focus:outline-offset-0!"
              title={t("library.details")}
              // Also keeps the no-break spaces of the wrapped title out of its name.
              aria-label={name}
            >
              {keepSeriesTogether(title)}
            </Link>
          </Heading>
          {(() => {
            // The variant played, then what it runs on, in one line; the
            // variant's name wraps as a whole.
            const runsOn =
              profile.missingGame !== null ? (
                t("mods.waitsFor", { game: profile.missingGame })
              ) : profile.modId !== null && game ? (
                profile.sourceMod ? (
                  t("mods.standalone")
                ) : (
                  <RunsOn profile={profile} game={game.shortTitle} version={versionLabel} />
                )
              ) : null;
            if (!runsOn && !profile.activeVariant && !versionName) return null;
            return (
              <p className="text-xs text-muted">
                {versionName && (
                  // Leads to it in the Versions tab, as a variant to its own.
                  <Link
                    to="/profiles/$profileId"
                    params={{ profileId: profile.id }}
                    search={{ show: "versions" }}
                    title={t("gameVersions.showAll")}
                    className="inline-block underline-offset-2 hover:text-accent hover:underline"
                  >
                    <span className="sr-only">{t("gameVersions.version")} </span>
                    {versionName}
                  </Link>
                )}
                {profile.activeVariant && (
                  // Leads to it in the Variants tab, as the game links to its page.
                  <Link
                    to="/profiles/$profileId"
                    params={{ profileId: profile.id }}
                    search={{ show: "variant" }}
                    title={t("variants.showAll")}
                    className="inline-block underline-offset-2 hover:text-accent hover:underline"
                  >
                    <span className="sr-only">{t("variants.variant")} </span>
                    {variantName(profile.activeVariant, i18n.language)}
                  </Link>
                )}
                {runsOn && profile.activeVariant && " · "}
                {runsOn}
              </p>
            );
          })()}
        </div>
        <div className="flex flex-wrap gap-1">
          {profile.modId !== null && !profile.sourceMod && (
            <Badge>{t(profile.levelPack ? "discover.kind.levelpack" : "mods.badge")}</Badge>
          )}
          {profile.sourceMod && <Badge>{t("mods.sourceMod")}</Badge>}
          {profile.worlds && <Badge>{t("mods.randomWorlds")}</Badge>}
          {/* The counts lead to their tab, for the mouse: the variant's and
              version's names above do for keyboards. */}
          {profile.variantCount > 0 && (
            <Link
              to="/profiles/$profileId"
              params={{ profileId: profile.id }}
              search={{ show: "variant" }}
              tabIndex={-1}
              className="flex rounded"
            >
              <Badge link>{t("variants.badge", { count: profile.variantCount })}</Badge>
            </Link>
          )}
          <StatusBadge status={status} />
          {profile.modId === null && !versions && <Badge>{versionLabel}</Badge>}
          {versions && (
            <Link
              to="/profiles/$profileId"
              params={{ profileId: profile.id }}
              search={{ show: "versions" }}
              tabIndex={-1}
              className="flex rounded"
            >
              <Badge link>{t("gameVersions.badge", { count: versions.length })}</Badge>
            </Link>
          )}
        </div>
        <dl className="grid gap-0.5 text-xs text-muted">
          <dt className="sr-only">{t("library.playTime")}</dt>
          <dd>
            {stats.sessionCount === 0
              ? t("library.neverPlayed")
              : t("library.played", { time: formatPlayTime(t, stats.playSeconds) })}
          </dd>
          {stats.lastPlayedAt !== null && (
            <>
              <dt className="sr-only">{t("library.lastPlayed")}</dt>
              <dd>
                <RelativeTime at={stats.lastPlayedAt}>
                  {(date) => t("library.lastPlayedOn", { date })}
                </RelativeTime>
              </dd>
            </>
          )}
          {/* No line for no saves: the card says enough without it. */}
          {stats.saveCount > 0 && (
            <>
              <dt className="sr-only">{t("library.saveCountLabel")}</dt>
              <dd>
                {/* Leads where the title does: for the mouse only, so keyboards
                    stop once per card before Play. Saves of another version
                    lead to the Versions tab, which says which has them and
                    which is recommended, rather than to this one's, empty. */}
                <Link
                  to="/profiles/$profileId"
                  params={{ profileId: profile.id }}
                  search={{ show: stats.saveCount > profile.saveCount ? "versions" : "saves" }}
                  tabIndex={-1}
                  className="underline-offset-2 hover:underline"
                >
                  {t("library.saveCount", { count: stats.saveCount })}
                </Link>
              </dd>
            </>
          )}
        </dl>
        <div className="mt-auto flex gap-2 pt-1.5">
          {profile.missingGame !== null ? (
            // What to do about it, rather than a Play that can't.
            <GetGame
              profile={profile}
              game={game}
              variant={lead ? "primary" : "card"}
              // The narrowest cards (11rem) still fit the label on one line.
              className="min-w-0 flex-1 gap-1.5! px-1.5! whitespace-nowrap"
              short
              aria-label={t("library.addGameFor", { game: name })}
            />
          ) : profile.variantCount > 0 || profile.worlds || profile.newLevels || versions ? (
            <CardChoices
              profile={profile}
              game={game}
              versions={versions}
              name={name}
              canPlay={canPlay}
              lead={lead}
              running={stats.running}
              updating={updating}
              play={play}
              onPlay={onPlay}
            />
          ) : (
            <PlayButton
              variant={lead ? "primary" : "card"}
              className="flex-1"
              onClick={() => play(null)}
              disabled={!canPlay || stats.running || updating}
              aria-label={
                lead
                  ? t("library.actionFor", { game: name, action: t(`series.${lead}`) })
                  : t("library.playGame", { game: name })
              }
            >
              {updating
                ? t("library.updating")
                : stats.running
                  ? t("library.running")
                  : lead
                    ? t(`series.${lead}`)
                    : t("library.play")}
            </PlayButton>
          )}
        </div>
      </div>
    </Card>
  );
});

/** The cover of a large card, with a bigger placeholder number. */
export const LARGE_COVER = "aspect-[4/3] text-7xl";

/**
 * Play with the other variants, worlds or versions beside it, as on the
 * page. Only for cards that have any: the queries and labels behind it cost
 * every one of hundreds of cards.
 */
function CardChoices({
  profile,
  game,
  versions,
  name,
  canPlay,
  lead,
  running,
  updating,
  play,
  onPlay,
}: {
  profile: Profile;
  game?: Game;
  versions?: Profile[];
  name: string;
  canPlay: boolean;
  lead?: "continue" | "start";
  /** The game, in any of its versions. */
  running: boolean;
  updating: boolean;
  play: (world: WorldStart | null, variant?: string, onlyNew?: boolean) => void;
  /** Starts another version. */
  onPlay: (profile: Profile, world: WorldStart | null) => void;
}) {
  const { t, i18n } = useTranslation();
  const others: OtherVersions | undefined = versions && {
    // As the Versions tab lists them, the one Play starts left out.
    profiles: versionsInTurn(versions, game, profile, profile).slice(1),
    labels: gameVersionLabels(versions, game, t, i18n.language),
    all: versions,
    game,
    play: (p) => onPlay(p, null),
  };
  const choices = usePlayChoices(profile, play, { short: true, versions: others });
  // A world's Continue or New world says it already, and a level pack's new
  // levels don't go on with the last save.
  const splitLabel =
    choices.split && lead && choices.split.kind !== "worlds" && choices.split.kind !== "newLevels"
      ? t(`series.${lead}`)
      : choices.split?.label;
  const label = profile.worlds ? choices.newLabel : t(lead ? `series.${lead}` : "library.play");
  // For screen readers: the button as it reads, and what it's for.
  const named = (action: string) =>
    action === t("library.play")
      ? t("library.playGame", { game: name })
      : t("library.actionFor", { game: name, action });
  return (
    <>
      {choices.split && !running && !updating ? (
        <SplitButton
          variant={lead ? "primary" : "card"}
          // Narrow cards: both halves fit inside, the label on one line.
          wrapperClassName="min-w-0 flex-1"
          className="min-w-0 flex-1 px-2! whitespace-nowrap"
          onClick={choices.split.play}
          disabled={!canPlay}
          aria-label={
            choices.split.kind === "newLevels"
              ? t("library.playNewLevels", { game: name })
              : named(splitLabel ?? label)
          }
          menuLabel={t(`library.${choices.split.kind}More`, { game: name })}
          items={choices.split.items}
        >
          {splitLabel}
        </SplitButton>
      ) : (
        <PlayButton
          variant={lead ? "primary" : "card"}
          className="flex-1"
          onClick={() => (profile.worlds ? choices.newWorld() : play(null))}
          disabled={!canPlay || running || updating}
          aria-label={named(label)}
        >
          {updating ? t("library.updating") : running ? t("library.running") : label}
        </PlayButton>
      )}
      {/* Out of the card, whose containment would clip a fixed dialog. */}
      {choices.dialog && createPortal(choices.dialog, document.body)}
    </>
  );
}

/**
 * "Commander Keen 5:" stays on one line, so a narrow card wraps after the
 * episode rather than between "Commander" and "Keen".
 */
function keepSeriesTogether(label: string) {
  return label.replace(/^Commander Keen (\d)/, "Commander\u00a0Keen\u00a0$1");
}
