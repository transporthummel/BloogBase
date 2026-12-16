import type { TFunction } from "i18next";
import { Play } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { Game, Profile, WorldStart } from "../bindings";
import { isPrerelease, recommendedVersion } from "../library/gameVersions";
import type { MenuItem } from "../ui/Menu";
import { NewWorldDialog } from "./NewWorldDialog";
import { useVariants, variantName } from "./variants";
import { asksFirst, useWorlds, worldName } from "./worlds";

/** How many other worlds the arrow beside Continue offers. */
const RECENT_WORLDS = 5;

/** The other versions of a game, for the arrow beside its Play. */
export type OtherVersions = {
  profiles: Profile[];
  /** Their names, by profile id (`gameVersionLabels`). */
  labels: Map<string, string>;
  /** All of the game's versions, `profiles` among them, and the game. */
  all: Profile[];
  game: Game | undefined;
  play: (profile: Profile) => void;
};

/** Whether Play starts a level pack's new levels alone: once it's clear which variant plays. */
function startsNewLevels(profile: Profile) {
  return profile.newLevels !== null && (profile.variantCount === 0 || profile.variantChosen);
}

/** What the page's Play button says, for texts that name it. */
export function playLabel(t: TFunction, profile: Profile): string {
  if (startsNewLevels(profile)) return t("newLevels.play");
  if (!profile.worlds) return t("library.play");
  return t(profile.activeWorld !== null ? "worlds.continue" : "worlds.new");
}

/**
 * What Play does for a mod with variants or worlds, or a Keen 1-3 level
 * pack that can start only its new levels, and the other ways to start it
 * for the arrow beside it (§9.6, §9.7); for a game, its other versions.
 * The page's and the library card's. `split` is null where there is
 * nothing to offer beside Play. `short` names Continue without "world",
 * for the narrow library card. Render
 * `dialog` somewhere on the page.
 */
export function usePlayChoices(
  profile: Profile,
  /**
   * With the world to play, for a mod that keeps worlds, or a variant;
   * `onlyNew` for a level pack's new levels alone.
   */
  onPlay: (world: WorldStart | null, variant?: string, onlyNew?: boolean) => void,
  { short = false, versions }: { short?: boolean; versions?: OtherVersions } = {},
) {
  const { t, i18n } = useTranslation();
  const [asking, setAsking] = useState(false);
  const worlds = useWorlds(profile);
  const variants = useVariants(profile);
  // Once chosen, Play starts the variant played; the arrow the others.
  const otherVariants: MenuItem[] = profile.variantChosen
    ? (variants.data?.variants ?? [])
        .filter((v) => !v.active)
        .map((v) => ({
          // Just the name: the arrow is "Other variants", the icon says it plays.
          label: variantName(v.variant, i18n.language),
          icon: <Play className="size-4" />,
          onSelect: () => onPlay(null, v.variant.id),
        }))
    : [];
  // A new world asks for its seed and options first, where the mod has any.
  const asks = !!worlds.data && asksFirst(worlds.data.definition);
  const newWorld = () => {
    if (asks) setAsking(true);
    else onPlay({ type: "new", seed: null, options: {} });
  };
  const newLabel = asks ? t("worlds.newEllipsis") : t("worlds.new");
  // Up to five worlds but the one Continue starts; beside Continue, a new
  // one too. Without a world going on, a new one is the main action.
  const active = profile.activeWorld;
  const recent: MenuItem[] = (worlds.data?.worlds ?? [])
    .filter((w) => !w.active)
    // Favourites first, each group by last start.
    .sort((a, b) => Number(b.favourite) - Number(a.favourite) || b.lastPlayedAt - a.lastPlayedAt)
    .slice(0, RECENT_WORLDS)
    .map((w, i) => ({
      label: worldName(t, w),
      icon: <Play className="size-4" />,
      onSelect: () => onPlay({ type: "continue", id: w.id }),
      separated: active !== null && i === 0,
    }));
  const startItems: MenuItem[] =
    active !== null ? [{ label: t("worlds.newEllipsis"), onSelect: newWorld }, ...recent] : recent;

  // The version's name and, beside it, what it is to the player, as in the
  // Versions tab; demos and betas after a line. One running can't start
  // again.
  const recommended = versions && recommendedVersion(versions.all, versions.game);
  const otherVersions: MenuItem[] = (versions?.profiles ?? []).map((p, i, list) => {
    const marks = [
      p.id === recommended?.id && t("gameVersions.recommended"),
      p.saveCount > 0 && t("library.saveCount", { count: p.saveCount }),
    ].filter(Boolean);
    const pre = isPrerelease(versions?.game, p);
    return {
      label: versions?.labels.get(p.id) ?? p.label,
      icon: <Play className="size-4" />,
      onSelect: () => versions?.play(p),
      disabled: p.running,
      aside: marks.length > 0 && <span className="text-xs text-muted">{marks.join(" · ")}</span>,
      separated: pre && i > 0 && !isPrerelease(versions?.game, list[i - 1]),
    };
  });

  // A level pack's new levels alone: the arrow starts all of them, or
  // another variant.
  const split = startsNewLevels(profile)
    ? {
        kind: "newLevels" as const,
        label: t("newLevels.play"),
        play: () => onPlay(null, undefined, true),
        items: [
          {
            label: t("newLevels.allLevels"),
            icon: <Play className="size-4" />,
            onSelect: () => onPlay(null),
          },
          ...otherVariants.map((v, i) => ({ ...v, separated: i === 0 })),
        ],
      }
    : otherVariants.length > 0
      ? {
          kind: "variants" as const,
          label: t("library.play"),
          play: () => onPlay(null),
          items: otherVariants,
        }
      : profile.worlds && startItems.length > 0
        ? {
            kind: "worlds" as const,
            // Says what it does: the world played last goes on, else a new
            // one begins.
            label:
              active !== null ? t(short ? "worlds.continueShort" : "worlds.continue") : newLabel,
            play: () => (active !== null ? onPlay({ type: "continue", id: active }) : newWorld()),
            items: startItems,
          }
        : otherVersions.length > 0
          ? {
              kind: "gameVersions" as const,
              label: t("library.play"),
              play: () => onPlay(null),
              items: otherVersions,
            }
          : null;

  const dialog = asking && worlds.data && (
    <NewWorldDialog
      definition={worlds.data.definition}
      lastOptions={worlds.data.lastOptions}
      worlds={worlds.data.worlds}
      onClose={() => setAsking(false)}
      onStart={(start) => {
        setAsking(false);
        onPlay(start);
      }}
    />
  );
  return { split, newWorld, newLabel, dialog };
}
