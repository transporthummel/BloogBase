import { useTranslation } from "react-i18next";
import type { World, Worlds } from "../bindings";
import { optionsSummary } from "./worlds";

/**
 * "Seed: 666 · Starting ammo: 15": what a world was made with, below its
 * name. Named after its seed, the name says that already.
 */
export function WorldDetails({ definition, world }: { definition: Worlds; world: World }) {
  const { t, i18n } = useTranslation();
  const options = optionsSummary(definition, world, i18n.language);
  const seed = world.name ? world.seed : null;
  if (seed === null && options.length === 0) return null;
  return (
    <p className="text-xs text-muted">
      {seed !== null && (
        <>
          {t("worlds.seed")}: <span className="select-text">{seed}</span>
        </>
      )}
      {seed !== null && options.length > 0 && " · "}
      {options.join(" · ")}
    </p>
  );
}
