import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ExportSummary, type ImportOptions } from "../bindings";
import { useGames } from "../catalog";
import { freeFit } from "../discover/fit";
import { useFreeGames } from "../discover/queries";
import { errorMessage } from "../errors";
import { formatDate } from "../format";
import { unwrap } from "../ipc";
import { useBeforeInstall } from "../mods/beforeInstall";
import { PlayOn } from "../mods/PlayOn";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Notice } from "../ui/Notice";
import { installsKey, modsKey, profilesKey, useInstalls } from "./queries";

/**
 * A folder or ZIP BloogBase exported a game or mod to, added again: what it holds,
 * what to bring along, and the import, which ends on its page.
 */
export function ImportExport({
  path,
  summary: s,
  onCancel,
  onDone,
}: {
  path: string;
  summary: ExportSummary;
  onCancel: () => void;
  onDone: () => void;
}) {
  const { t, i18n } = useTranslation();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  // A game's export brings the game whenever the library has no copy.
  const pickGame = s.kind === "mod" && s.gameToImport;
  const [options, setOptions] = useState<ImportOptions>({
    withGame: s.gameToImport,
    captures: s.captures > 0,
    backups: s.backups > 0,
  });
  // A mod waiting for its game gets a free one along, as when installed,
  // unless the export brought the game, if not all of it: the folder plays
  // as it is, so it only says the mod waits.
  const games = useGames();
  const game = games.data?.find((g) => g.id === s.gameId);
  const freeGames = useFreeGames();
  const free =
    s.kind === "mod" && s.missingGame && !s.gameFiles
      ? freeFit(s.requires, game, freeGames.data ?? [])
      : undefined;
  // As when installing: on the copy it fits best, or the one picked; one
  // in the library already stays on its own.
  const installs = useInstalls();
  const candidates =
    s.existing === null
      ? s.copies.flatMap((id) => installs.data?.filter((i) => i.id === id) ?? [])
      : [];
  const [picked, setPicked] = useState<string | null>(null);
  const target = candidates.find((i) => i.id === picked) ?? candidates[0];
  const before = useBeforeInstall(game, s.gameId);
  const run = useMutation({
    mutationFn: async () => {
      const { installId } = await before.run({ free, installId: target?.id ?? null });
      return unwrap(commands.importExport(path, { ...options, installId }));
    },
    onSuccess: ({ profileId }) => {
      queryClient.invalidateQueries({ queryKey: profilesKey });
      queryClient.invalidateQueries({ queryKey: installsKey });
      queryClient.invalidateQueries({ queryKey: modsKey });
      onDone();
      navigate({ to: "/profiles/$profileId", params: { profileId } });
    },
  });
  const context = s.kind === "game" ? "game" : "mod";
  const set = (key: keyof ImportOptions) => (on: boolean) => setOptions({ ...options, [key]: on });
  const lines = [
    t("export.saves", { count: s.saves }),
    s.variants > 0 && t("export.variants", { count: s.variants }),
    s.worlds > 0 && t("export.worlds", { count: s.worlds }),
  ].filter((l): l is string => !!l);

  return (
    <div className="grid gap-3">
      <p className="text-sm text-muted">
        {t("import.intro", {
          name: s.name,
          version: s.appVersion,
          date: formatDate(i18n.language, s.exportedAt),
        })}
      </p>
      <ul className="grid list-disc gap-0.5 pl-5 text-sm">
        {lines.map((l) => (
          <li key={l}>{l}</li>
        ))}
      </ul>
      {(pickGame || s.captures > 0 || s.backups > 0) && (
        <fieldset className="grid gap-2" disabled={run.isPending}>
          {pickGame && (
            <Check checked={options.withGame} onChange={set("withGame")}>
              {t("import.withGame")}
            </Check>
          )}
          {s.captures > 0 && (
            <Check checked={options.captures} onChange={set("captures")}>
              {t("import.captures", { count: s.captures })}
            </Check>
          )}
          {s.backups > 0 && (
            <Check checked={options.backups} onChange={set("backups")}>
              {t("import.backups", { count: s.backups })}
            </Check>
          )}
        </fieldset>
      )}
      <PlayOn
        installs={candidates}
        value={target?.id}
        onChange={setPicked}
        disabled={run.isPending}
      />
      {s.existing !== null && <Notice>{t("import.existing", { name: s.name, context })}</Notice>}
      {s.changed > 0 && (
        <p className="text-sm text-muted">{t("import.changed", { count: s.changed, context })}</p>
      )}
      {s.missingGame &&
        (s.kind === "game" ? (
          <Notice tone="error">{t("import.missingGame", { name: s.name, context })}</Notice>
        ) : free ? (
          <p className="text-sm text-muted">
            {t("discover.withShareware", { game: before.freeLabel(free.versionId) })}
          </p>
        ) : (
          <p className="text-sm text-muted">{t("import.missingGame")}</p>
        ))}
      {s.missingBaseMod !== null && (
        <Notice tone="error">{t("import.missingBaseMod", { name: s.missingBaseMod })}</Notice>
      )}
      {run.isPending && before.progress}
      {run.error && <Notice tone="error">{errorMessage(t, run.error)}</Notice>}
      <div className="flex justify-end gap-3">
        <Button variant="ghost" onClick={onCancel} disabled={run.isPending}>
          {t("common.cancel")}
        </Button>
        <Button
          onClick={() => run.mutate()}
          disabled={
            run.isPending || s.missingBaseMod !== null || (s.kind === "game" && s.missingGame)
          }
          data-autofocus
        >
          {run.isPending ? t("import.importing") : t("import.import")}
        </Button>
      </div>
    </div>
  );
}

/** [`ImportExport`] on its own, for a folder or ZIP dropped on the window. */
export function ImportExportDialog(props: {
  path: string;
  summary: ExportSummary;
  onCancel: () => void;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Dialog title={t("import.title", { name: props.summary.name })} onClose={props.onCancel}>
      <ImportExport {...props} />
    </Dialog>
  );
}

function Check({
  checked,
  onChange,
  children,
}: {
  checked: boolean;
  onChange: (on: boolean) => void;
  children: string;
}) {
  return (
    <label className="flex items-center gap-2 text-sm">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      {children}
    </label>
  );
}
