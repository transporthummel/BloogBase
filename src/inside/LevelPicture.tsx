import {
  type MouseEvent,
  type PointerEvent,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { Loading } from "../ui/Loading";

/** To fit the window, or how many times its original size. */
export type Zoom = "fit" | 1 | 2;
/** The first size clearly larger than a picture shown at `scale`. */
const largerThan = (scale: number) => ([1, 2] as const).find((z) => z > scale * 1.05);

/**
 * Holds a picture that is moved by dragging, scrolling or the arrow keys.
 * As high as the dialog has room for, whatever the level, so the buttons
 * below don't move from one to the next.
 */
export function Pannable({
  label,
  level,
  zoom,
  onZoom,
  movable,
  busy,
  children,
}: {
  label: string;
  level: number;
  zoom: Zoom;
  onZoom: (zoom: Zoom) => void;
  movable: boolean;
  /** Shows that the next picture is on its way, over the last one. */
  busy: boolean;
  children: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  // What is in the middle, as parts of the picture's width and height.
  const middle = useRef({ x: 0.5, y: 0.5 });
  const look = () => {
    const el = box.current;
    if (!el || zoom === "fit") return;
    middle.current = {
      x: (el.scrollLeft + el.clientWidth / 2) / el.scrollWidth,
      y: (el.scrollTop + el.clientHeight / 2) / el.scrollHeight,
    };
  };
  // In another size the same place stays in the middle.
  useLayoutEffect(() => {
    const el = box.current;
    if (!el || zoom === "fit") return;
    const { x, y } = middle.current;
    el.scrollLeft = x * el.scrollWidth - el.clientWidth / 2;
    el.scrollTop = y * el.scrollHeight - el.clientHeight / 2;
  }, [zoom]);
  // Another level starts at its top left.
  const last = useRef(level);
  useLayoutEffect(() => {
    if (!box.current || last.current === level) return;
    last.current = level;
    middle.current = { x: 0.5, y: 0.5 };
    box.current.scrollLeft = 0;
    box.current.scrollTop = 0;
  }, [level]);
  /** A click on the whole level enlarges it there. */
  const enlarge = (e: MouseEvent<HTMLDivElement>) => {
    const img = box.current?.querySelector("img");
    if (!img?.naturalWidth || zoom !== "fit") return;
    const r = img.getBoundingClientRect();
    const scale = Math.min(r.width / img.naturalWidth, r.height / img.naturalHeight);
    const to = largerThan(scale);
    // The picture sits in the middle of its element.
    const x = (e.clientX - r.left - r.width / 2) / (img.naturalWidth * scale) + 0.5;
    const y = (e.clientY - r.top - r.height / 2) / (img.naturalHeight * scale) + 0.5;
    if (!to || x < 0 || x > 1 || y < 0 || y > 1) return;
    middle.current = { x, y };
    onZoom(to);
  };
  const grab = useRef<{ x: number; y: number } | null>(null);
  const drag = (e: PointerEvent<HTMLDivElement>) => {
    if (!grab.current) return;
    e.currentTarget.scrollBy(grab.current.x - e.clientX, grab.current.y - e.clientY);
    grab.current = { x: e.clientX, y: e.clientY };
  };
  const drop = () => (grab.current = null);
  return (
    <div className="relative min-h-60 flex-1">
      <div
        role="group"
        aria-label={label}
        tabIndex={0}
        data-autofocus
        data-picture
        onClick={enlarge}
        onScroll={look}
        ref={box}
        className={`flex size-full overflow-auto overscroll-contain rounded bg-surface-raised ${movable ? "cursor-grab active:cursor-grabbing" : ""}`}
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
      {busy && (
        <div className="bb-late pointer-events-none absolute inset-0 flex items-center justify-center">
          <div className="rounded-lg border border-border bg-surface px-5 shadow-card">
            <Loading />
          </div>
        </div>
      )}
    </div>
  );
}

/** Without a name of its own: the dialog has it already. */
export function Picture({ src, zoom, stale }: { src: string; zoom: Zoom; stale: boolean }) {
  const [width, setWidth] = useState(0);
  const image = useRef<HTMLImageElement>(null);
  // Sharp pixels when enlarged; made smaller, they'd drop out.
  const [enlarged, setEnlarged] = useState(false);
  const [clickable, setClickable] = useState(false);
  const measure = () => {
    const img = image.current;
    if (!img?.naturalWidth) return;
    const { clientWidth: w, clientHeight: h, naturalWidth, naturalHeight } = img;
    const scale = Math.min(w / naturalWidth, h / naturalHeight);
    setEnlarged(scale * window.devicePixelRatio >= 1);
    setClickable(largerThan(scale) !== undefined);
  };
  useEffect(() => {
    measure();
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  }, [zoom]);
  return (
    <img
      ref={image}
      src={src}
      alt=""
      draggable={false}
      onLoad={(e) => {
        setWidth(e.currentTarget.naturalWidth);
        measure();
      }}
      className={`m-auto ${stale ? "opacity-50" : ""} ${
        zoom === "fit"
          ? `size-full object-contain ${enlarged ? "[image-rendering:pixelated]" : ""} ${clickable ? "cursor-zoom-in" : ""}`
          : "max-w-none shrink-0 [image-rendering:pixelated]"
      }`}
      style={zoom === "fit" || !width ? undefined : { width: width * zoom }}
    />
  );
}
