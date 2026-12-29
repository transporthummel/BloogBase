import { useId } from "react";
import { useTranslation } from "react-i18next";
import { choiceClass } from "./levelChoice";

/** Who plays a level started on its own, in a mod with several characters. */
export function CharacterChoice({
  characters,
  value,
  onChange,
}: {
  /** Those who can play it, by name. */
  characters: string[];
  value: string;
  onChange: (character: string) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  if (characters.length === 1) {
    return <p className="text-sm">{t("newLevels.onlyCharacter", { name: value })}</p>;
  }
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
      <span id={id} className="text-sm font-semibold">
        {t("newLevels.character")}
      </span>
      <div role="radiogroup" aria-labelledby={id} className="flex flex-1 gap-2">
        {characters.map((c) => (
          <label
            key={c}
            className={`${choiceClass(c === value)} flex-1 justify-center px-3 py-1.5`}
          >
            <input
              type="radio"
              name="character"
              className="sr-only"
              checked={c === value}
              onChange={() => onChange(c)}
            />
            <span className="text-sm font-semibold">{c}</span>
          </label>
        ))}
      </div>
    </div>
  );
}
