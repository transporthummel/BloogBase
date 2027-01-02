import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { LevelInfo, Profile } from "../bindings";
import { Badge } from "../ui/Badge";
import { PlayButton } from "../ui/PlayButton";
import { LevelMap, type LevelView } from "./LevelMap";
import { levelTitle } from "./levelTitle";
import { usePlayLevel } from "./playLevel";
import { useThumbnails } from "./useThumbnails";

/** The levels, each with a small picture; one picked opens large. */
export function Levels({ profile, levels }: { profile: Profile; levels: LevelInfo[] }) {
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
        {levels.map((l, i) => (
          <LevelRow
            key={l.number}
            level={l}
            numbered={numbered}
            badge={mixed}
            thumbnails={thumbnails}
            drawing={drawing}
            playing={playing}
            onOpen={() => setOpen(i)}
          />
        ))}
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
          onPlay={(l) => void playing.play(l)}
          dialogs={playing.dialogs}
          onClose={() => setOpen(null)}
        />
      )}
      {open === null && playing.dialogs}
    </>
  );
}

function LevelRow({
  level,
  numbered,
  badge,
  thumbnails,
  drawing,
  playing,
  onOpen,
}: {
  level: LevelInfo;
  /** Whether there is a column for the numbers. */
  numbered: boolean;
  /** Whether to mark it where it's new or changed. */
  badge: boolean;
  thumbnails: ReturnType<typeof useThumbnails>["thumbnails"];
  drawing: boolean;
  playing: ReturnType<typeof usePlayLevel>;
  onOpen: () => void;
}) {
  const { t } = useTranslation();
  const name = levelTitle(t, level);
  const kept = level.change === "same";
  const facts = [
    level.name !== null && level.kind === "worldMap" && t("inside.worldMap"),
    (level.name !== null || (level.number > 81 && level.number < 90)) &&
      level.kind === "scene" &&
      !level.playable &&
      t("inside.scene"),
    kept && t("inside.same"),
    level.offMap && t("inside.offMap"),
  ].filter(Boolean);
  const error = playing.error(level.number);
  return (
    <li className="flex flex-wrap rounded-lg border border-border bg-surface transition hover:border-muted">
      <button
        type="button"
        aria-haspopup="dialog"
        onClick={onOpen}
        className="flex min-w-0 flex-1 items-center gap-3 rounded-lg px-3 py-2 text-left transition hover:bg-surface-raised"
      >
        {numbered && (
          <span className="w-6 shrink-0 text-right font-pixel text-[0.6rem] text-muted" aria-hidden>
            {level.name !== null && level.number}
          </span>
        )}
        {thumbnails && (
          // Holds its place until the picture is there.
          <span
            className={`flex h-15 w-24 shrink-0 items-center justify-center overflow-hidden rounded bg-surface-raised ${drawing && !thumbnails.has(level.number) ? "animate-pulse motion-reduce:animate-none" : ""}`}
          >
            {thumbnails.has(level.number) && (
              <img
                src={thumbnails.get(level.number)}
                alt=""
                className="bb-appear max-h-full max-w-full"
              />
            )}
          </span>
        )}
        <span className="grid min-w-0 flex-1">
          <span className={`text-sm font-semibold ${kept ? "text-muted" : ""}`}>{name}</span>
          {level.entry && <span className="text-sm text-muted">{level.entry}</span>}
          {facts.length > 0 && <span className="text-xs text-muted">{facts.join(" · ")}</span>}
          {badge && (level.change === "new" || level.change === "changed") && (
            <span className="mt-1 justify-self-start">
              <Badge>{t(level.change === "new" ? "inside.new" : "inside.changed")}</Badge>
            </span>
          )}
        </span>
      </button>
      {level.playable && (
        // Beside the picture: playing it gives nothing away.
        <PlayButton
          variant="card"
          aria-haspopup={playing.asks ? "dialog" : undefined}
          aria-label={t("inside.playLevel", { name })}
          title={t("inside.playThis")}
          disabled={!playing.canPlay}
          onClick={() => playing.play(level)}
          className="mr-2 size-10 shrink-0 self-center px-0! py-0!"
        />
      )}
      {error && <div className="basis-full p-2 pt-0">{error}</div>}
    </li>
  );
}
