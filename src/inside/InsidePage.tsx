import { useQuery } from "@tanstack/react-query";
import { Link, useParams, useRouter } from "@tanstack/react-router";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  ArrowLeft,
  ChevronDown,
  ExternalLink,
  FolderOutput,
  Gem,
  Ghost,
  Globe,
  Image,
  type LucideIcon,
  Map as MapIcon,
  Music,
  Palette,
  Volume2,
} from "lucide-react";
import { type ReactNode, useLayoutEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  type Count,
  commands,
  type Insight,
  type KnownPatch,
  type LevelInfo,
  type Profile,
  type Sounds,
  type Things,
} from "../bindings";
import { useGames } from "../catalog";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { byVersion, gameVersionLabels } from "../library/gameVersions";
import { useProfiles } from "../library/queries";
import { scroller } from "../library/scroll";
import { folderName } from "../profile/saves";
import { variantName } from "../profile/variants";
import { WorldDetails } from "../profile/WorldDetails";
import { useActiveWorld, useWorlds, worldName } from "../profile/worlds";
import { useBackPath } from "../shell/navSection";
import { Badge } from "../ui/Badge";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { Disclosure } from "../ui/Disclosure";
import { Loading } from "../ui/Loading";
import { Menu } from "../ui/Menu";
import { Notice } from "../ui/Notice";
import { PageHeader } from "../ui/PageHeader";
import { PlayButton } from "../ui/PlayButton";
import { SectionNav } from "../ui/SectionNav";
import { Tabs } from "../ui/Tabs";
import { levelTitle, useExportLevels } from "./exportLevels";
import { useExportSounds } from "./exportSounds";
import { useExportThings } from "./exportThings";
import { GraphicsSheets } from "./GraphicsSheets";
import { LevelMap, type LevelView } from "./LevelMap";
import { PartShown } from "./part";
import { usePlayLevel } from "./playLevel";
import { SoundList } from "./SoundList";
import { ThingList } from "./Things";
import { TileSheets } from "./TileSheets";
import { useThings } from "./useThings";
import { useThumbnails } from "./useThumbnails";

export function InsideRoute() {
  const { profileId } = useParams({ from: "/profiles/$profileId/inside" });
  return <InsidePage key={profileId} profileId={profileId} />;
}

/** "What's inside": the levels of a game or mod, and what a mod changes. */
export function InsidePage({ profileId }: { profileId: string }) {
  const { t, i18n } = useTranslation();
  const profiles = useProfiles();
  const profile = profiles.data?.find((p) => p.id === profileId);
  const variant = profile?.activeVariant ?? null;
  // Of a mod whose own menu starts whole games, the folder of the one picked.
  const [picked, setPicked] = useState<string | null>(null);
  const read = (shown: string | null) => ({
    // Read anew on every visit: it's quick, and the files may have changed.
    queryKey: ["insight", profileId, profile?.installId, shown, profile?.activeWorld],
    queryFn: () => unwrap(commands.profileInsight(profileId, shown)),
    enabled: !!profile,
    retry: false,
  });
  // Without a part named, the first one's.
  const first = useQuery(read(variant?.id ?? null));
  const insight = useQuery(read(variant?.id ?? picked));
  const parts = first.data?.parts ?? [];
  const part = picked ?? parts[0] ?? null;

  // The page shares its scrolling area with the one it was opened from.
  useLayoutEffect(() => {
    const main = scroller();
    if (main) main.scrollTop = 0;
  }, []);

  if (profiles.data && !profile && !profiles.isFetching)
    return <Notice tone="error">{t("profile.notFound")}</Notice>;
  if (!profile) return <Loading />;
  const contents = insight.isError ? (
    <div className="grid justify-items-start gap-3">
      <Notice tone="error">{errorMessage(t, insight.error)}</Notice>
      <Button
        variant="secondary"
        disabled={insight.isFetching}
        onClick={() => void insight.refetch()}
      >
        {t("jobs.retry")}
      </Button>
    </div>
  ) : insight.data ? (
    <PartShown value={part}>
      <Contents key={part} profile={profile} insight={insight.data} />
    </PartShown>
  ) : (
    <Loading />
  );
  return (
    <>
      <BackLink profileId={profileId} />
      <Header profile={profile} />
      {part && parts.length > 1 ? (
        <Tabs
          tabs={parts.map((id) => ({
            id,
            label: folderName(profile.saveDirs, id, i18n.language),
          }))}
          selected={part}
          onSelect={setPicked}
          label={t("inside.parts")}
        >
          {contents}
        </Tabs>
      ) : (
        contents
      )}
    </>
  );
}

