import type { LevelDifficulty } from "../bindings";

export const DIFFICULTIES: LevelDifficulty[] = ["easy", "normal", "hard"];

/**
 * A choice in a dialog: green when picked, as the variant picker's; its
 * radio is hidden, so the choice shows the keyboard's focus.
 */
export function choiceClass(checked: boolean) {
  return `flex cursor-pointer items-center rounded-lg border transition-colors has-[:focus-visible]:outline-3 has-[:focus-visible]:outline-offset-2 has-[:focus-visible]:outline-(--bb-focus) ${
    checked
      ? "border-accent bg-accent/10"
      : "border-border bg-surface-raised hover:border-accent/50"
  }`;
}
