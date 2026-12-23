import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { LevelDifficulty } from "../bindings";
import { choiceClass, DIFFICULTIES } from "./levelChoice";

/** How hard to play a Keen 4-6 level started on its own. */
export function DifficultyChoice({
  value,
  onChange,
  autoFocus = false,
}: {
  value: LevelDifficulty;
  onChange: (difficulty: LevelDifficulty) => void;
  /** The dialog has nothing else to choose. */
  autoFocus?: boolean;
}) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
      <span id={id} className="text-sm font-semibold">
        {t("newLevels.difficulty")}
      </span>
      <div role="radiogroup" aria-labelledby={id} className="grid flex-1 grid-cols-3 gap-2">
        {DIFFICULTIES.map((d) => (
          <label key={d} className={`${choiceClass(d === value)} justify-center px-3 py-1.5`}>
            <input
              type="radio"
              name="difficulty"
              className="sr-only"
              checked={d === value}
              onChange={() => onChange(d)}
              data-autofocus={(autoFocus && d === value) || undefined}
            />
            <span className="text-sm font-semibold">{t(`newLevels.difficulties.${d}`)}</span>
          </label>
        ))}
      </div>
    </div>
  );
}
