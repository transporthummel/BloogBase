import { Link } from "@tanstack/react-router";
import { ArrowRight, Play } from "lucide-react";
import { Fragment } from "react";
import { useTranslation } from "react-i18next";
import type { Game, Profile } from "../bindings";
import { formatPlayTime, looseDateText } from "../format";
import { Cover } from "../library/Cover";
import { useCover } from "../library/covers";
import { isPrerelease, recommendedVersion, versionsInTurn } from "../library/gameVersions";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { buttonClass } from "../ui/buttonClass";
import { Card } from "../ui/Card";
import { RelativeTime } from "../ui/RelativeTime";

/**
 * A game's versions, each a copy of its own (its own page, saves and
 * settings): this page's first, then the one played last, the recommended
 * one (`bestFit`, the catalog's ranking, as for mods) and the rest in the
 * catalog's order: each with its cover, when it came out, how much it was
 * played, and Play.
 */
export function GameVersionsPanel({
  profile,
  game,
  versions,
  current,
  labels,
  canPlay,
  onPlay,
  onShowSaves,
}: {
  /** The version this page is about. */
  profile: Profile;
  game?: Game;
  versions: Profile[];
  /** What Play in the library starts. */
  current: Profile;
  labels: Map<string, string>;
  canPlay: boolean;
  onPlay: (version: Profile) => void;
  /** This page's Saves tab. */
  onShowSaves: () => void;
}) {
  const { t, i18n } = useTranslation();
  const recommended = recommendedVersion(versions, game);
  // Shareware is marked only where it tells the releases apart, beside a
  // full version; demos and betas say what they are anyway.
  const shareware = (p: Profile) => !!game?.versions.find((v) => v.id === p.versionId)?.shareware;
  const markShareware = versions.some((p) => !isPrerelease(game, p) && !shareware(p));
  // Demos and betas apart, below a line, as in the arrow's menu.
  const groups: Profile[][] = [];
  versionsInTurn(versions, game, profile, current).forEach((p, i, all) => {
    const split = i > 0 && isPrerelease(game, p) && !isPrerelease(game, all[i - 1]);
    if (i === 0 || split) groups.push([]);
    groups[groups.length - 1].push(p);
  });
  return (
    <div className="grid gap-4">
      <p className="max-w-prose text-sm text-muted">{t("gameVersions.intro")}</p>
      {groups.map((group, g) => (
        <Fragment key={group[0].id}>
          {g > 0 && <hr className="border-border" />}
          <ul className="grid gap-2 @6xl:grid-cols-2">{group.map(row)}</ul>
        </Fragment>
      ))}
    </div>
  );

  function row(p: Profile) {
    const version = game?.versions.find((v) => v.id === p.versionId);
    const name = labels.get(p.id) ?? p.label;
    const here = p.id === profile.id;
    const kind = version?.kind ?? "release";
    const marks = [
      here && t("gameVersions.thisPage"),
      p.id === current.id && p.lastPlayedAt !== null && t("gameVersions.lastPlayed"),
      p.id === recommended?.id && t("gameVersions.recommended"),
    ].filter(Boolean);
    const details = [
      version?.released && looseDateText(t, i18n.language, "mods.releasedOn", version.released),
      p.sessionCount === 0
        ? t("library.neverPlayed")
        : t("library.played", { time: formatPlayTime(t, p.playSeconds) }),
      p.lastPlayedAt != null && (
        <RelativeTime at={p.lastPlayedAt}>
          {(date) => t("library.lastPlayedOn", { date })}
        </RelativeTime>
      ),
      // To its Saves tab, as on library cards.
      p.saveCount > 0 &&
        (here ? (
          <button
            type="button"
            className="cursor-pointer underline underline-offset-2 hover:text-ink"
            onClick={onShowSaves}
          >
            {t("library.saveCount", { count: p.saveCount })}
          </button>
        ) : (
          <Link
            to="/profiles/$profileId"
            params={{ profileId: p.id }}
            search={{ show: "saves" }}
            className="underline underline-offset-2 hover:text-ink"
          >
            {t("library.saveCount", { count: p.saveCount })}
          </Link>
        )),
    ].filter(Boolean);
    return (
      <li key={p.id}>
        {/* As on library cards, only the border colour changes over a
                  link to another version, so nothing inside moves. */}
        <Card
          className={`flex flex-wrap items-center gap-3 p-3 ${here ? "" : "transition-colors has-[a:hover]:border-accent/35"}`}
        >
          {here ? (
            <VersionCover profile={p} game={game} className="mr-3 w-40" />
          ) : (
            // A second way to its page for the mouse, as on library
            // cards; the name is the one for keyboards and screen readers.
            <Link
              to="/profiles/$profileId"
              params={{ profileId: p.id }}
              search={{ show: "versions" }}
              tabIndex={-1}
              aria-hidden
              className="mr-3 shrink-0"
            >
              {/* As large as a variant's. */}
              <VersionCover profile={p} game={game} className="block w-40" />
            </Link>
          )}
          <div className="grid min-w-0 flex-1 gap-0.5">
            {/* Next below the page's title: the tab has no heading of its own. */}
            <h2 className="flex flex-wrap items-center gap-2 text-sm font-semibold">
              {here ? (
                <span className="select-text">{name}</span>
              ) : (
                <Link
                  to="/profiles/$profileId"
                  params={{ profileId: p.id }}
                  search={{ show: "versions" }}
                  className="underline-offset-2 hover:text-accent hover:underline"
                >
                  {name}
                </Link>
              )}
              {/* What the version is; what it is to the player is the line below. */}
              {kind !== "release" && <Badge>{t(`discover.free.kind.${kind}`)}</Badge>}
              {markShareware && version?.shareware && <Badge>{t("profile.shareware")}</Badge>}
            </h2>
            {marks.length > 0 && (
              <p className="text-xs font-semibold text-ink">{marks.join(" · ")}</p>
            )}
            <p className="text-xs text-muted">
              {details.map((d, i) => (
                <Fragment key={i}>
                  {i > 0 && " · "}
                  <span className="whitespace-nowrap">{d}</span>
                </Fragment>
              ))}
            </p>
          </div>
          <div className="flex gap-1">
            <Button
              variant="secondary"
              disabled={!canPlay || p.running}
              onClick={() => onPlay(p)}
              aria-label={t("gameVersions.playNamed", { name })}
            >
              <Play className="size-4" aria-hidden />
              {p.running ? t("library.running") : t("gameVersions.play")}
            </Button>
            {/* To its page without playing, in the place of a variant's or
                world's "make current"; greyed out on this page's, as there. */}
            {here ? (
              <Button
                variant="ghost"
                className="px-2"
                disabled
                aria-label={t("gameVersions.isHereNamed", { name })}
                title={t("gameVersions.isHere")}
              >
                <ArrowRight className="size-4" aria-hidden />
              </Button>
            ) : (
              <Link
                to="/profiles/$profileId"
                params={{ profileId: p.id }}
                search={{ show: "versions" }}
                className={buttonClass("ghost", "px-2")}
                aria-label={t("gameVersions.switchNamed", { name })}
                title={t("gameVersions.switch")}
              >
                <ArrowRight className="size-4" aria-hidden />
              </Link>
            )}
          </div>
        </Card>
      </li>
    );
  }
}

function VersionCover({
  profile,
  game,
  className,
}: {
  profile: Profile;
  game?: Game;
  className: string;
}) {
  const cover = useCover(profile.id, profile.installId ?? null, null);
  return (
    <span className={`shrink-0 overflow-hidden rounded ${className}`}>
      {cover.isPending ? (
        <span className="block aspect-[4/3] w-full" />
      ) : (
        <Cover
          gameId={profile.gameId}
          game={game}
          src={cover.data?.src}
          onError={cover.onError}
          className="block aspect-[4/3] w-full text-2xl"
        />
      )}
    </span>
  );
}