/**
 * To the game's or mod's page: back in the history where it was opened from
 * there, so Back (B, Backspace) on that page doesn't lead here again.
 */
function BackLink({ profileId }: { profileId: string }) {
  const { t } = useTranslation();
  const router = useRouter();
  const from = useBackPath();
  const className = "mb-2 inline-flex items-center gap-1 text-sm text-muted hover:text-ink";
  const content = (
    <>
      <ArrowLeft className="size-4" aria-hidden />
      {t("common.back")}
    </>
  );
  return from === `/profiles/${profileId}` && router.history.canGoBack() ? (
    <button
      type="button"
      onClick={() => router.history.back()}
      className={`${className} cursor-pointer`}
    >
      {content}
    </button>
  ) : (
    <Link to="/profiles/$profileId" params={{ profileId }} className={className}>
      {content}
    </Link>
  );
}

/** The name, with the variant and the current world in brackets, and what the page is. */
function Header({ profile }: { profile: Profile }) {
  const { t, i18n } = useTranslation();
  const variant = profile.activeVariant;
  const world = useActiveWorld(profile);
  const games = useGames();
  const profiles = useProfiles();
  const details = [
    variant && variantName(variant, i18n.language),
    world && worldName(t, world),
  ].filter(Boolean);
  // A game's version, which its name doesn't say.
  const versions =
    profile.modId === null
      ? (profiles.data ?? []).filter((p) => p.modId === null && p.gameId === profile.gameId)
      : [];
  const game = games.data?.find((g) => g.id === profile.gameId);
  const version =
    games.data &&
    gameVersionLabels([...versions].sort(byVersion(game)), game, t, i18n.language).get(profile.id);
  return (
    <>
      <PageHeader
        title={details.length > 0 ? `${profile.label} (${details.join(", ")})` : profile.label}
      />
      <p className="-mt-4 mb-6 text-sm text-muted">
        {[t("inside.title"), version].filter(Boolean).join(" · ")}
      </p>
    </>
  );
}

/** The sections of the page, in order, for the bar that jumps to them. */
const sectionIds = ["levels", "enemies", "items", "graphics", "sound", "texts", "program"] as const;
type SectionId = (typeof sectionIds)[number];

