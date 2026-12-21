import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { type PointerEvent, type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type LevelInfo, type Profile } from "../bindings";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Loading } from "../ui/Loading";
import { Notice } from "../ui/Notice";
import { LevelThings } from "./Things";

const ZOOMS = ["fit", 1, 2] as const;
type Zoom = (typeof ZOOMS)[number];

/**
 * A level as the game draws it, without enemies, with arrows to the ones
 * before and after. Opens only when asked for: it gives secrets away.
 */
export function LevelMap({
  profile,
  levels,
  initial,
  title,
  onClose,
}: {
  profile: Profile;
  levels: LevelInfo[];
  /** The index of the level to open with. */
  initial: number;
  title: (level: LevelInfo) => string;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [zoom, setZoom] = useState<Zoom>("fit");
  const [index, setIndex] = useState(initial);
  const level = levels[index];
  const variant = profile.activeVariant?.id ?? null;
  const map = useQuery({
    queryKey: ["insightMap", profile.id, profile.installId, variant, level.number],
    queryFn: () => unwrap(commands.insightMap(profile.id, variant, level.number)),
    // The last level stays, dimmed, until the next is drawn.
    placeholderData: keepPreviousData,
    retry: false,
  });
  const name = title(level);
  return (
    <div className="select-text">
      <Dialog wide closeButton title={name} onClose={onClose}>
        {levels.some((l) => l.entry) && (
          // Holds its place in levels without one, so the arrows stay put.
          <p className="min-h-5 text-sm text-muted">{level.entry}</p>
        )}
        <Pannable label={name} level={level.number} movable={!!map.data && zoom !== "fit"}>
          {map.isError ? (
            <Notice tone="error">{errorMessage(t, map.error)}</Notice>
          ) : map.data ? (
            <Picture src={map.data} label={name} zoom={zoom} stale={map.isPlaceholderData} />
          ) : map.isFetching ? (
            <div className="m-auto">
              <Loading />
            </div>
          ) : (
            <p className="m-auto text-sm text-muted">{t("inside.noMap")}</p>
          )}
        </Pannable>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="ghost"
            onClick={() => setIndex(index - 1)}
            disabled={index === 0}
            aria-label={t("inside.previousLevel")}
            title={t("inside.previousLevel")}
          >
            <ChevronLeft className="size-4" aria-hidden />
          </Button>
          <span className="text-sm text-muted">
            {t("screenshots.position", { n: index + 1, count: levels.length })}
          </span>
          <Button
            variant="ghost"
            onClick={() => setIndex(index + 1)}
            disabled={index === levels.length - 1}
            aria-label={t("inside.nextLevel")}
            title={t("inside.nextLevel")}
          >
            <ChevronRight className="size-4" aria-hidden />
          </Button>
          <div role="group" aria-label={t("inside.zoom")} className="ml-auto flex flex-wrap gap-2">
            {ZOOMS.map((z) => (
              <Button
                key={z}
                variant={z === zoom ? "secondary" : "ghost"}
                aria-pressed={z === zoom}
                onClick={() => setZoom(z)}
              >
                {t(
                  z === "fit"
                    ? "inside.zoomFit"
                    : z === 1
                      ? "inside.zoomOriginal"
                      : "inside.zoomDouble",
                )}
              </Button>
            ))}
          </div>
        </div>
        <LevelThings profile={profile} level={level.number} />
      </Dialog>
    </div>
  );
}

/**
 * Holds a picture that is moved by dragging, scrolling or the arrow keys.
 * Always as high, so the buttons below don't move from level to level.
 */
function Pannable({
  label,
  level,
  movable,
  children,
}: {
  label: string;
  level: number;
  movable: boolean;
  children: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  // Another level starts at its top left.
  useLayoutEffect(() => {
    if (!box.current) return;
    box.current.scrollLeft = 0;
    box.current.scrollTop = 0;
  }, [level]);
  const grab = useRef<{ x: number; y: number } | null>(null);
  const drag = (e: PointerEvent<HTMLDivElement>) => {
    if (!grab.current) return;
    e.currentTarget.scrollBy(grab.current.x - e.clientX, grab.current.y - e.clientY);
    grab.current = { x: e.clientX, y: e.clientY };
  };
  const drop = () => (grab.current = null);
  return (
    <div
      role="group"
      aria-label={label}
      tabIndex={0}
      data-autofocus
      ref={box}
      className={`flex h-[60vh] overflow-auto overscroll-contain rounded bg-surface-raised ${movable ? "cursor-grab active:cursor-grabbing" : ""}`}
      onPointerDown={(e) => {
        // Touch scrolls by itself.
        if (!movable || e.button !== 0 || e.pointerType === "touch") return;
        e.currentTarget.setPointerCapture?.(e.pointerId);
        grab.current = { x: e.clientX, y: e.clientY };
      }}
      onPointerMove={drag}
      onPointerUp={drop}
      onPointerCancel={drop}
    >
      {children}
    </div>
  );
}

function Picture({
  src,
  label,
  zoom,
  stale,
}: {
  src: string;
  label: string;
  zoom: Zoom;
  stale: boolean;
}) {
  const [width, setWidth] = useState(0);
  return (
    <img
      src={src}
      alt={label}
      draggable={false}
      onLoad={(e) => setWidth(e.currentTarget.naturalWidth)}
      className={`m-auto ${stale ? "opacity-50" : ""} ${
        zoom === "fit"
          ? "max-h-full max-w-full object-contain"
          : "max-w-none shrink-0 [image-rendering:pixelated]"
      }`}
      style={zoom === "fit" || !width ? undefined : { width: width * zoom }}
    />
  );
}
