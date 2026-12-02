import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ExportOptions, type ExportPreview, type Profile } from "../bindings";
import { errorMessage } from "../errors";
import { formatBytes } from "../format";
import { unwrap } from "../ipc";
import { useJob } from "../jobs/queries";
import { shortGameTitle, useGames } from "../catalog";
import { profilesKey, useInstalls } from "../library/queries";
import { getExportFolder, setExportFolder } from "../preferences";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Notice } from "../ui/Notice";
import { Progress } from "../ui/Progress";

/** Ticked when the dialog opens: all but the automatic backups. */
const defaults: ExportOptions = {
  withGame: true,
  withBaseMod: true,
  captures: true,
  backups: true,
  autoBackups: false,
  archive: true,
  zip: false,
};

/** The options as far as the export has those parts. */
function effective(preview: ExportPreview, o: ExportOptions): ExportOptions {
  return {
    withGame: o.withGame && preview.canIncludeGame,
    withBaseMod: o.withBaseMod && preview.baseMod !== null,
    captures: o.captures && preview.screenshots + preview.videos > 0,
    backups: o.backups && preview.backups > 0,
    autoBackups: o.autoBackups && preview.autoBackups > 0,
    archive: o.archive && preview.archives > 0,
    zip: o.zip,
  };
}

/** Bytes an export with `o` writes. */
function size(preview: ExportPreview, o: ExportOptions): number {
  const s = preview.sizes;
  const on = (yes: boolean, bytes: number | null) => (yes ? (bytes ?? 0) : 0);
  return (
    on(true, s.main) +
    on(o.withGame, s.game) +
    on(o.withBaseMod, s.baseMod) +
    on(o.captures, s.captures) +
    on(o.backups, s.backups) +
    on(o.autoBackups, s.autoBackups) +
    on(o.archive, s.archive)
  );
}

/**
 * "Export…" from a game's or mod's Options: a folder that plays without
 * BloogBase, with the saves, which BloogBase can import again (PLAN.md §9.5).
 */