function Contents({ profile, insight }: { profile: Profile; insight: Insight }) {
  const { t } = useTranslation();
  const { contents, files, texts, patches, knownPatches, otherPatches, tool } = insight;
  const { data: things, isPending: looking } = useThings(profile);
  const titles: Record<SectionId, string> = {
    levels: t("inside.levels"),
    enemies: t("inside.enemies"),
    items: t("inside.items"),
    graphics: t("inside.graphics"),
    // Keen 1-3 have no music.
    sound: t(insight.sounds?.music.total === 0 ? "inside.soundOnly" : "inside.sound"),
    texts: t("inside.texts"),
    program: t("inside.program"),
  };
  const shown: Record<SectionId, boolean> = {
    levels: true,
    // They take longer. Their places are held, so the bar doesn't change under
    // the pointer.
    enemies: looking || (!!things && things.enemies.length > 0),
    items: looking || (!!things && things.items.length > 0),
    graphics: !!contents?.graphics || insight.levels.length > 0,
    sound: !!contents?.sound || !!insight.sounds,
    texts: texts.length > 0 || files.texts.length > 0,
    program: patches > 0 || files.program.length > 0,
  };
  const sections = sectionIds.filter((id) => shown[id]);
  return (
    <div className="grid grid-cols-1 gap-8">
      <div className="grid gap-4">
        <Summary profile={profile} insight={insight} things={things} />
        <Exports profile={profile} insight={insight} things={things}>
          <p className="text-sm text-muted">{t("inside.spoilers")}</p>
        </Exports>
      </div>
      {sections.length > 1 && (
        <SectionNav
          label={t("inside.sections")}
          sections={sections.map((id) => ({ id: `inside-${id}`, title: titles[id] }))}
        />
      )}
      <Section id="levels" title={t("inside.levels")}>
        {insight.levels.length > 0 ? (
          <Levels profile={profile} levels={insight.levels} />
        ) : (
          <p className="text-sm text-muted">{t("inside.noLevels")}</p>
        )}
      </Section>
      {things && <ThingSections profile={profile} things={things} />}
      {looking &&
        (["enemies", "items"] as const).map((id) => (
          <Section key={id} id={id} title={titles[id]}>
            <Loading />
          </Section>
        ))}
      {shown.graphics && (
        <Section id="graphics" title={t("inside.graphics")}>
          {!!contents?.graphics && <p className="text-sm">{t("inside.graphicsText")}</p>}
          <Disclosure title={t("inside.sprites")} level={3}>
            <GraphicsSheets profile={profile} kind="sprites" label={t("inside.sprites")} />
          </Disclosure>
          <Disclosure title={t("inside.pictures")} level={3}>
            <GraphicsSheets profile={profile} kind="pictures" label={t("inside.pictures")} />
          </Disclosure>
          <Disclosure title={t("inside.showTiles")} level={3}>
            <TileSheets profile={profile} />
          </Disclosure>
          {!!contents?.graphics && <Files names={files.graphics} />}
        </Section>
      )}
      {shown.sound && (
        <Section id="sound" title={titles.sound}>
          {insight.sounds ? (
            <SoundCounts sounds={insight.sounds} />
          ) : (
            <p className="text-sm">{t("inside.soundText")}</p>
          )}
          {insight.sounds && <SoundList profile={profile} sounds={insight.sounds} />}
          <Files names={files.sound} />
        </Section>
      )}
      {shown.texts && (
        <Section id="texts" title={t("inside.texts")}>
          {texts.length > 0 && (
            // Folded away: they may tell how the story ends.
            <Disclosure title={t("inside.gameTexts", { count: texts.length })} level={3}>
              <ul className="grid max-w-prose gap-2 text-sm select-text">
                {texts.map((text) => (
                  <li key={text} className="border-l-2 border-border pl-3 whitespace-pre-line">
                    {text}
                  </li>
                ))}
              </ul>
            </Disclosure>
          )}
          <Files names={files.texts} />
        </Section>
      )}
      {shown.program && (
        <Section id="program" title={t("inside.program")}>
          {knownPatches.length > 0 ? (
            // No number: the two below would seem not to add up to it.
            <p className="text-sm">{t("inside.patched")}</p>
          ) : (
            patches > 0 && <p className="text-sm">{t("inside.patches", { count: patches })}</p>
          )}
          {knownPatches.length > 0 && <Patches known={knownPatches} others={otherPatches} />}
          {files.program.length > 0 && <p className="text-sm">{t("inside.programText")}</p>}
          {tool && <p className="text-sm text-muted">{t("inside.tool", { tool })}</p>}
          <Files names={files.program} />
        </Section>
      )}
    </div>
  );
}

