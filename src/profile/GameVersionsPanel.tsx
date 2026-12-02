import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { Play } from "lucide-react";
import { Fragment } from "react";
import { useTranslation } from "react-i18next";
import { commands, type Game, type Profile } from "../bindings";
import { formatPlayTime, looseDateText } from "../format";
import { Cover } from "../library/Cover";
import { coverKeys, useCover } from "../library/covers";
import { recommendedVersion, versionsInTurn } from "../library/gameVersions";
import { unwrap } from "../ipc";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { RelativeTime } from "../ui/RelativeTime";

/**
 * A game's versions, each a copy of its own (its own page, saves and
 * settings): this page's first, then the one played last, the recommended
 * one (`bestFit`, the catalog's ranking, as for mods) and the rest in the
 * catalog's order; when each came out, how much it was played, and Play.
 * Covers only where they differ, such as a CGA version's: the same picture
 * on every row said nothing.
 */
export function GameVersionsPanel({
  profile,
  game,
  versions,
  current,
  labels,
  canPlay,
  onPlay,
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
}) {
  const { t, i18n } = useTranslation();
  const recommended = recommendedVersion(versions, game);
  const ids = versions.map((p) => p.id);
  const digests = useQuery({
    queryKey: [...coverKeys, "digests", ids, versions.map((p) => p.installId)],
    queryFn: () => unwrap(commands.coverDigests(ids)),
    staleTime: Infinity,
  });
  const covers = new Set(digests.data?.filter((d) => d !== null)).size > 1;
  return (
    <div className="grid gap-4">
      <p className="max-w-prose text-sm text-muted">{t("gameVersions.intro")}</p>
      <ul className="grid gap-2 @6xl:grid-cols-2">
        {versionsInTurn(versions, game, profile, current).map((p) => {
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
            version?.released &&
              looseDateText(t, i18n.language, "mods.releasedOn", version.released),
            p.sessionCount === 0
              ? t("library.neverPlayed")
              : t("library.played", { time: formatPlayTime(t, p.playSeconds) }),
            p.lastPlayedAt !== null && (
              <RelativeTime at={p.lastPlayedAt}>
                {(date) => t("library.lastPlayedOn", { date })}
              </RelativeTime>
            ),
            p.saveCount > 0 && t("library.saveCount", { count: p.saveCount }),
          ].filter(Boolean);
          return (
            <li key={p.id}>
              {/* As on library cards, only the border colour changes over a
                  link to another version, so nothing inside moves. */}
              <Card
                className={`flex flex-wrap items-center gap-3 px-3 py-2 ${here ? "" : "transition-colors has-[a:hover]:border-accent/35"}`}
              >
                {covers &&
                  (here ? (
                    <VersionCover profile={p} game={game} className="w-24" />
                  ) : (
                    // A second way to its page for the mouse, as on library
                    // cards; the name is the one for keyboards and screen readers.
                    <Link
                      to="/profiles/$profileId"
                      params={{ profileId: p.id }}
                      search={{ show: "versions" }}
                      tabIndex={-1}
                      aria-hidden
                      className="shrink-0"
                    >
                      <VersionCover profile={p} game={game} className="block w-24" />
                    </Link>
                  ))}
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
                    {version?.shareware && <Badge>{t("profile.shareware")}</Badge>}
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
                <Button
                  variant="secondary"
                  disabled={!canPlay || p.running}
                  onClick={() => onPlay(p)}
                  aria-label={t("gameVersions.playNamed", { name })}
                >
                  <Play className="size-4" aria-hidden />
                  {p.running ? t("library.running") : t("gameVersions.play")}
                </Button>
              </Card>
            </li>
          );
        })}
      </ul>
    </div>
  );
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
  const cover = useCover(profile.id, profile.installId, null);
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
