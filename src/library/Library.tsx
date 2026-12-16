import { useQueryClient } from "@tanstack/react-query";
import { Link, Navigate, useNavigate } from "@tanstack/react-router";
import {
  ArrowRight,
  ChevronRight,
  ChevronsDownUp,
  ChevronsUpDown,
  Compass,
  PackagePlus,
  Search,
} from "lucide-react";
import { useDeferredValue, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { type Install, type Profile } from "../bindings";
import { SOLD_GAMES, useGames } from "../catalog";
import { errorMessage } from "../errors";
import { InstallRuntimeButton } from "../runtime/InstallRuntimeButton";
import { AddedDialog, type Outcome } from "./AddedDialog";
import { FindOwnedDialog } from "./FindOwnedDialog";
import { AddModDialog } from "../mods/AddModDialog";
import { useIndexMods } from "../discover/queries";
import { useUpdatingMods } from "../jobs/queries";
import { profilesKey, profilesQuery, useProfiles } from "./queries";
import { formatNumber } from "../format";
import {
  getCollapsedGroups,
  getDiscoverHint,
  getLibrarySort,
  getShowTrivia,
  setCollapsedGroups,
  setLibrarySort,
} from "../preferences";
import { arrange, librarySorts, NO_SERIES, STANDALONE, type LibrarySort } from "./sort";
import { StatusBar } from "./StatusBar";
import {
  keepSeriesTogether,
  seriesName,
  seriesOf,
  seriesSearchText,
  useSeriesPlaces,
} from "../series/series";
import { leaveLibrary, returnToLibrary } from "./scroll";
import { ProfileCard } from "./ProfileCard";
import { useGameVersions } from "./gameVersions";
import { useCardPlay } from "./useCardPlay";
import { startupTrivia, triviaText } from "./trivia";
import { useRuntimeStatus } from "../runtime/queries";
import { useSetupStatus } from "../setup/queries";
import { Bloog } from "../ui/Bloog";
import { shortcut } from "../shell/shortcuts";
import { Button } from "../ui/Button";
import { buttonClass } from "../ui/buttonClass";
import { Card } from "../ui/Card";
import { EmptyState } from "../ui/EmptyState";
import { Loading } from "../ui/Loading";
import { Notice } from "../ui/Notice";
import { PageHeader } from "../ui/PageHeader";

/** The search, kept across pages until the app closes. */
let lastQuery = "";
/** The games and mods the library has seen, to notice a new one. */
let knownProfiles: Set<string> | null = null;

export function Library() {
  const { t, i18n } = useTranslation();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const games = useGames();
  const setup = useSetupStatus();
  const profiles = useProfiles();
  const runtime = useRuntimeStatus();
  // Once for all cards: each gets a yes or no.
  const updating = useUpdatingMods();
  // Once for all cards too: each gets its place in a series, if any.
  const places = useSeriesPlaces();
  const indexMods = useIndexMods().data;
  const indexIds = useMemo(
    () => new Map((indexMods ?? []).flatMap((m) => (m.modId ? [[m.modId, m.entry.id]] : []))),
    [indexMods],
  );
  // A game's copies are its versions: one card, the current one's.
  const gameVersions = useGameVersions(profiles.data, games.data);
  const placeOf = (p: Profile) => {
    const indexId = p.modId === null ? undefined : indexIds.get(p.modId);
    if (p.modId === null) return seriesOf(places, { gameId: p.gameId });
    return indexId ? seriesOf(places, { indexId }) : undefined;
  };
  const [adding, setAdding] = useState(false);
  const [finding, setFinding] = useState(false);
  const [imported, setImported] = useState<number | null>(null);
  // A mod added with its game: both listed, as when several are dropped.
  const [added, setAdded] = useState<Outcome | null>(null);
  const [sort, setSort] = useState(getLibrarySort);
  const [collapsed, setCollapsed] = useState(getCollapsedGroups);
  // Read once: going to Discover clears it, and leaves the page anyway.
  const [discoverHint] = useState(getDiscoverHint);
  // Nothing more to find once every mod of the list is installed.
  const moreMods = indexMods?.some((m) => m.modId === null);
  function saveCollapsed(next: Set<string>) {
    setCollapsed(next);
    setCollapsedGroups(next);
  }
  function toggleGroup(key: string) {
    const next = new Set(collapsed);
    if (!next.delete(key)) next.add(key);
    saveCollapsed(next);
  }
  /** Folds or opens the groups shown; another sort's keep how they were. */
  function foldAll(keys: string[], fold: boolean) {
    const next = new Set(collapsed);
    for (const key of keys) {
      if (fold) next.add(key);
      else next.delete(key);
    }
    saveCollapsed(next);
  }
  const [query, setQuery] = useState(lastQuery);
  // Filtered a moment behind the typing, so the field keeps up with the keys.
  const searched = useDeferredValue(query);
  // Games and mods arrive from many places; an old search shouldn't hide a new one.
  const known = knownProfiles;
  if (query && known && profiles.data?.some((p) => !known.has(p.id))) setQuery("");
  useEffect(() => {
    lastQuery = query;
    if (profiles.data) knownProfiles = new Set(profiles.data.map((p) => p.id));
  });
  // Only picked (and remembered as seen) when it's shown.
  const [trivia] = useState(() => (getShowTrivia() ? startupTrivia() : null));
  const list = useRef<HTMLDivElement>(null);
  // Once the cards are laid out, so the old position means the same.
  const loaded = !!profiles.data && !!games.data;
  useLayoutEffect(() => {
    if (loaded && list.current) returnToLibrary(list.current);
  }, [loaded]);

  const { play: playCard, launch, dialogs } = useCardPlay(games.data);

  /** A single game imported opens right away; several are counted. */
  async function showImported(installs: Install[]) {
    if (installs.length === 1) {
      const all = await queryClient.fetchQuery(profilesQuery).catch(() => []);
      // The game's own play profile, not one of a mod played on it.
      const profile = all.find((p) => p.installId === installs[0].id && !p.modId);
      if (profile) {
        navigate({ to: "/profiles/$profileId", params: { profileId: profile.id } });
        return;
      }
    }
    setImported(installs.length);
  }

  const addButton = (
    <Button
      onClick={() => {
        setImported(null);
        setAdding(true);
      }}
    >
      <PackagePlus className="size-4" aria-hidden />
      {t("library.add")}
    </Button>
  );

  // First start, or a wizard that was interrupted after adding games.
  if (setup.data && !setup.data.completed && (!setup.data.hasInstalls || setup.data.step))
    return <Navigate to="/setup" />;

  const gameById = new Map(games.data?.map((g) => [g.id, g]));
  // Everything Steam and GOG sell is here already (Keen 6 isn't sold):
  // nothing for the store search to find. Demos and betas don't count.
  const owned = new Set(
    (profiles.data ?? [])
      .filter((p) => {
        const kind = gameById.get(p.gameId)?.versions.find((v) => v.id === p.versionId)?.kind;
        return p.modId === null && (kind ?? "release") === "release";
      })
      .map((p) => p.gameId),
  );
  const searchKeys = shortcut(t, "F");
  const ownsAllSold = SOLD_GAMES.every((id) => owned.has(id));
  const error = launch.error ?? profiles.error;
  const empty = profiles.data?.length === 0;
  const needsRuntime = !empty && runtime.data && !runtime.data.active;
  const needle = searched.trim().toLowerCase();
  // Mods, and a game's current version where its first version was: the
  // list comes most recently played first, so that's where the game goes.
  const cards: Profile[] = [];
  const placed = new Set<string>();
  for (const p of profiles.data ?? []) {
    if (p.modId !== null) cards.push(p);
    else if (!placed.has(p.gameId)) {
      placed.add(p.gameId);
      cards.push(gameVersions.get(p.gameId)?.current ?? p);
    }
  }
  const versionsOf = (p: Profile) =>
    p.modId === null ? (gameVersions.get(p.gameId)?.versions ?? [p]) : [p];
  const matches = (p: Profile) => {
    const game = gameById.get(p.gameId);
    const version = game?.versions.find((v) => v.id === p.versionId)?.label;
    return [
      p.label,
      game?.title,
      game?.shortTitle,
      version,
      ...seriesSearchText(placeOf(p), i18n.language),
    ].some((s) => s?.toLowerCase().includes(needle));
  };
  // A game is found by any of its versions ("demo").
  const shown = needle ? cards.filter((p) => versionsOf(p).some(matches)) : cards;
  const arranged = arrange(shown, sort, games.data ?? [], i18n.language, placeOf, (p) =>
    // A version just added brings its game up.
    Math.max(...versionsOf(p).map((v) => v.addedAt)),
  );
  // As in Discover, a search keeps a series' parts together, in order, whatever the sort.
  const groups = needle
    ? arranged.map((g) => ({ ...g, profiles: keepSeriesTogether(g.profiles, placeOf) }))
    : arranged;
  // Names on more than one card, e.g. two mods called the same.
  const labels = cards.map((p) => p.label);
  const shared = new Set(labels.filter((label, i) => labels.indexOf(label) !== i));
  // All at once, when there's more than one group and no search opens them anyway.
  const groupKeys = groups.filter((g) => g.key !== "all").map((g) => g.key);
  const canFoldAll = groupKeys.length > 1 && !needle;
  const allFolded = groupKeys.every((key) => collapsed.has(key));
  const foldAllLabel = t(allFolded ? "library.expandAll" : "library.collapseAll");

  return (
    <>
      <PageHeader title={t("library.title")} actions={!empty && addButton} />
      {trivia && (
        // Dashed, with a Bloog and the pixel font, so it reads as a joke and not as news.
        <aside className="-mt-2 mb-6 flex items-center gap-3 rounded-lg border border-dashed border-border bg-surface/60 px-4 py-2.5">
          <Bloog className="size-6 shrink-0" />
          <p className="text-sm text-muted">
            <span className="mr-2 font-pixel text-[0.6rem] text-accent uppercase">
              {t("library.trivia")}
            </span>
            <span className="italic">{triviaText(trivia, i18n.language)}</span>
          </p>
        </aside>
      )}
      {dialogs}
      {adding && (
        <AddModDialog
          onClose={() => setAdding(false)}
          onInstalled={(mod, games) => {
            setAdding(false);
            queryClient.invalidateQueries({ queryKey: profilesKey });
            if (games.length > 0) setAdded({ games, mods: [mod], failed: [] });
            else navigate({ to: "/profiles/$profileId", params: { profileId: mod.profileId } });
          }}
          onGamesImported={(installs) => {
            setAdding(false);
            showImported(installs);
          }}
          onFindOwned={
            ownsAllSold
              ? undefined
              : () => {
                  setAdding(false);
                  setFinding(true);
                }
          }
        />
      )}
      {added && <AddedDialog outcome={added} onClose={() => setAdded(null)} />}
      {finding && (
        <FindOwnedDialog
          onClose={() => setFinding(false)}
          onImported={(count) => {
            setFinding(false);
            setImported(count);
          }}
        />
      )}

      {/* Notices; without any, no gap above the sort row. */}
      <div className="mb-4 grid gap-3 empty:hidden">
        {needsRuntime && (
          <Card className="grid gap-3 p-5">
            <h2 className="font-semibold">{t("runtime.neededTitle")}</h2>
            <p className="text-sm text-muted">{t("runtime.needed")}</p>
            {runtime.data?.downloadAvailable ? (
              <InstallRuntimeButton
                label={t("runtime.install", { version: runtime.data.pinnedVersion })}
              />
            ) : (
              <p className="text-sm">{t("errors.unsupportedPlatform")}</p>
            )}
          </Card>
        )}
        {imported !== null && <Notice>{t("library.imported", { count: imported })}</Notice>}
        {error && <Notice tone="error">{errorMessage(t, error)}</Notice>}
      </div>

      {!loaded && !profiles.error && !games.error && <Loading label={t("library.loading")} />}

      {empty && (
        <EmptyState title={t("library.emptyTitle")}>
          <p className="max-w-md text-sm text-muted">{t("library.empty")}</p>
          <div className="flex flex-wrap justify-center gap-3">
            {addButton}
            <Button variant="secondary" onClick={() => setFinding(true)}>
              <Search className="size-4" aria-hidden />
              {t("library.findOwned")}
            </Button>
            <Link to="/discover" search={{ tab: "games" }} className={buttonClass("secondary")}>
              <Compass className="size-4" aria-hidden />
              {t("library.freeGames")}
            </Link>
          </div>
        </EmptyState>
      )}

      {profiles.data && profiles.data.length > 0 && (
        <div className="mb-4 flex flex-wrap items-center gap-3">
          <label className="relative max-w-md min-w-48 flex-1">
            <span className="sr-only">{t("library.search")}</span>
            <Search
              className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted"
              aria-hidden
            />
            <input
              type="search"
              title={`${t("library.search")} (${searchKeys.label})`}
              aria-keyshortcuts={searchKeys.aria}
              autoComplete="off"
              className="w-full rounded-lg border border-border bg-surface-raised py-2 pr-3 pl-9 text-sm"
              placeholder={t("library.search")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </label>
          <label className="ml-auto flex items-center gap-2 text-sm text-muted">
            {t("library.sortBy")}
            <select
              className="rounded-lg border border-border bg-surface-raised px-3 py-2 text-sm text-ink"
              value={sort}
              onChange={(e) => {
                const value = e.target.value as LibrarySort;
                setSort(value);
                setLibrarySort(value);
              }}
            >
              {librarySorts.map((s) => (
                <option key={s} value={s}>
                  {t(`library.sort.${s}`)}
                </option>
              ))}
            </select>
          </label>
          {canFoldAll && (
            // In a narrow window the icon alone, its label as a tooltip.
            <Button
              variant="ghost"
              className="px-3 max-lg:px-2.5"
              title={foldAllLabel}
              onClick={() => foldAll(groupKeys, !allFolded)}
            >
              {allFolded ? (
                <ChevronsUpDown className="size-4" aria-hidden />
              ) : (
                <ChevronsDownUp className="size-4" aria-hidden />
              )}
              <span className="max-lg:sr-only">{foldAllLabel}</span>
            </Button>
          )}
        </div>
      )}

      {profiles.data && profiles.data.length > 0 && shown.length === 0 && (
        <div className="flex flex-wrap items-center gap-3">
          <Notice>{t("library.noMatch")}</Notice>
          <Button variant="secondary" onClick={() => setQuery("")}>
            {t("library.clearSearch")}
          </Button>
        </div>
      )}

      {/* Folded groups sit close together; open ones keep room below their cards. */}
      <div ref={list} className="grid gap-3">
        {groups.map((group) => {
          const grouped = group.key !== "all";
          const title = group.series
            ? seriesName(group.series, i18n.language)
            : group.key === "games" ||
                group.key === "mods" ||
                group.key === "levelpacks" ||
                group.key === STANDALONE ||
                group.key === NO_SERIES
              ? t(`library.group.${group.key}`)
              : (gameById.get(group.key)?.title ?? group.key);
          // A search shows what it found, folded away or not.
          const open = !grouped || !!needle || !collapsed.has(group.key);
          const count = (
            <span className="min-w-6 rounded-full border border-border bg-surface-raised px-2 text-center font-pixel text-[0.6rem] leading-5 text-muted">
              {group.profiles.length}
            </span>
          );
          const listId = `library-group-${group.key}`;
          // Grouped by game: the game's page, its current version's, as its card leads.
          const gamePage = group.series ? undefined : gameVersions.get(group.key)?.current;
          return (
            <section
              key={group.key}
              aria-label={grouped ? title : undefined}
              className={open ? "pb-5 last:pb-0" : undefined}
            >
              {grouped && (
                <div
                  className={`flex flex-wrap items-center gap-x-4 gap-y-1 ${open ? "mb-3" : ""}`}
                >
                  <h2 className="font-semibold">
                    {needle ? (
                      <span className="flex items-center gap-2">
                        {title}
                        {count}
                      </span>
                    ) : (
                      <button
                        type="button"
                        aria-expanded={open}
                        aria-controls={open ? listId : undefined}
                        onClick={() => toggleGroup(group.key)}
                        className="-ml-1 flex cursor-pointer items-center gap-2 rounded-md px-1 select-none hover:text-accent"
                      >
                        <ChevronRight
                          className={`size-4 text-muted transition-transform ${open ? "rotate-90" : ""}`}
                          aria-hidden
                        />
                        {title}
                        {count}
                      </button>
                    )}
                  </h2>
                  {/* The folding heading can't be the link: the series' page beside it. */}
                  {group.series && (
                    <Link
                      to="/series/$seriesId"
                      params={{ seriesId: group.series.id }}
                      aria-label={t("library.toSeriesNamed", { name: title })}
                      className="inline-flex items-center gap-1 text-sm text-muted underline-offset-2 hover:text-accent hover:underline"
                    >
                      {t("library.toSeries")}
                      <ArrowRight className="size-3.5" aria-hidden />
                    </Link>
                  )}
                  {gamePage && (
                    <Link
                      to="/profiles/$profileId"
                      params={{ profileId: gamePage.id }}
                      onClick={() => leaveLibrary(gamePage.id)}
                      aria-label={t("library.toGameNamed", { name: title })}
                      className="inline-flex items-center gap-1 text-sm text-muted underline-offset-2 hover:text-accent hover:underline"
                    >
                      {t("library.toGame")}
                      <ArrowRight className="size-3.5" aria-hidden />
                    </Link>
                  )}
                </div>
              )}
              {/* Folded away, the cards aren't rendered at all. */}
              {open && (
                <ul
                  id={listId}
                  className="grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-4"
                >
                  {group.profiles.map((profile) => {
                    const versions = versionsOf(profile);
                    return (
                      <li
                        // The game's, whichever version is current.
                        key={profile.modId === null ? `game:${profile.gameId}` : profile.id}
                        // The game's every version: the one the page was left on may
                        // not be current any more when coming back.
                        data-profile-ids={versions.map((v) => v.id).join(" ")}
                        // Cards out of view skip layout and paint; big libraries have hundreds.
                        className="[contain-intrinsic-size:auto_20rem] [content-visibility:auto]"
                        onClickCapture={(e) => {
                          if ((e.target as Element).closest("a")) leaveLibrary(profile.id);
                        }}
                      >
                        <ProfileCard
                          profile={profile}
                          game={gameById.get(profile.gameId)}
                          heading={grouped ? "h3" : "h2"}
                          sharedLabel={shared.has(profile.label)}
                          canPlay={!!runtime.data?.active && !launch.isPending}
                          updating={profile.modId !== null && updating.has(profile.modId)}
                          series={placeOf(profile)}
                          // The group's heading names the series.
                          seriesLine={group.series ? "number" : true}
                          versions={versions.length > 1 ? versions : undefined}
                          onPlay={playCard}
                        />
                      </li>
                    );
                  })}
                </ul>
              )}
            </section>
          );
        })}
      </div>
      {discoverHint && !needle && profiles.data && profiles.data.length > 0 && moreMods && (
        <Card className="mt-8 flex flex-wrap items-center gap-x-6 gap-y-3 p-5">
          <div className="grid min-w-60 flex-1 gap-1">
            <h2 className="font-semibold">{t("library.moreMods")}</h2>
            <p className="max-w-2xl text-sm text-muted">
              {t("library.moreModsText", {
                n: formatNumber(i18n.language, indexMods?.length ?? 0),
              })}
            </p>
          </div>
          <Link to="/discover" className={buttonClass("secondary")}>
            <Compass className="size-4" aria-hidden />
            {t("library.toDiscover")}
          </Link>
        </Card>
      )}
      {profiles.data && profiles.data.length > 0 && (
        <StatusBar profiles={profiles.data} updatedAt={profiles.dataUpdatedAt} />
      )}
    </>
  );
}