export function ExportDialog({
  profile,
  version,
  onClose,
}: {
  profile: Profile;
  /** A game's version, where it has several, as the remove dialog names it. */
  version?: string;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const queryClient = useQueryClient();
  // Where the last export went, offered again.
  const [dest, setDest] = useState(getExportFolder);
  const [options, setOptions] = useState(defaults);
  const preview = useQuery({
    queryKey: ["exportPreview", profile.id, dest],
    queryFn: () => unwrap(commands.exportPreview(profile.id, dest)),
    // The parts stay while the folder chosen is looked at.
    placeholderData: keepPreviousData,
  });
  // The game a mod goes with, by name and version, as under the mod.
  const games = useGames().data;
  const install = useInstalls().data?.find((i) => i.id === profile.installId);
  const gameVersion = games
    ?.find((g) => g.id === profile.gameId)
    ?.versions.find((v) => v.id === install?.versionId)?.label;
  const gameName = [shortGameTitle(games, profile.gameId), gameVersion].filter(Boolean).join(" ");
  const p = preview.data;
  // A folder remembered that's gone (a drive since pulled) is as none.
  const target = dest !== null && p?.folder != null ? dest : null;
  const job = useJob("export", profile.id);
  const run = useMutation({
    mutationFn: ({ to, o }: { to: string; o: ExportOptions }) =>
      unwrap(commands.exportProfile(profile.id, to, o)),
    onSuccess: (_, { to }) => setExportFolder(to),
    // It showed as running meanwhile.
    onSettled: () => queryClient.invalidateQueries({ queryKey: profilesKey }),
  });
  const openFolder = useMutation({
    mutationFn: (path: string) => unwrap(commands.openExportFolder(path)),
  });
  const choose = useMutation({
    mutationFn: () =>
      open({ directory: true, title: t("export.choose"), defaultPath: target ?? undefined }),
    onSuccess: (picked) => {
      if (picked) setDest(picked);
    },
  });

  const chosen = p && effective(p, options);
  const bytes = p && chosen ? size(p, chosen) : 0;
  const noSpace = !!p && p.free !== null && target !== null && p.free < bytes;
  const fmt = (n: number | null) => formatBytes(i18n.language, n ?? 0);
  const set = (key: keyof ExportOptions) => (on: boolean) => setOptions({ ...options, [key]: on });
  const done = run.data;

  const footer = done ? (
    <div className="flex justify-end gap-3">
      <Button variant="secondary" onClick={() => openFolder.mutate(done)}>
        <FolderOpen className="size-4" aria-hidden />
        {t("export.openFolder")}
      </Button>
      <Button onClick={onClose} data-autofocus>
        {t("common.close")}
      </Button>
    </div>
  ) : (
    <div className="flex items-center justify-end gap-3">
      {/* Why Export can't go yet. */}
      {!run.isPending && (target === null || profile.running) && (
        <p className="mr-auto text-sm text-muted">
          {profile.running ? t("export.quitFirst") : t("export.chooseFirst")}
        </p>
      )}
      <Button variant="ghost" onClick={onClose} disabled={run.isPending}>
        {t("common.cancel")}
      </Button>
      <Button
        onClick={() => chosen && target !== null && run.mutate({ to: target, o: chosen })}
        disabled={!chosen || target === null || noSpace || run.isPending || profile.running}
      >
        {run.isPending ? t("export.exporting") : t("export.export")}
      </Button>
    </div>
  );

  return (
    <Dialog
      title={t("export.title", {
        name: version ? `${profile.label} (${version})` : profile.label,
      })}
      // Not away from an export under way, as Cancel isn't: it would go on
      // unseen, and a remove dialog waiting for it would come back.
      onClose={() => !run.isPending && onClose()}
      footer={footer}
    >
      <p className="text-sm text-muted">
        {/* One of a game's versions goes alone, with its own saves only. */}
        {t("export.intro", {
          context:
            profile.modId !== null
              ? "mod"
              : !version
                ? "game"
                : p?.saves === 0
                  ? "versionEmpty"
                  : "version",
          version,
        })}
      </p>
      {preview.error && <Notice tone="error">{errorMessage(t, preview.error)}</Notice>}
      {p && chosen && !done && (
        <>
          {/* Where it goes first: Export waits for it. */}
          <div className="grid justify-items-start gap-3">
            <Button
              variant="secondary"
              onClick={() => choose.mutate()}
              disabled={choose.isPending || run.isPending}
            >
              <FolderOpen className="size-4" aria-hidden />
              {target === null ? t("export.choose") : t("export.chooseOther")}
            </Button>
            {target !== null && (options.zip ? p.zip : p.folder) !== null && (
              <p className="grid gap-0.5 text-sm">
                <span className="text-muted">
                  {options.zip ? t("export.targetZip") : t("export.target")}
                </span>
                <span className="select-text break-all">{options.zip ? p.zip : p.folder}</span>
              </p>
            )}
            <Option
              checked={options.zip}
              onChange={set("zip")}
              label={t("export.zip")}
              disabled={run.isPending}
            />
          </div>
          <Contents preview={p} />
          {/* Left out with its line when there's nothing to choose. */}
          {hasChoices(p) && (
            <fieldset className="grid gap-2" disabled={run.isPending}>
              {/* As the list of what always goes along has its line. */}
              <legend className="mb-2 text-sm text-muted">{t("export.optional")}</legend>
              {p.canIncludeGame && (
                <Option
                  checked={chosen.withGame}
                  onChange={set("withGame")}
                  label={t("export.withGame", { game: gameName, size: fmt(p.sizes.game) })}
                />
              )}
              {p.baseMod !== null && (
                <Option
                  checked={chosen.withBaseMod}
                  onChange={set("withBaseMod")}
                  label={t("export.withBaseMod", { name: p.baseMod, size: fmt(p.sizes.baseMod) })}
                />
              )}
              {p.screenshots + p.videos > 0 && (
                <Option
                  checked={chosen.captures}
                  onChange={set("captures")}
                  label={t("export.captures", {
                    count: p.screenshots + p.videos,
                    size: fmt(p.sizes.captures),
                  })}
                />
              )}
              {p.backups > 0 && (
                <Option
                  checked={chosen.backups}
                  onChange={set("backups")}
                  label={t("export.backups", { count: p.backups, size: fmt(p.sizes.backups) })}
                />
              )}
              {p.autoBackups > 0 && (
                <Option
                  checked={chosen.autoBackups}
                  onChange={set("autoBackups")}
                  label={t("export.autoBackups", {
                    count: p.autoBackups,
                    size: fmt(p.sizes.autoBackups),
                  })}
                />
              )}
              {p.archives > 0 && (
                <Option
                  checked={chosen.archive}
                  onChange={set("archive")}
                  label={t("export.archive", { size: fmt(p.sizes.archive) })}
                />
              )}
            </fieldset>
          )}
          <p className="text-sm text-muted">
            {t(options.zip ? "export.sizeZip" : "export.size", { size: fmt(bytes) })}
            {target !== null && p.free !== null && (
              <> · {t("export.free", { size: fmt(p.free) })}</>
            )}
          </p>
          {noSpace && <Notice tone="error">{t("export.noSpace")}</Notice>}
        </>
      )}
      {run.isPending && job && (
        <Progress
          label={t("export.exporting")}
          value={job.phase === "copying" && job.total > 0 ? job.received : undefined}
          max={job.phase === "copying" && job.total > 0 ? job.total : undefined}
        />
      )}
      {done && (
        <Notice>
          {t("export.done")} <span className="select-text break-all">{done}</span>
        </Notice>
      )}
      {run.error && <Notice tone="error">{errorMessage(t, run.error)}</Notice>}
      {openFolder.error && <Notice tone="error">{errorMessage(t, openFolder.error)}</Notice>}
    </Dialog>
  );
}

/** Whether the export has parts to leave out or take along. */
function hasChoices(p: ExportPreview): boolean {
  return (
    p.canIncludeGame ||
    p.baseMod !== null ||
    p.screenshots + p.videos > 0 ||
    p.backups > 0 ||
    p.autoBackups > 0 ||
    p.archives > 0
  );
}

/** What always goes along: saves, and the variants and worlds not played, as far as there are any. */
function Contents({ preview }: { preview: ExportPreview }) {
  const { t } = useTranslation();
  const lines = [
    preview.saves > 0 && t("export.saves", { count: preview.saves }),
    preview.variants > 0 && t("export.variants", { count: preview.variants }),
    preview.worlds > 0 && t("export.worlds", { count: preview.worlds }),
  ].filter((l): l is string => !!l);
  if (lines.length === 0) return null;
  return (
    <div className="grid gap-1 text-sm">
      <p className="text-muted">{t("export.always")}</p>
      <ul className="grid list-disc gap-0.5 pl-5">
        {lines.map((l) => (
          <li key={l}>{l}</li>
        ))}
      </ul>
    </div>
  );
}

function Option({
  checked,
  onChange,
  label,
  disabled,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <label className="flex items-center gap-2 text-sm">
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      {label}
    </label>
  );
}
