import { useQuery } from "@tanstack/react-query";
import { Link, useParams, useRouter } from "@tanstack/react-router";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ArrowLeft, ExternalLink } from "lucide-react";
import { type ReactNode, useLayoutEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  type Count,
  commands,
  type Insight,
  type KnownPatch,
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
import { useActiveWorld, worldName } from "../profile/worlds";
import { useBackPath } from "../shell/navSection";
import { Button } from "../ui/Button";
import { Disclosure } from "../ui/Disclosure";
import { Loading } from "../ui/Loading";
import { Notice } from "../ui/Notice";
import { PageHeader } from "../ui/PageHeader";
import { SectionNav } from "../ui/SectionNav";
import { Tabs } from "../ui/Tabs";
import { Exports } from "./Exports";
import { GraphicsSheets } from "./GraphicsSheets";
import { Levels } from "./Levels";
import { PartShown } from "./part";
import { SoundList } from "./SoundList";
import { Summary } from "./Summary";
import { ThingList } from "./Things";
import { TileSheets } from "./TileSheets";
import { useThings } from "./useThings";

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
