import { useMutation, useQueryClient } from "@tanstack/react-query";
import {
  Link,
  useNavigate,
  useParams,
  useRouter,
  useRouterState,
  useSearch,
} from "@tanstack/react-router";
import { ArrowLeft, Info } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, events, type LevelStart, type Profile, type WorldStart } from "../bindings";
import { useGames } from "../catalog";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { gameVersionLabels, useGameVersions } from "../library/gameVersions";
import { scroller } from "../library/scroll";
import { useProfiles } from "../library/queries";
import { setNewLevelsShown } from "../preferences";
import { useRuntimeStatus } from "../runtime/queries";
import { Notice } from "../ui/Notice";
import { Tabs, type TabItem } from "../ui/Tabs";
import { ConfigPanel } from "./ConfigPanel";
import { ControlsSheet } from "./Controls";
import { GameVersionsPanel } from "./GameVersionsPanel";
import { useControlsGate } from "./controlsGate";
import { useNewLevelsGate } from "./newLevelsGate";
import { playLabel } from "./playChoices";
import { Hero } from "./Hero";
import { useNote } from "./notes";
import { NotesPanel } from "./NotesPanel";
import { ReadmePanel } from "./ReadmePanel";
import { useReadmes } from "./readme";
import { SavesPanel } from "./SavesPanel";
import { ScreenshotsPanel } from "./ScreenshotsPanel";
import { VideosPanel } from "./VideosPanel";
import { WorldsPanel } from "./WorldsPanel";
import { useWorlds } from "./worlds";
import { useVariants } from "./variants";
import { useVariantGate } from "./variantGate";
import { VariantsPanel } from "./VariantsPanel";
import { allScreenshotsKey, allVideosKey, useScreenshotsOf, useVideosOf } from "./captures";
import { useSaves } from "./saves";
import { refreshProfileFiles } from "./refresh";
import { useSeries } from "../discover/queries";
import { seriesName } from "../series/series";
import { useBackPath } from "../shell/navSection";

type Tab =
  | "versions"
  | "readme"
  | "controls"
  | "worlds"
  | "variants"
  | "saves"
  | "screenshots"
  | "videos"
  | "notes"
  | "config";

export function ProfileRoute() {
  const { profileId } = useParams({ from: "/profiles/$profileId" });
  const { show } = useSearch({ from: "/profiles/$profileId" });
  const entry = useRouterState({ select: (s) => s.location.state.__TSR_key });
  // Keyed, so going from one profile straight to another (a mod played over
  // another links to it) starts on its first tab again, and going to the
  // Saves tab from the dialog after a game works on that profile's own page.
  // `show` too, as it can follow the history entry a moment later.
  return <ProfileDetail key={`${profileId} ${entry} ${show}`} profileId={profileId} show={show} />;
}

