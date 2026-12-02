import { useMutation } from "@tanstack/react-query";
import { Puzzle } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type Profile } from "../bindings";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { useExporting } from "../jobs/queries";
import { useMods } from "../library/queries";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Notice } from "../ui/Notice";
import { ExportFirst } from "../profile/ExportFirst";
import { KeepSaves } from "../profile/KeepSaves";
import { LostCaptures } from "../profile/LostCaptures";

/**
 * Asks before removing a mod; saves and backups are kept unless unticked.
 * `onExport` offers to export it first.
 */
export function RemoveModDialog({
  profile,
  onClose,
  onRemoved,
  onExport,
}: {
  profile: Profile & { modId: string };
  onClose: () => void;
  onRemoved: () => void;
  onExport: () => void;
}) {
  const { t } = useTranslation();
  const [keepSaves, setKeepSaves] = useState(true);
  const mods = useMods();
  // Mods played over this one go with it.
  const extensions = (mods.data ?? []).filter((m) => m.extends === profile.modId);
  const exporting = useExporting(profile.id);
  const remove = useMutation({
    mutationFn: () => unwrap(commands.deleteMod(profile.modId, keepSaves)),
    onSuccess: onRemoved,
  });

  return (
    <Dialog title={t("mods.removeTitle", { name: profile.label })} onClose={onClose}>
      <p className="text-sm text-muted">
        {t("mods.removeHint", {
          // Without its game, there is no game to stay.
          context: profile.missingGame === null ? undefined : "noGame",
        })}
      </p>
      {extensions.length > 0 && (
        <p className="flex items-start gap-2 text-sm text-muted">
          <Puzzle className="mt-0.5 size-4 shrink-0 text-accent" aria-hidden />
          <span>
            {t("mods.removeExtensions", { names: extensions.map((m) => m.name).join(", ") })}
          </span>
        </p>
      )}
      <KeepSaves profile={profile} checked={keepSaves} onChange={setKeepSaves} />
      <LostCaptures profileIds={[profile.id, ...extensions.map((m) => m.profileId)]} />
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
          {t("mods.remove")}
        </Button>
      </div>
    </Dialog>
  );
}
