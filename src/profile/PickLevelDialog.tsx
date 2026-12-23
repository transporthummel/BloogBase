import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { LevelDifficulty, LevelStart, NewLevels } from "../bindings";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { DifficultyChoice } from "./DifficultyChoice";
import { choiceClass, DIFFICULTIES } from "./levelChoice";
import { StartButton } from "./StartButton";

/**
 * Which of a Keen 4-6 level pack's new levels to play, and how hard: the
 * level starts on its own and the game ends after it. Comes on every start,
 * with the last choice picked, at first the first level and Normal.
 */
export function PickLevelDialog({
  newLevels,
  last,
  more,
  hasSaves,
  onPlay,
  onClose,
}: {
  newLevels: NewLevels;
  /** What was picked the last time. */
  last?: LevelStart;
  /** Another dialog comes before the start. */
  more: boolean;
  /** Says how to go on with a save, which a level on its own doesn't. */
  hasSaves: boolean;
  onPlay: (start: LevelStart) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [level, setLevel] = useState(
    // An update of the pack may have dropped it.
    last && newLevels.levels.includes(last.level) ? last.level : newLevels.levels[0],
  );
  const [difficulty, setDifficulty] = useState<LevelDifficulty>(
    last?.difficulty && DIFFICULTIES.includes(last.difficulty) ? last.difficulty : "normal",
  );
  const names = newLevels.names ?? [];
  const hidden = newLevels.hidden ?? [];
  return (
    <Dialog
      title={t("newLevels.pickTitle")}
      onClose={onClose}
      footer={
        <div className="flex justify-end gap-3">
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <StartButton more={more} onClick={() => onPlay({ level, difficulty })} />
        </div>
      }
    >
      <div
        className="grid gap-4"
        // Enter on a choice starts, as in a form. Not the Enter still held
        // down from opening the dialog.
        onKeyDown={(e) => {
          if (e.key !== "Enter" || e.repeat) return;
          e.preventDefault();
          onPlay({ level, difficulty });
        }}
      >
        <p className="text-sm text-muted">
          {t("newLevels.pickIntro", { count: newLevels.levels.length })}
          {hasSaves && (
            <>
              {" "}
              {t("newLevels.pickSaves", {
                all: t("newLevels.allLevels"),
                button: t("newLevels.play"),
              })}
            </>
          )}
        </p>
        <div role="radiogroup" aria-label={t("newLevels.pickLevel")} className="grid gap-1.5">
          {newLevels.levels.map((n, i) => (
            <label key={n} className={`${choiceClass(n === level)} gap-3 px-3 py-1.5`}>
              <input
                type="radio"
                name="level"
                className="sr-only"
                checked={n === level}
                onChange={() => setLevel(n)}
                data-autofocus={n === level || undefined}
              />
              <span className="min-w-0 flex-1 truncate text-sm font-semibold">
                {names[i] || t("newLevels.level", { level: n })}
              </span>
              {(names[i] || hidden.includes(n)) && (
                <span className="text-xs text-muted">
                  {[
                    names[i] && t("newLevels.level", { level: n }),
                    // Playable only from here.
                    hidden.includes(n) && t("newLevels.hidden"),
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              )}
            </label>
          ))}
        </div>
        {/* Its label beside it: with eight levels, it all fits an 800x600 window. */}
        <DifficultyChoice value={difficulty} onChange={setDifficulty} />
      </div>
    </Dialog>
  );
}
