import { keepPreviousData, queryOptions, useQuery, useQueryClient } from "@tanstack/react-query";
import { ChevronLeft, ChevronRight, type LucideIcon, Maximize } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type LevelDifficulty, type LevelInfo, type Profile } from "../bindings";
import { errorMessage } from "../errors";
import { isPadKey } from "../gamepad/actions";
import { unwrap } from "../ipc";
import { Chip } from "../discover/Filters";
import { DIFFICULTIES } from "../profile/levelChoice";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Loading } from "../ui/Loading";
import { Notice } from "../ui/Notice";
import { PlayButton } from "../ui/PlayButton";
import { Pannable, Picture, type Zoom } from "./LevelPicture";
import { levelTitle } from "./levelTitle";
import { insideKey, useShown } from "./part";
import { LevelThings } from "./Things";
import { useThings } from "./useThings";

const ZOOMS: Zoom[] = ["fit", 1, 2];

/** The difficulty to show a level on; `null` for one with nothing but items. */
export type LevelView = LevelDifficulty | null;

const mapOf = (profile: Profile, variant: string | null, level: number, view: LevelView) => {
  return queryOptions({
    queryKey: [...insideKey("insightMap", profile, variant), level, view],
    queryFn: () => unwrap(commands.insightMap(profile.id, variant, level, view)),
    // Drawn ahead, it isn't drawn again when its turn comes.
    staleTime: 60_000,
    retry: false,
  });
};

/**
 * A level as the game draws it, empty or as it starts, with arrows to the
 * ones before and after. Opens only when asked for: it gives secrets away.
 */
