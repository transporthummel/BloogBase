import { useQuery } from "@tanstack/react-query";
import { type PointerEvent, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type LevelInfo, type Profile } from "../bindings";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Loading } from "../ui/Loading";
import { Notice } from "../ui/Notice";

const ZOOMS = ["fit", 1, 2] as const;
type Zoom = (typeof ZOOMS)[number];

/** A level as the game draws it, without enemies. Opens only when asked for: it gives secrets away. */
export function LevelMap({
  profile,
  level,
  title,
  onClose,
}: {
  profile: Profile;
  level: LevelInfo;
  title: string;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [zoom, setZoom] = useState<Zoom>("fit");
  const variant = profile.activeVariant?.id ?? null;
  const map = useQuery({
    queryKey: ["insightMap", profile.id, profile.installId, variant, level.number],
    queryFn: () => unwrap(commands.insightMap(profile.id, variant, level.number)),
    retry: false,
  });
  return (
    <div className="select-text">
      <Dialog wide closeButton title={title} onClose={onClose}>
        {level.entry && <p className="text-sm text-muted">{level.entry}</p>}
        {map.isError ? (
          <Notice tone="error">{errorMessage(t, map.error)}</Notice>
        ) : map.isPending ? (
          <Loading />
        ) : map.data === null ? (
          <p className="text-sm text-muted">{t("inside.noMap")}</p>
        ) : (
          <>
            <Pannable label={title} src={map.data} zoom={zoom} />
            <div role="group" aria-label={t("inside.zoom")} className="flex gap-2">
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
          </>
        )}
      </Dialog>
    </div>
  );
}

/** A picture that is moved by dragging, scrolling or the arrow keys. */
function Pannable({ label, src, zoom }: { label: string; src: string; zoom: Zoom }) {
  const [size, setSize] = useState({ width: 0, height: 0 });
  const box = useRef<HTMLDivElement>(null);
  // It comes after the dialog has opened; the arrow keys and the
  // controller's stick then move it right away.
  useEffect(() => box.current?.focus({ preventScroll: true }), []);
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
      ref={box}
      className={`max-h-[65vh] overflow-auto overscroll-contain rounded bg-black ${zoom === "fit" ? "" : "cursor-grab active:cursor-grabbing"}`}
      onPointerDown={(e) => {
        // Touch scrolls by itself.
        if (e.button !== 0 || e.pointerType === "touch") return;
        e.currentTarget.setPointerCapture?.(e.pointerId);
        grab.current = { x: e.clientX, y: e.clientY };
      }}
      onPointerMove={drag}
      onPointerUp={drop}
      onPointerCancel={drop}
    >
      <img
        src={src}
        alt={label}
        draggable={false}
        onLoad={(e) =>
          setSize({ width: e.currentTarget.naturalWidth, height: e.currentTarget.naturalHeight })
        }
        className={
          zoom === "fit"
            ? "mx-auto max-h-[65vh] max-w-full object-contain"
            : "mx-auto max-w-none [image-rendering:pixelated]"
        }
        style={zoom === "fit" || !size.width ? undefined : { width: size.width * zoom }}
      />
    </div>
  );
}
