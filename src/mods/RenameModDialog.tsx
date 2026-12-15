import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type Mod } from "../bindings";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { modsKey, profilesKey } from "../library/queries";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Notice } from "../ui/Notice";

/** Gives a mod that isn't from the index another name. */
export function RenameModDialog({ mod, onClose }: { mod: Mod; onClose: () => void }) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [name, setName] = useState(mod.name);
  const rename = useMutation({
    mutationFn: () => unwrap(commands.renameMod(mod.id, name.trim())),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: modsKey });
      queryClient.invalidateQueries({ queryKey: profilesKey });
      onClose();
    },
  });
  const ready = name.trim() !== "" && !rename.isPending;

  return (
    <Dialog title={t("mods.renameTitle")} onClose={onClose}>
      <form
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (ready) rename.mutate();
        }}
      >
        <input
          className="rounded-lg border border-border bg-surface-raised px-3 py-2 text-sm"
          autoComplete="off"
          value={name}
          aria-label={t("mods.name")}
          onChange={(e) => setName(e.target.value)}
          onFocus={(e) => e.target.select()}
          data-autofocus
        />
        {rename.error && <Notice tone="error">{errorMessage(t, rename.error)}</Notice>}
        <div className="flex justify-end gap-3">
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button type="submit" disabled={!ready}>
            {t("common.save")}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
