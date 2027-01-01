import { ChevronRight } from "lucide-react";
import { useId, useState, type ReactNode } from "react";

/**
 * A section that folds away under its heading: the heading holds the button
 * (WAI-ARIA disclosure), so it still counts as a heading for screen readers.
 */
export function Disclosure({
  title,
  defaultOpen = false,
  level = 2,
  children,
}: {
  title: string;
  defaultOpen?: boolean;
  /** 3 for one inside a section with a heading of its own. */
  level?: 2 | 3;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(defaultOpen);
  const panel = useId();
  const Heading = level === 3 ? "h3" : "h2";
  return (
    <section className="grid gap-2">
      {/* Not bigger than the heading of the section it is in. */}
      <Heading className={`font-semibold ${level === 3 ? "text-sm" : ""}`}>
        <button
          type="button"
          aria-expanded={open}
          aria-controls={panel}
          onClick={() => setOpen(!open)}
          className="-mx-1 flex items-center gap-2 rounded-lg px-1 text-left hover:text-ink"
        >
          <ChevronRight
            className={`size-4 shrink-0 text-muted transition-transform motion-reduce:transition-none ${
              open ? "rotate-90" : ""
            }`}
            aria-hidden
          />
          {title}
        </button>
      </Heading>
      {open && (
        <div id={panel} className="grid gap-2">
          {children}
        </div>
      )}
    </section>
  );
}
