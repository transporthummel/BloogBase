import { useTranslation } from "react-i18next";
import type { Install } from "../bindings";
import { shortGameTitle, useGames } from "../catalog";

/** The copy of its game a mod goes on, to pick when more than one fits. */
export function PlayOn({
  installs,
  value,
  onChange,
  disabled,
}: {
  installs: Install[];
  value: string | undefined;
  onChange: (installId: string) => void;
  disabled?: boolean;
}) {
  const { t } = useTranslation();
  const games = useGames();
  if (installs.length < 2) return null;
  const versionLabel = (i: Install) =>
    games.data?.find((g) => g.id === i.gameId)?.versions.find((v) => v.id === i.versionId)?.label ??
    t("library.unknownVersion");
  return (
    <label className="grid gap-1 text-sm">
      <span className="font-medium">{t("mods.playOn")}</span>
      <select
        className="rounded-lg border border-border bg-surface-raised px-3 py-2"
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
      >
        {installs.map((i) => (
          <option key={i.id} value={i.id}>
            {shortGameTitle(games.data, i.gameId)} ({versionLabel(i)})
          </option>
        ))}
      </select>
    </label>
  );
}
