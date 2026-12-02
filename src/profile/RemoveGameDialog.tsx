import { useMutation, useQuery } from "@tanstack/react-query";
import { TriangleAlert } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type Profile } from "../bindings";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { useExporting } from "../jobs/queries";
import { useProfiles } from "../library/queries";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Notice } from "../ui/Notice";
import { ExportFirst } from "./ExportFirst";
import { KeepSaves } from "./KeepSaves";
import { LostCaptures } from "./LostCaptures";

/**
 * Asks before uninstalling a game, and whether its mods go too. `onExport`
 * offers to export it first.
 */
export function RemoveGameDialog({
  profile,
  installId,
  modCount,
  version,
  others,
  onClose,
  onRemoved,
  onExport,
}: {
  profile: Profile;
  installId: string;
  /** Mods played on this install. */
  modCount: number;
  /** The version, where the game has several: only this one goes. */
  version?: string;
  /**
   * The game's other versions, where it has several, with their names: its
   * mods move to one of them instead of going too.
   */
  others?: { profiles: Profile[]; labels: Map<string, string> };
  onClose: () => void;
  onRemoved: () => void;
  onExport: () => void;
}) {
  const { t } = useTranslation();
  const [keepSaves, setKeepSaves] = useState(true);
  const [withMods, setWithMods] = useState(false);
  const profiles = useProfiles();
  const modsOnIt = (profiles.data ?? []).filter(
    (p) => p.installId === installId && p.modId !== null,
  );
  // A single one is named; a list of many (Keen 1 has over 150) wouldn't help.
  const name = modsOnIt.length === 1 ? modsOnIt[0].label : "";
  // With its mods, theirs go too.
  const modProfiles = withMods ? modsOnIt : [];
  const exporting = useExporting(profile.id);
  // With other versions, where each mod goes instead, by version.
  const moving = !!others && others.profiles.length > 0 && modCount > 0;
  const moves = useQuery({
    queryKey: ["modsAfterRemoval", installId],
    queryFn: () => unwrap(commands.modsAfterRemoval(installId)),
    enabled: moving,
  });
  const goingTo = new Map<string, number>();
  // Those that fit no other version won't start until this one is back.
  const waiting: string[] = [];
  for (const m of moves.data ?? []) {
    if (m.installId === null)
      waiting.push(modsOnIt.find((p) => p.id === m.profileId)?.label ?? m.profileId);
    else goingTo.set(m.installId, (goingTo.get(m.installId) ?? 0) + 1);
  }
  waiting.sort((a, b) => a.localeCompare(b));
  const versionOn = (id: string) => {
    const p = others?.profiles.find((o) => o.installId === id);
    return p ? (others?.labels.get(p.id) ?? p.label) : id;
  };
  const remove = useMutation({
    mutationFn: () => unwrap(commands.removeGame(installId, keepSaves, withMods)),
    onSuccess: onRemoved,
  });

  return (
    <Dialog
      title={t("profile.removeGameTitle", {
        name: version ? `${profile.label} (${version})` : profile.label,
      })}
      onClose={onClose}
    >
      <p className="text-sm text-muted">{t("profile.removeGameHint")}</p>
      <KeepSaves profile={profile} checked={keepSaves} onChange={setKeepSaves} />
      {/* Nothing to choose: the mods stay, on another version. */}
      {moving && goingTo.size > 0 && (
        <ul className="grid gap-0.5 text-sm text-muted">
          {[...goingTo].map(([to, count]) => (
            <li key={to}>{t("profile.removeGameModsMove", { count, version: versionOn(to) })}</li>
          ))}
        </ul>
      )}
      {moving && waiting.length > 0 && (
        <div className="grid gap-1 text-sm">
          <p className="flex items-start gap-2">
            <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" aria-hidden />
            {t("profile.removeGameModsWait", { count: waiting.length })}
          </p>
          <details className="pl-6">
            <summary className="cursor-pointer text-muted">
              {t("profile.removeGameModsWhich")}
            </summary>
            <ul className="mt-1 max-h-40 overflow-y-auto text-muted select-text">
              {waiting.map((label) => (
                <li key={label}>{label}</li>
              ))}
            </ul>
          </details>
        </div>
      )}
      {modCount > 0 && !moving && (
        <div className="grid gap-1">
          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={withMods}
              onChange={(e) => setWithMods(e.target.checked)}
            />
            {t("profile.removeGameMods", { count: modCount, name })}
          </label>
          {!withMods && (
            <p className="pl-6 text-sm text-muted">
              {t("profile.removeGameModsKept", { count: modCount })}
            </p>
          )}
        </div>
      )}
      <LostCaptures profileIds={[profile.id, ...modProfiles.map((p) => p.id)]} />
      <ExportFirst onExport={onExport} />
      {remove.error && <Notice tone="error">{errorMessage(t, remove.error)}</Notice>}
      <div className="flex justify-end gap-3">
        <Button variant="ghost" onClick={onClose} data-autofocus>
          {t("common.cancel")}
        </Button>
        <Button
          variant="danger"
          onClick={() => remove.mutate()}
          disabled={remove.isPending || exporting}
        >
          {t("profile.removeGame")}
        </Button>
      </div>
    </Dialog>
  );
}