/** What matters most, at a glance. */
function Summary({
  profile,
  insight,
  things,
}: {
  profile: Profile;
  insight: Insight;
  things?: Things;
}) {
  const { t } = useTranslation();
  const definition = useWorlds(profile).data?.definition;
  const world = useActiveWorld(profile);
  const levels = insight.levels.filter((l) => l.kind === "level");
  const fresh = levels.filter((l) => l.change === "new").length;
  const changed = levels.filter((l) => l.change === "changed").length;
  const compared = levels.some((l) => l.change !== null);
  const worldMap = insight.levels.find((l) => l.kind === "worldMap");
  // A game has nothing new to tell of, so it's how much there is of each.
  const counts = [
    [Ghost, "inside.enemyCount", things?.enemies.length],
    [Gem, "inside.itemCount", things?.items.length],
    [Volume2, "inside.soundCount", insight.sounds?.sounds.total],
    [Music, "inside.musicCount", insight.sounds?.music.total],
  ] as const;
  const levelCount =
    levels.length > 0 &&
    (compared
      ? fresh + changed === 0
        ? t("inside.noneNew", { count: levels.length })
        : fresh === levels.length
          ? t("inside.allNew", { count: fresh })
          : changed === levels.length
            ? t("inside.allChanged", { count: changed })
            : t(
                changed === 0
                  ? "inside.someNew"
                  : fresh === 0
                    ? "inside.someChanged"
                    : "inside.newAndChanged",
                { count: levels.length, fresh, changed },
              )
      : t("inside.levelCount", { count: levels.length }));
  // Leftovers and secrets among them, so they don't count as more to play.
  const offMap = levels.filter((l) => l.offMap).length;
  const all: [LucideIcon, string | false][] = [
    [
      MapIcon,
      levelCount && offMap > 0
        ? `${levelCount} (${t("inside.offMapCount", { count: offMap })})`
        : levelCount,
    ],
    [
      Globe,
      (worldMap?.change === "changed" || worldMap?.change === "new") && t("inside.newWorldMap"),
    ],
    [Image, !!insight.newTitle && t("inside.newTitle")],
    [Palette, !!insight.contents?.graphics && t("inside.newGraphics")],
    [Volume2, (!!insight.contents?.sound || !!insight.sounds?.music.own) && t("inside.newSound")],
  ];
  if (profile.modId === null)
    for (const [icon, key, count] of counts) all.push([icon, !!count && t(key, { count })]);
  const facts = all.filter(([, fact]) => !!fact);
  if (facts.length === 0) return null;
  return (
    <Card className="flex flex-wrap items-center gap-x-6 gap-y-2 p-5">
      {profile.levelPack && <Badge>{t("discover.kind.levelpack")}</Badge>}
      <ul className="flex flex-wrap gap-x-6 gap-y-2 text-sm font-semibold">
        {facts.map(([Icon, fact]) => (
          <li key={String(fact)} className="flex items-center gap-2">
            <Icon className="size-4 shrink-0" aria-hidden />
            {fact}
          </li>
        ))}
      </ul>
      {definition && world && (
        // Takes no room where a world has no details.
        <div className="w-full empty:hidden">
          <WorldDetails definition={definition} world={world} />
        </div>
      )}
    </Card>
  );
}

/** One menu for all that can be exported, beside `children`; below, what came of it. */
function Exports({
  profile,
  insight,
  things,
  children,
}: {
  profile: Profile;
  insight: Insight;
  things?: Things;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const { thumbnails } = useThumbnails(profile);
  const levels = useExportLevels(profile, insight.levels);
  const pictures = useExportThings(profile, things);
  const sounds = useExportSounds(profile, insight.sounds ?? undefined);
  const items = [
    // Not where none can be drawn.
    insight.levels.length > 0 && thumbnails ? levels.item : null,
    pictures.item,
    sounds.item,
  ].filter((item) => item !== null);
  const exporting = levels.exporting || pictures.exporting || sounds.exporting;
  const label = t(exporting ? "export.exporting" : "inside.export");
  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-3">
        {children}
        {items.length > 0 && (
          <Menu
            label={label}
            items={items}
            trigger={
              <>
                <FolderOutput className="size-4" aria-hidden />
                {label}
                <ChevronDown className="size-4" aria-hidden />
              </>
            }
          />
        )}
      </div>
      {levels.result}
      {pictures.result}
      {sounds.result}
    </>
  );
}