/** One game or mod: play it, read about it, manage saves, screenshots, videos and settings (§8.3). */
export function ProfileDetail({
  profileId,
  show,
}: {
  profileId: string;
  /**
   * The library card's links: `variant` opens on the Variants tab, at the
   * variant played; `saves` on the Saves tab; `versions` on a game's
   * Versions tab.
   */
  show?: "variant" | "saves" | "versions";
}) {
  const { t, i18n } = useTranslation();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const games = useGames();
  const runtime = useRuntimeStatus();
  const profiles = useProfiles();
  // Until the player picks one: the README if the mod has one, else saves.
  const [picked, setTab] = useState<Tab | null>(
    show === "variant" ? "variants" : show === "saves" ? "saves" : (show ?? null),
  );
  // The Variants tab scrolls to the variant played, once, when asked to.
  const [seekVariant, setSeekVariant] = useState(show === "variant");

  // The page shares its scrolling area with the library, which may have been far down.
  useLayoutEffect(() => {
    const main = scroller();
    if (main) main.scrollTop = 0;
  }, [profileId]);

  useEffect(() => {
    // The game may have saved, made an automatic backup before, or the
    // player took screenshots or videos.
    const unlisten = events.playSessionEnded.listen(() => {
      refreshProfileFiles(queryClient, profileId);
      // Of every version, which this page shows together.
      queryClient.invalidateQueries({ queryKey: allScreenshotsKey });
      queryClient.invalidateQueries({ queryKey: allVideosKey });
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [queryClient, profileId]);

  const launch = useMutation({
    // This page's game or mod, or another version of the game.
    mutationFn: ({
      id,
      world,
      variant,
      onlyNew,
      level,
    }: {
      id: string;
      world: WorldStart | null;
      variant: string | null;
      onlyNew: boolean;
      level: LevelStart | null;
    }) => unwrap(commands.launchProfile(id, world, variant, onlyNew, level, i18n.language)),
    onSettled: (_, __, { id }) => {
      // Starting a world or another variant swaps the saves the game sees.
      refreshProfileFiles(queryClient, id);
    },
    // Another version started goes on on its own page.
    onSuccess: (_, { id }) => {
      if (id !== profileId) navigate({ to: "/profiles/$profileId", params: { profileId: id } });
    },
  });
  // The world and variant to start once the controls have been shown, if
  // they are, and whether a level pack plays only its new levels (Keen 4-6:
  // the level picked).
  const world = useRef<WorldStart | null>(null);
  const variant = useRef<string | null>(null);
  const onlyNew = useRef(false);
  const level = useRef<LevelStart | null>(null);
  // The level pack whose new levels needn't be explained again after this start.
  const explained = useRef<string | null>(null);

  const profile = profiles.data?.find((p) => p.id === profileId);
  const game = games.data?.find((g) => g.id === profile?.gameId);
  // A game's other copies, its versions; each has a page like this one.
  const allVersions = useGameVersions(profiles.data, games.data);
  const group = profile?.modId === null ? allVersions.get(profile.gameId) : undefined;
  const versions = group && group.versions.length > 1 ? group : undefined;
  const versionLabels = versions && gameVersionLabels(versions.versions, game, t, i18n.language);
  // The first start of a series shows its keys first.
  const gate = useControlsGate((id) => {
    if (explained.current !== null) setNewLevelsShown(explained.current);
    launch.mutate({
      id,
      world: world.current,
      variant: variant.current,
      onlyNew: onlyNew.current,
      level: level.current,
    });
  });
  // Only a level pack's new levels: what that does or which level, before
  // the controls.
  const newLevelsGate = useNewLevelsGate(
    (p, picked, shown) => {
      level.current = picked;
      explained.current = shown;
      gate.play(p, game);
    },
    () => gate.asks(game),
  );
  // A mod with variants asks which one until the player has chosen (§9.7).
  const variantGate = useVariantGate(
    (p, picked) => {
      variant.current = picked;
      newLevelsGate.play(p, onlyNew.current);
    },
    async (p) => newLevelsGate.asks(p, onlyNew.current) || (await gate.asks(game)),
  );
  const readmes = useReadmes(profile);
  const saves = useSaves(profileId);
  // A game's versions keep their own captures; its page shows them together.
  const captureIds = versions ? versions.versions.map((p) => p.id) : [profileId];
  const shots = useScreenshotsOf(captureIds);
  const note = useNote(profile);
  const videos = useVideosOf(captureIds);
  const worlds = useWorlds({ id: profileId, worlds: !!profile?.worlds });
  const variants = useVariants({ id: profileId, variantCount: profile?.variantCount ?? 0 });

  /**
   * With `pick`, that variant; without, the one chosen, or the picker.
   * `only`: a level pack's new levels alone.
   */
  function play(start: WorldStart | null, pick?: string, only = false) {
    if (!profile) return;
    world.current = start;
    onlyNew.current = only;
    variantGate.play(profile, pick);
  }

  /** Another version of the game, whose page then opens. */
  function playVersion(other: Profile) {
    world.current = null;
    variant.current = null;
    onlyNew.current = false;
    level.current = null;
    explained.current = null;
    gate.play(other, game);
  }

  // A mod just installed opens before the list has been fetched again.
  if (profiles.data && !profile && !profiles.isFetching) {
    return (
      <>
        <BackLink />
        <Notice tone="error">{t("profile.notFound")}</Notice>
      </>
    );
  }

  const readme = !!readmes.data?.length;
  const gameKeys = !!game && !profile?.modId;
  const controls = { id: "controls" as const, label: t("profile.tabControls") };
  const tabs: TabItem<Tab>[] = [
    // What to play comes first: a mod's worlds or variants. A game's
    // versions come after its saves: few players need them often.
    ...(profile?.worlds
      ? [
          {
            id: "worlds" as const,
            label: t("profile.tabWorlds"),
            count: worlds.data?.worlds?.length,
          },
        ]
      : []),
    ...(profile && profile.variantCount > 0
      ? [
          {
            id: "variants" as const,
            label: t("variants.tab"),
            count: variants.data?.variants?.length,
          },
        ]
      : []),
    ...(readme ? [{ id: "readme" as const, label: t("profile.tabReadme") }] : []),
    // A game's keys are what its page is read for, after its README; without
    // one after the saves, so the page opens on its first tab. A mod's own
    // README comes first.
    ...(gameKeys && readme ? [controls] : []),
    { id: "saves", label: t("profile.tabSaves"), count: saves.data?.length },
    ...(gameKeys && !readme ? [controls] : []),
    ...(versions
      ? [{ id: "versions" as const, label: t("gameVersions.tab"), count: versions.versions.length }]
      : []),
    {
      id: "screenshots",
      label: t("profile.tabScreenshots"),
      count: shots.data?.length,
    },
    { id: "videos", label: t("profile.tabVideos"), count: videos.data?.length },
    {
      id: "notes",
      label: t("notes.tab"),
      mark: note.data?.trim() ? t("notes.written") : undefined,
    },
    ...(game && profile?.modId ? [controls] : []),
    { id: "config", label: t("profile.tabConfig") },
  ];
  // Opens on the first: the worlds or variants, else the README, else the
  // saves.
  const tab = tabs.find((x) => x.id === picked)?.id ?? tabs[0].id;
  // Wait for the README so the first tab doesn't change under the player.
  const tabsReady = !(readmes.isEnabled && readmes.isPending);

  return (
    <>
      <BackLink />
      {profile && (
        <Hero
          profile={profile}
          game={game}
          canPlay={!!runtime.data?.active && !launch.isPending}
          onPlay={play}
          onShowVariant={() => {
            setTab("variants");
            setSeekVariant(true);
          }}
          onShowVersions={() => setTab("versions")}
          versions={
            versions &&
            versionLabels && {
              profiles: versions.versions,
              all: versions.versions,
              game,
              current: versions.current,
              labels: versionLabels,
              play: playVersion,
            }
          }
          modCount={
            profiles.data?.filter((p) => p.modId !== null && p.installId === profile.installId)
              .length ?? 0
          }
        />
      )}
      {gate.dialog}
      {newLevelsGate.dialog}
      {variantGate.dialog}
      {launch.error && (
        <div className="mb-4">
          <Notice tone="error">{errorMessage(t, launch.error)}</Notice>
        </div>
      )}

      {profile && tabsReady && (
        <Tabs tabs={tabs} selected={tab} onSelect={setTab} label={t("profile.tabs")}>
          {/* Text and lists of rows stay narrow to be read; keys, variants,
              worlds and captures take the width beside the picture above. */}
          <div
            className={`@container ${["readme", "saves", "notes", "config"].includes(tab) ? "max-w-3xl" : ""}`}
          >
            {readmes.data && tab === "readme" && (
              <>
                {/* Readmes tell players of their time to run batch files and set up DOSBox. */}
                {/* Not while the game is missing: there's no button to press yet. */}
                {profile.missingGame === null && (
                  <p className="mb-3 flex items-start gap-2 text-sm text-muted">
                    <Info className="mt-0.5 size-4 shrink-0" aria-hidden />
                    {t(profile.modId ? "readme.handled" : "readme.handledGame", {
                      button: playLabel(t, profile),
                    })}
                  </p>
                )}
                {profile.modId ? (
                  <ReadmePanel key={profile.id} modId={profile.modId} readmes={readmes.data} />
                ) : (
                  profile.installId && (
                    <ReadmePanel
                      key={profile.id}
                      installId={profile.installId}
                      readmes={readmes.data}
                    />
                  )
                )}
              </>
            )}
            {tab === "versions" && versions && versionLabels && (
              <GameVersionsPanel
                profile={profile}
                game={game}
                versions={versions.versions}
                current={versions.current}
                labels={versionLabels}
                canPlay={!!runtime.data?.active && !launch.isPending}
                onPlay={(p) => (p.id === profile.id ? play(null) : playVersion(p))}
                onShowSaves={() => setTab("saves")}
              />
            )}
            {tab === "controls" && game && <ControlsSheet profile={profile} game={game} />}
            {tab === "worlds" && (
              <WorldsPanel
                profile={profile}
                canPlay={!!runtime.data?.active && !launch.isPending}
                onPlay={play}
              />
            )}
            {tab === "variants" && (
              <VariantsPanel
                profile={profile}
                canPlay={!!runtime.data?.active && !launch.isPending}
                onPlay={(v) => play(null, v)}
                seekActive={seekVariant}
                onSought={() => setSeekVariant(false)}
              />
            )}
            {tab === "saves" && (
              <SavesPanel
                profile={profile}
                game={game}
                onShowWorlds={() => setTab("worlds")}
                onShowVariants={() => setTab("variants")}
                version={versionLabels?.get(profile.id)}
                onShowVersions={() => setTab("versions")}
                elsewhere={versions?.versions
                  .filter((p) => p.id !== profile.id && p.saveCount > 0)
                  .map((p) => ({
                    id: p.id,
                    label: versionLabels?.get(p.id) ?? p.label,
                    saveCount: p.saveCount,
                  }))}
              />
            )}
            {tab === "screenshots" && (
              <ScreenshotsPanel profile={profile} versions={versionLabels} />
            )}
            {tab === "videos" && <VideosPanel profile={profile} versions={versionLabels} />}
            {tab === "notes" && <NotesPanel profile={profile} severalVersions={!!versions} />}
            {tab === "config" && <ConfigPanel profileId={profile.id} />}
          </div>
        </Tabs>
      )}
    </>
  );
}

/**
 * To the library; back to the series, by its name, when the page was opened
 * from one.
 */
function BackLink() {
  const { t, i18n } = useTranslation();
  const router = useRouter();
  const back = useBackPath();
  const seriesId = back?.match(/^\/series\/([^/]+)$/)?.[1];
  const series = useSeries().data?.find((s) => s.id === decodeURIComponent(seriesId ?? ""));
  const className = "mb-2 inline-flex items-center gap-1 text-sm text-muted hover:text-ink";
  if (seriesId && router.history.canGoBack()) {
    return (
      // Back rather than a link: the series' page as it was left, scrolled
      // to the part.
      <button
        type="button"
        onClick={() => router.history.back()}
        className={`${className} cursor-pointer`}
      >
        <ArrowLeft className="size-4" aria-hidden />
        {series ? seriesName(series, i18n.language) : t("series.back")}
      </button>
    );
  }
  return (
    <Link to="/" className={className}>
      <ArrowLeft className="size-4" aria-hidden />
      {t("profile.back")}
    </Link>
  );
}
