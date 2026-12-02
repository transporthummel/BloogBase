import type { ReactNode } from "react";

/**
 * Small label in the pixel font, e.g. a version or a count. `status` marks
 * the player's own state (installed, update) apart from descriptive labels;
 * `warning` a label to heed, e.g. an abandoned mod.
 */
export function Badge({
  children,
  tone,
  title,
  link = false,
}: {
  children: ReactNode;
  tone?: "status" | "warning";
  /** Says more on hover, e.g. the names behind a count. */
  title?: string;
  /** Inside a link or button: lights up on hover. */
  link?: boolean;
}) {
  return (
    <span
      title={title}
      className={`inline-block rounded border px-1.5 py-1 font-pixel text-[0.55rem] leading-none uppercase ${
        tone === "status"
          ? "border-accent/50 bg-accent/10 text-accent"
          : tone === "warning"
            ? "border-warning/50 bg-warning/10 text-warning"
            : "border-border bg-surface-raised text-muted shadow-key"
      } ${link ? "transition-colors hover:border-muted hover:text-ink" : ""}`}
    >
      {children}
    </span>
  );
}