export function LevelMap({
  profile,
  levels,
  initial,
  title,
  view,
  onView,
  onPlay,
  canPlay,
  blocked,
  dialogs,
  onClose,
}: {
  profile: Profile;
  levels: LevelInfo[];
  /** The index of the level to open with. */
  initial: number;
  title: (level: LevelInfo) => string;
  view: LevelView;
  onView: (view: LevelView) => void;
  /** Apart from `view`, which is only about the picture. */
  onPlay: (level: LevelInfo) => void;
  canPlay: boolean;
  /** Why none can start, which the page behind says too. */
  blocked: ReactNode;
  /** What playing asks first, over this one: called off, the level is still there. */
  dialogs: ReactNode;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [zoom, setZoom] = useState<Zoom>("fit");
  const [index, setIndex] = useState(initial);
  const level = levels[index];
  const variant = useShown(profile);
  const map = useQuery({
    ...mapOf(profile, variant, level.number, view),
    // The last level stays, dimmed, until the next is drawn.
    placeholderData: keepPreviousData,
  });
  const drawing = map.isPlaceholderData && map.isFetching && !!map.data;
  // The ones next to it are drawn ahead, so paging doesn't wait for them.
  const client = useQueryClient();
  const settled = !map.isFetching;
  useEffect(() => {
    if (!settled) return;
    for (const near of [levels[index + 1], levels[index - 1]]) {
      if (near) void client.prefetchQuery(mapOf(profile, variant, near.number, view));
    }
  }, [client, profile, variant, levels, index, view, settled]);
  const name = title(level);
  // Its number, or what it is, as the name doesn't say.
  const which = levelTitle(t, { ...level, name: null });
  const zoomName = (z: Zoom) =>
    t(z === "fit" ? "inside.zoomFit" : z === 1 ? "inside.zoomOriginal" : "inside.zoomDouble");
  // Anywhere in the dialog the arrow keys turn to the next level, unless they
  // move the picture or change a choice; Page Up and Page Down always do.
  const turn = (e: KeyboardEvent<HTMLElement>) => {
    const by = { ArrowLeft: -1, ArrowRight: 1, PageUp: -1, PageDown: 1 }[e.key];
    const to = index + (by ?? 0);
    if (!by || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
    const target = e.target as HTMLElement;
    // Not in what playing asks, over this dialog.
    if (target.closest("select") || e.currentTarget.querySelectorAll("[role=dialog]").length > 1)
      return;
    const picture = !!target.closest("[data-picture]");
    // The controller's arrows move between the buttons.
    if (picture ? zoom !== "fit" && e.key.startsWith("Arrow") : isPadKey(e.nativeEvent)) return;
    if (!levels[to]) return;
    e.preventDefault();
    setIndex(to);
  };
  return (
    <div className="select-text" onKeyDown={turn}>
      <Dialog fill closeButton title={name} onClose={onClose}>
        <p className="-mt-3 text-sm text-muted">
          {[level.entry, t("inside.size", { width: level.width, height: level.height })]
            .filter(Boolean)
            .join(" · ")}
        </p>
        <Pannable
          label={t("inside.picture")}
          level={level.number}
          zoom={zoom}
          onZoom={setZoom}
          movable={!!map.data && zoom !== "fit"}
          busy={drawing}
        >
          {map.isError ? (
            <Notice tone="error">{errorMessage(t, map.error)}</Notice>
          ) : map.data ? (
            <Picture src={map.data} zoom={zoom} stale={map.isPlaceholderData} />
          ) : map.isFetching ? (
            <div className="m-auto">
              <Loading />
            </div>
          ) : (
            <p className="m-auto text-sm text-muted">{t("inside.noMap")}</p>
          )}
        </Pannable>
        {/* The focus stays on the arrow, so the new level has to be said. */}
        <p aria-live="polite" className="sr-only">
          {level.name === null ? name : `${name}, ${which}`}
        </p>
        {level.playable && blocked}
        <div className="flex flex-wrap items-center gap-2">
          <Arrow
            label={t("inside.previousLevel")}
            icon={ChevronLeft}
            end={index === 0}
            onClick={() => setIndex(index - 1)}
            shortcut="PageUp"
          />
          {/* As wide for the longer ones, so the arrow beside it stays put. */}
          <span className="min-w-24 text-center text-sm text-muted">{which}</span>
          <Arrow
            label={t("inside.nextLevel")}
            icon={ChevronRight}
            end={index === levels.length - 1}
            onClick={() => setIndex(index + 1)}
            shortcut="PageDown"
          />
          <ViewChoice profile={profile} value={view} onChange={onView} />
          {level.playable && (
            <PlayButton onClick={() => onPlay(level)} disabled={!canPlay}>
              {t("inside.playThis")}
            </PlayButton>
          )}
          <div role="group" aria-label={t("inside.zoom")} className="ml-auto flex flex-wrap gap-2">
            {ZOOMS.map((z) => (
              <Chip key={z} on={z === zoom} onClick={() => setZoom(z)} label={zoomName(z)}>
                {z === "fit" ? <Maximize className="size-4" aria-hidden /> : `${z}×`}
              </Chip>
            ))}
          </div>
        </div>
        <LevelThings profile={profile} level={level.number} view={view} />
        {dialogs}
      </Dialog>
    </div>
  );
}

/**
 * Leads to the level before or after, as `shortcut` does. At the `end` it does nothing but keeps
 * the focus, which a disabled button would lose.
 */
function Arrow({
  label,
  icon: Icon,
  end,
  onClick,
  shortcut,
}: {
  label: string;
  icon: LucideIcon;
  end: boolean;
  onClick: () => void;
  shortcut: "PageUp" | "PageDown";
}) {
  const { t } = useTranslation();
  return (
    <Button
      variant="ghost"
      onClick={end ? undefined : onClick}
      aria-disabled={end}
      aria-label={label}
      aria-keyshortcuts={shortcut}
      title={`${label} (${t(`inside.keys.${shortcut}`)})`}
      className={end ? "cursor-default opacity-50 hover:bg-transparent! hover:text-muted!" : ""}
    >
      <Icon className="size-4" aria-hidden />
    </Button>
  );
}

/**
 * Whether to show Keen, enemies and platforms: in Keen 4-6, which there are
 * depends on the difficulty.
 */
function ViewChoice({
  profile,
  value,
  onChange,
}: {
  profile: Profile;
  value: LevelView;
  onChange: (view: LevelView) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const difficulties = /^keen[456]$/.test(profile.gameId) ? DIFFICULTIES : [];
  // Not where they can't be told or have no known pictures.
  if (!useThings(profile).data?.sprites) return null;
  return (
    <div className="flex items-center gap-2 text-sm">
      <label htmlFor={id} className="text-muted">
        {t("inside.levelView.label")}
      </label>
      <select
        id={id}
        className="rounded-lg border border-border bg-surface-raised px-2 py-1.5 text-sm"
        value={value ?? ""}
        onChange={(e) => onChange((e.target.value || null) as LevelView)}
      >
        <option value="">{t("inside.levelView.empty")}</option>
        {difficulties.length === 0 && (
          <option value="normal">{t("inside.levelView.sprites")}</option>
        )}
        {difficulties.map((d) => (
          <option key={d} value={d}>
            {t(`inside.levelView.${d}`)}
          </option>
        ))}
      </select>
    </div>
  );
}
