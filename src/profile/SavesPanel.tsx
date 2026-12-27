import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { open, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { Archive, Download, FolderOpen, History, Trash2, Upload } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type Backup,
  type FolderSaves,
  type Game,
  type Profile,
  type SaveFile,
} from "../bindings";
import { errorMessage } from "../errors";
import { formatDateTime } from "../format";
import { unwrap } from "../ipc";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { EmptyState } from "../ui/EmptyState";
import { Notice } from "../ui/Notice";
import { RelativeTime } from "../ui/RelativeTime";
import { FolderRestoreDialog, RestoreDialog } from "./RestoreDialog";
import { VersionsDialog } from "./VersionsDialog";
import { useWorlds, worldName } from "./worlds";
import { useVariants, variantName } from "./variants";
import { refreshProfileFiles } from "./refresh";
import {
  backupContents,
  backupTitle,
  backupsKey,
  groupSaves,
  placedSaveTitle,
  saveSummary,
  saveTitle,
  useLevelNames,
  useSaves,
} from "./saves";

/**
 * The save manager of one profile: its saves and their backups (§11). A mod
 * that keeps worlds shows the saves of the world played (§9.6).
 */
export function SavesPanel({
  profile,
  game,
  onShowWorlds,
  onShowVariants,
  version,
  onShowVersions,
  elsewhere,
}: {
  profile: Profile;
  game?: Game;
  /** Goes to the Worlds tab. */
  onShowWorlds?: () => void;
  /** Goes to the Variants tab. */
  onShowVariants?: () => void;
  /** A game's version, where it has several: each keeps its own saves. */
  version?: string;
  /** Goes to the Versions tab. */
  onShowVersions?: () => void;
  /** The game's other versions that have saves, named. */
  elsewhere?: { id: string; label: string; saveCount: number }[];
}) {
  const { t, i18n } = useTranslation();
  const queryClient = useQueryClient();
  const saves = useSaves(profile.id);
  const levelNames = useLevelNames(profile);
  const worlds = useWorlds(profile);
  const worldOf = (id: number) => worlds.data?.worlds.find((w) => w.id === id);
  const played = profile.activeWorld != null ? worldOf(profile.activeWorld) : undefined;
  /** Where a backup's saves come from, for a mod with worlds. */
  const backupWorld = (b: Backup) => {
    if (!profile.worlds || b.world == null) return null;
    const w = worldOf(b.world);
    return w ? worldName(t, w) : t("worlds.deletedWorld");
  };
  const variants = useVariants(profile);
  const variantOf = (id: string) => variants.data?.variants.find((v) => v.variant.id === id);
  /** Which variant a backup's saves are of, for a mod with variants (§9.7). */
  const backupVariant = (b: Backup) => {
    if (profile.variantCount === 0 || b.variant == null) return null;
    const v = variantOf(b.variant);
    return v ? variantName(v.variant, i18n.language) : t("variants.removedVariant");
  };
  const backups = useQuery({
    queryKey: backupsKey(profile.id),
    queryFn: () => unwrap(commands.listBackups(profile.id)),
  });
  const [deleting, setDeleting] = useState<SaveFile | null>(null);
  const [versionsOf, setVersionsOf] = useState<SaveFile | null>(null);
  const [removingBackup, setRemovingBackup] = useState<Backup | null>(null);
  const [restoring, setRestoring] = useState<Backup | null>(null);
  const [label, setLabel] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  // A deleted save and the backup to bring it back from.
  const [undo, setUndo] = useState<{ backupId: number; file: string } | null>(null);
  const say = (text: string, deleted: typeof undo = null) => {
    setMessage(text);
    setUndo(deleted);
  };

  // "What was there before was backed up" only when it was.
  const restoredText = (done: string, backedUp: boolean) =>
    backedUp ? `${done} ${t("backups.backedUpBefore")}` : done;

  // Restoring a backup of another world or variant plays that one again.
  const refresh = () => refreshProfileFiles(queryClient, profile.id);

  const backup = useMutation({
    mutationFn: (file: string | null) =>
      unwrap(commands.createBackup(profile.id, file ? null : label || null, file)),
    onSuccess: (made) => {
      setLabel("");
      say(made ? t("backups.made") : t("backups.nothing"));
      refresh();
    },
  });
  const deleteSave = useMutation({
    mutationFn: (file: string) => unwrap(commands.deleteSave(profile.id, file)),
    onSuccess: (backupId, file) => {
      setDeleting(null);
      say(t("saves.deleted"), { backupId, file });
      refresh();
    },
  });
  const undoDelete = useMutation({
    mutationFn: ({ backupId, file }: { backupId: number; file: string }) =>
      unwrap(commands.restoreBackup(backupId, file, null, false)),
    onSuccess: () => {
      say(t("saves.undone"));
      refresh();
    },
  });
  const deleteBackup = useMutation({
    mutationFn: (id: number) => unwrap(commands.deleteBackup(id)),
    onSuccess: () => {
      setRemovingBackup(null);
      refresh();
    },
  });
  const exportBackup = useMutation({
    mutationFn: async (b: Backup) => {
      const date = new Date(b.createdAt * 1000).toISOString().slice(0, 10);
      const path = await saveDialog({
        defaultPath: `${profile.id}-${date}.zip`,
        filters: [{ name: "ZIP", extensions: ["zip"] }],
      });
      if (!path) return false;
      await unwrap(commands.exportBackup(b.id, path));
      return true;
    },
    onSuccess: (done) => done && say(t("backups.exported")),
  });
  const importBackup = useMutation({
    mutationFn: async () => {
      const path = await open({ filters: [{ name: "ZIP", extensions: ["zip"] }] });
      if (!path) return false;
      await unwrap(commands.importBackup(profile.id, path));
      return true;
    },
    onSuccess: (done) => {
      if (!done) return;
      say(t("backups.imported"));
      refresh();
    },
  });

  // Saves of an old copy, restored from the folder itself: they aren't
  // kept as a backup the player didn't make.
  const [fromFolder, setFromFolder] = useState<{ path: string; found: FolderSaves } | null>(null);
  const importFolder = useMutation({
    mutationFn: async () => {
      const path = await open({ directory: true });
      if (!path) return null;
      return { path, found: await unwrap(commands.folderSaves(profile.id, path)) };
    },
    onSuccess: (picked) => picked && setFromFolder(picked),
  });

  const locked = profile.running;
  /** A save's title with its folder's name, where the mod has folders. */
  const placed = (s: SaveFile) =>
    placedSaveTitle(t, i18n.language, profile.saveDirs, s, saves.data ?? []);
  // Under a folder's heading, a save's title is a level below it.
  const saveList = (list: SaveFile[], Title: "h3" | "h4" = "h3") => (
    <ul className="grid gap-2">
      {list.map((s) => (
        <li key={s.file}>
          <Card className="flex flex-wrap items-center gap-3 p-3">
            <div className="grid min-w-0 flex-1 gap-0.5">
              <Title className="text-sm font-semibold">{saveTitle(t, s, saves.data)}</Title>
              <p className="text-xs text-muted">{saveSummary(t, i18n.language, s, levelNames)}</p>
              {s.modifiedAt != null && (
                <p className="text-xs text-muted">
                  <RelativeTime at={s.modifiedAt}>
                    {(date) => t("saves.savedAt", { date })}
                  </RelativeTime>
                </p>
              )}
            </div>
            <div className="flex gap-1">
              {s.versions > 0 && (
                <Button
                  variant="ghost"
                  disabled={locked}
                  onClick={() => setVersionsOf(s)}
                  aria-label={t("saves.versionsNamed", { name: placed(s) })}
                >
                  <History className="size-4" aria-hidden />
                  {t("saves.versions", { count: s.versions })}
                </Button>
              )}
              <Button
                variant="ghost"
                className="px-2"
                disabled={locked || backup.isPending}
                onClick={() => backup.mutate(s.file)}
                aria-label={t("saves.backupNamed", { name: placed(s) })}
                title={t("saves.backup")}
              >
                <Archive className="size-4" aria-hidden />
              </Button>
              <Button
                variant="ghost"
                className="px-2"
                disabled={locked}
                onClick={() => setDeleting(s)}
                aria-label={t("saves.deleteNamed", { name: placed(s) })}
                title={t("saves.delete")}
              >
                <Trash2 className="size-4" aria-hidden />
              </Button>
            </div>
          </Card>
        </li>
      ))}
    </ul>
  );
  const error =
    saves.error ??
    backups.error ??
    backup.error ??
    deleteSave.error ??
    undoDelete.error ??
    exportBackup.error ??
    importBackup.error ??
    importFolder.error ??
    deleteBackup.error;

  const own = backups.data?.filter((b) => !b.auto) ?? [];
  const automatic = backups.data?.filter((b) => b.auto) ?? [];
  const backupList = (list: Backup[]) => (
    <ul className="grid gap-2">
      {list.map((b) => (
        <li key={b.id}>
          <Card className="flex flex-wrap items-center gap-3 p-3">
            <div className="grid min-w-0 flex-1 gap-0.5">
              <h3 className="flex flex-wrap items-center gap-2 text-sm font-semibold">
                {backupTitle(t, b)}
              </h3>
              <p className="text-xs text-muted">
                {formatDateTime(i18n.language, b.createdAt)} · {backupContents(t, b)}
                {backupWorld(b) && <> · {t("worlds.ofWorld", { name: backupWorld(b) })}</>}
                {backupVariant(b) && <> · {t("variants.ofVariant", { name: backupVariant(b) })}</>}
              </p>
            </div>
            <div className="flex gap-1">
              <Button
                variant="secondary"
                disabled={locked}
                onClick={() => setRestoring(b)}
                aria-label={t("backups.restoreNamed", { name: backupTitle(t, b) })}
              >
                <History className="size-4" aria-hidden />
                {t("backups.restore")}
              </Button>
              <Button
                variant="ghost"
                className="px-2"
                onClick={() => exportBackup.mutate(b)}
                aria-label={t("backups.exportNamed", { name: backupTitle(t, b) })}
                title={t("backups.export")}
              >
                <Download className="size-4" aria-hidden />
              </Button>
              <Button
                variant="ghost"
                className="px-2"
                onClick={() => setRemovingBackup(b)}
                aria-label={t("backups.deleteNamed", { name: backupTitle(t, b) })}
                title={t("backups.delete")}
              >
                <Trash2 className="size-4" aria-hidden />
              </Button>
            </div>
          </Card>
        </li>
      ))}
    </ul>
  );

  // Only while the backup holding the deleted save is still there.
  const canUndo = !!undo && !!backups.data?.some((b) => b.id === undo.backupId);

  const importButton = (
    <Button
      variant="secondary"
      onClick={() => importFolder.mutate()}
      disabled={locked || importFolder.isPending}
    >
      <FolderOpen className="size-4" aria-hidden />
      {t("saves.importFolder")}
    </Button>
  );

  return (
    <div className="grid gap-6">
      {locked && <Notice>{t("saves.locked")}</Notice>}
      {message && !error && (
        <Notice>
          {message}
          {canUndo && (
            <>
              {" "}
              <button
                type="button"
                className="text-ink underline underline-offset-2"
                disabled={locked || undoDelete.isPending}
                onClick={() => undo && undoDelete.mutate(undo)}
              >
                {t("saves.undoDelete")}
              </button>
            </>
          )}
        </Notice>
      )}
      {error && <Notice tone="error">{errorMessage(t, error)}</Notice>}

      <section className="grid gap-3" aria-labelledby="saves-heading">
        <h2 id="saves-heading" className="font-semibold">
          {t("saves.title")}
        </h2>
        {profile.worlds && (
          <p className="text-sm text-muted">
            {played ? (
              <>
                {t("worlds.savesOf")}{" "}
                <span className="font-semibold text-ink">{worldName(t, played)}</span>
              </>
            ) : (
              t("worlds.nonePlayed")
            )}
            {onShowWorlds && (
              <>
                {" · "}
                <button
                  type="button"
                  className="text-ink underline underline-offset-2"
                  onClick={onShowWorlds}
                >
                  {t("worlds.showAll")}
                </button>
              </>
            )}
          </p>
        )}
        {profile.activeVariant && (
          <p className="text-sm text-muted">
            {t("variants.savesOf")}{" "}
            <span className="font-semibold text-ink">
              {variantName(profile.activeVariant, i18n.language)}
            </span>
            {onShowVariants && (
              <>
                {" · "}
                <button
                  type="button"
                  className="text-ink underline underline-offset-2"
                  onClick={onShowVariants}
                >
                  {t("variants.showAll")}
                </button>
              </>
            )}
          </p>
        )}
        {version && (
          <p className="text-sm text-muted">
            {t("gameVersions.savesOf")} <span className="font-semibold text-ink">{version}</span>
            {onShowVersions && (
              <>
                {" · "}
                <button
                  type="button"
                  className="text-ink underline underline-offset-2"
                  onClick={onShowVersions}
                >
                  {t("gameVersions.showAll")}
                </button>
              </>
            )}
          </p>
        )}
        {saves.data?.length === 0 && (
          <EmptyState title={t("saves.emptyTitle")} level={3} compact>
            <p className="max-w-md text-sm text-muted">{t("saves.empty")}</p>
            {elsewhere && elsewhere.length > 0 && (
              // Each version keeps its own: the player's may be in another.
              <p className="max-w-md text-sm text-muted">
                {elsewhere.map((v, i) => (
                  <span key={v.id}>
                    {i > 0 && " · "}
                    <Link
                      to="/profiles/$profileId"
                      params={{ profileId: v.id }}
                      search={{ show: "saves" }}
                      className="text-ink underline underline-offset-2"
                    >
                      {t("gameVersions.savesIn", { count: v.saveCount, version: v.label })}
                    </Link>
                  </span>
                ))}
              </p>
            )}
            {game && (
              <>
                {importButton}
                <p className="max-w-md text-xs text-muted">{t("saves.importFolderHint")}</p>
              </>
            )}
          </EmptyState>
        )}
        {saves.data &&
          groupSaves(saves.data, profile.saveDirs, i18n.language).map((g) =>
            g.name === null ? (
              <div key="">{saveList(g.saves)}</div>
            ) : (
              <section key={g.dir} className="grid gap-2" aria-labelledby={`saves-${g.dir}`}>
                <h3 id={`saves-${g.dir}`} className="text-sm font-semibold text-muted">
                  {g.name}
                </h3>
                {saveList(g.saves, "h4")}
              </section>
            ),
          )}
        {/* Empty, the panel above offers it. */}
        {game && saves.data?.length !== 0 && (
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            {importButton}
            <p className="min-w-0 flex-1 text-xs text-muted">{t("saves.importFolderHint")}</p>
          </div>
        )}
      </section>

      <section className="grid gap-3" aria-labelledby="backups-heading">
        <h2 id="backups-heading" className="font-semibold">
          {t("backups.title")}
        </h2>
        <form
          className="flex flex-wrap gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            backup.mutate(null);
          }}
        >
          <input
            className="min-w-0 flex-1 rounded-lg border border-border bg-surface-raised px-3 py-2 text-sm"
            autoComplete="off"
            value={label}
            maxLength={80}
            onChange={(e) => setLabel(e.target.value)}
            placeholder={t("backups.labelPlaceholder")}
            aria-label={t("backups.label")}
          />
          <Button type="submit" variant="secondary" disabled={locked || backup.isPending}>
            <Archive className="size-4" aria-hidden />
            {t("backups.backupAll")}
          </Button>
          <Button
            variant="secondary"
            onClick={() => importBackup.mutate()}
            disabled={importBackup.isPending}
          >
            <Upload className="size-4" aria-hidden />
            {t("backups.import")}
          </Button>
        </form>
        <p className="-mt-1 text-xs text-muted">{t("backups.backupAllHint")}</p>
        {backups.data?.length === 0 && <p className="text-sm text-muted">{t("backups.empty")}</p>}
        {backupList(own)}
        {automatic.length > 0 && (
          <details className="grid gap-2">
            <summary className="cursor-pointer text-sm font-medium">
              {t("backups.autoGroup", { count: automatic.length })}
            </summary>
            <p className="my-2 text-xs text-muted">{t("backups.autoGroupHint")}</p>
            {backupList(automatic)}
          </details>
        )}
      </section>

      {versionsOf && (
        <VersionsDialog
          profileId={profile.id}
          saveDirs={profile.saveDirs}
          save={versionsOf}
          levelNames={levelNames}
          others={saves.data ?? []}
          onClose={() => setVersionsOf(null)}
          onRestored={(backedUp) => {
            setVersionsOf(null);
            say(restoredText(t("saves.versionRestored"), backedUp));
            refresh();
          }}
        />
      )}
      {deleting && (
        <ConfirmDialog
          title={t("saves.deleteTitle", { name: placed(deleting) })}
          confirm={t("saves.delete")}
          busy={deleteSave.isPending}
          onConfirm={() => deleteSave.mutate(deleting.file)}
          onClose={() => setDeleting(null)}
        >
          <p className="text-sm text-muted">{t("saves.deleteHint")}</p>
        </ConfirmDialog>
      )}
      {removingBackup && (
        <ConfirmDialog
          title={t("backups.deleteTitle")}
          confirm={t("backups.delete")}
          busy={deleteBackup.isPending}
          onConfirm={() => deleteBackup.mutate(removingBackup.id)}
          onClose={() => setRemovingBackup(null)}
        >
          <p className="text-sm text-muted">
            {t("backups.deleteHint", {
              name: backupTitle(t, removingBackup),
              date: formatDateTime(i18n.language, removingBackup.createdAt),
            })}
          </p>
        </ConfirmDialog>
      )}
      {fromFolder && game && (
        <FolderRestoreDialog
          profileId={profile.id}
          path={fromFolder.path}
          found={fromFolder.found}
          levelNames={levelNames}
          into={
            profile.activeVariant
              ? t("saves.importIntoVariant", {
                  name: variantName(profile.activeVariant, i18n.language),
                })
              : played
                ? t("saves.importIntoWorld", { name: worldName(t, played) })
                : undefined
          }
          game={game}
          saveDirs={profile.saveDirs}
          current={saves.data ?? []}
          onClose={() => setFromFolder(null)}
          onRestored={(backedUp) => {
            setFromFolder(null);
            say(restoredText(t("saves.importedFromFolder"), backedUp));
            refresh();
          }}
        />
      )}
      {restoring && game && (
        <RestoreDialog
          backup={restoring}
          levelNames={levelNames}
          game={game}
          saveDirs={profile.saveDirs}
          current={saves.data ?? []}
          onClose={() => setRestoring(null)}
          onRestored={(backedUp) => {
            const other =
              restoring.world != null &&
              restoring.world !== profile.activeWorld &&
              worldOf(restoring.world);
            const otherVariant =
              restoring.variant != null &&
              restoring.variant !== profile.activeVariant?.id &&
              variantOf(restoring.variant);
            setRestoring(null);
            const done = restoredText(t("backups.restored"), backedUp);
            say(
              other
                ? `${done} ${t("worlds.switchedFor", { name: worldName(t, other) })}`
                : otherVariant
                  ? `${done} ${t("variants.switchedFor", {
                      name: variantName(otherVariant.variant, i18n.language),
                    })}`
                  : done,
            );
            refresh();
          }}
        />
      )}
    </div>
  );
}