function Section({ id, title, children }: { id: SectionId; title: string; children: ReactNode }) {
  return (
    <section id={`inside-${id}`} className="grid gap-3">
      {/* Focused after a jump from the keyboard; the app's ring shows where. */}
      <h2
        tabIndex={-1}
        className="w-fit rounded-sm font-pixel text-sm leading-relaxed focus-visible:outline-3 focus-visible:outline-offset-2 focus-visible:outline-focus"
      >
        {title}
      </h2>
      {children}
    </section>
  );
}

function Levels({ profile, levels }: { profile: Profile; levels: LevelInfo[] }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState<number | null>(null);
  // Stays for the next level opened.
  const [view, setView] = useState<LevelView>("normal");
  const title = (l: LevelInfo) => levelTitle(t, l);
  const playing = usePlayLevel(profile, title, () => setOpen(null));
  const { thumbnails, drawing } = useThumbnails(profile);
  // Where all are new or all changed, the summary says so once; like it, this
  // leaves out the scenes.
  const mixed = new Set(levels.flatMap((l) => (l.kind === "level" ? l.change : []))).size > 1;
  // Those of Keen 1-3 have no names: "Level 1" says it, and a scene's number
  // (81, 90) means nothing to players.
  const numbered = levels.some((l) => l.name !== null);
  return (
    <>
      <p className="text-sm text-muted">
        {t(levels.some((l) => l.playable) ? "inside.openOrPlay" : "inside.openLevel")}
      </p>
      {levels.some((l) => l.playable)
        ? playing.blocked
        : levels.some((l) => l.kind === "level") && (
            <p className="text-sm text-muted">{t("inside.notPlayable")}</p>
          )}
      <ul className="grid grid-cols-[repeat(auto-fill,minmax(19rem,1fr))] gap-2">
        {levels.map((l, i) => {
          const kept = l.change === "same";
          const facts = [
            l.name !== null && l.kind === "worldMap" && t("inside.worldMap"),
            (l.name !== null || (l.number > 81 && l.number < 90)) &&
              l.kind === "scene" &&
              !l.playable &&
              t("inside.scene"),
            kept && t("inside.same"),
            l.offMap && t("inside.offMap"),
          ].filter(Boolean);
          const error = playing.error(l.number);
          return (
            <li
              key={l.number}
              className="flex flex-wrap rounded-lg border border-border bg-surface transition hover:border-muted"
            >
              <button
                type="button"
                aria-haspopup="dialog"
                onClick={() => setOpen(i)}
                className="flex min-w-0 flex-1 items-center gap-3 rounded-lg px-3 py-2 text-left transition hover:bg-surface-raised"
              >
                {numbered && (
                  <span
                    className="w-6 shrink-0 text-right font-pixel text-[0.6rem] text-muted"
                    aria-hidden
                  >
                    {l.name !== null && l.number}
                  </span>
                )}
                {thumbnails && (
                  // Holds its place until the picture is there.
                  <span
                    className={`flex h-15 w-24 shrink-0 items-center justify-center overflow-hidden rounded bg-surface-raised ${drawing && !thumbnails.has(l.number) ? "animate-pulse motion-reduce:animate-none" : ""}`}
                  >
                    {thumbnails.has(l.number) && (
                      <img
                        src={thumbnails.get(l.number)}
                        alt=""
                        className="bb-appear max-h-full max-w-full"
                      />
                    )}
                  </span>
                )}
                <span className="grid min-w-0 flex-1">
                  <span className={`text-sm font-semibold ${kept ? "text-muted" : ""}`}>
                    {title(l)}
                  </span>
                  {l.entry && <span className="text-sm text-muted">{l.entry}</span>}
                  {facts.length > 0 && (
                    <span className="text-xs text-muted">{facts.join(" · ")}</span>
                  )}
                  {mixed && (l.change === "new" || l.change === "changed") && (
                    <span className="mt-1 justify-self-start">
                      <Badge>{t(l.change === "new" ? "inside.new" : "inside.changed")}</Badge>
                    </span>
                  )}
                </span>
              </button>
              {l.playable && (
                // Beside the picture: playing it gives nothing away.
                <PlayButton
                  variant="card"
                  aria-haspopup={playing.asks ? "dialog" : undefined}
                  aria-label={t("inside.playLevel", { name: title(l) })}
                  title={t("inside.playThis")}
                  disabled={!playing.canPlay}
                  onClick={() => playing.play(l)}
                  className="mr-2 size-10 shrink-0 self-center px-0! py-0!"
                />
              )}
              {error && <div className="basis-full p-2 pt-0">{error}</div>}
            </li>
          );
        })}
      </ul>
      {open !== null && (
        <LevelMap
          profile={profile}
          levels={levels}
          initial={open}
          title={title}
          view={view}
          onView={setView}
          canPlay={playing.canPlay}
          blocked={playing.blocked}
          onPlay={(l, on) => void playing.play(l, on)}
          dialogs={playing.dialogs}
          onClose={() => setOpen(null)}
        />
      )}
      {open === null && playing.dialogs}
    </>
  );
}

/** The enemies and the items. */
function ThingSections({ profile, things }: { profile: Profile; things: Things }) {
  const { t } = useTranslation();
  const { enemies, items } = things;
  const note = enemies.length > 0 && profile.modId && !things.ownNames && (
    <p className="text-sm text-muted">{t("inside.thingNames")}</p>
  );
  return (
    <>
      {enemies.length > 0 && (
        <Section id="enemies" title={t("inside.enemies")}>
          {note}
          <ThingList things={enemies} />
        </Section>
      )}
      {items.length > 0 && (
        <Section id="items" title={t("inside.items")}>
          <ThingList things={items} />
        </Section>
      )}
    </>
  );
}

/** How many sounds and pieces of music there are, and how many are new. */
function SoundCounts({ sounds: { sounds, music } }: { sounds: Sounds }) {
  const { t } = useTranslation();
  const line = (what: "soundCount" | "musicCount", { total, own }: Count) =>
    [
      t(`inside.${what}`, { count: total }),
      own === null || own === undefined
        ? null
        : own === 0
          ? t("inside.soundsSame")
          : own === total
            ? t("inside.soundsAllOwn")
            : t("inside.soundsOwn", { count: own }),
    ]
      .filter(Boolean)
      .join(", ");
  return (
    <ul className="grid gap-1 text-sm">
      {sounds.total > 0 && <li>{line("soundCount", sounds)}</li>}
      {music.total > 0 && <li>{line("musicCount", music)}</li>}
    </ul>
  );
}

/** What the patches BloogBase knows change, each leading to KeenWiki. */
function Patches({ known, others }: { known: KnownPatch[]; others: number }) {
  const { t, i18n } = useTranslation();
  const german = i18n.language.startsWith("de");
  return (
    <>
      <ul className="grid gap-1 text-sm" aria-label={t("inside.knownPatches")}>
        {known.map(({ name, url }) => (
          <li key={name.en}>
            <button
              type="button"
              onClick={() => openUrl(url)}
              className="inline-flex items-center gap-1.5 text-left underline-offset-2 hover:text-accent hover:underline"
            >
              {german ? name.de : name.en}
              <ExternalLink className="size-3.5 shrink-0 text-muted" aria-hidden />
            </button>
          </li>
        ))}
      </ul>
      {others > 0 && (
        <p className="text-sm text-muted">{t("inside.otherPatches", { count: others })}</p>
      )}
    </>
  );
}

/** File names, for those who know them: last in their section. */
function Files({ names }: { names: string[] }) {
  const { t } = useTranslation();
  if (names.length === 0) return null;
  return (
    <p className="text-xs break-words text-muted select-text">
      {t("inside.files", { names: names.join(", ") })}
    </p>
  );
}
