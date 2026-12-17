import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ChevronLeft, ChevronRight, FolderOpen, Trash2 } from "lucide-react";
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { commands, type Profile } from "../bindings";
import { errorMessage } from "../errors";
import { formatDateTime } from "../format";
import { unwrap } from "../ipc";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { EmptyState } from "../ui/EmptyState";
import { Loading } from "../ui/Loading";
import { Notice } from "../ui/Notice";
import { useCopyCaptures } from "./CopyCaptures";
import type { Captures, Of } from "./captures";

type Capture = { file: string; takenAt?: number | null };

/**
 * What the player captured in DOSBox, as a grid with a viewer (§8.3). The
 * texts come from the `kind` section of the translations. A game with
 * several versions shows the captures of all of them, grouped by version,
 * this page's first, each with its folder.
 */
export function CapturesPanel<T extends Capture>({
  profile,
  kind,
  hotkey,
  padHotkey,
  captures,
  versions,
  queryKey,
  remove: removeCapture,
  tile,
  viewer,
}: {
  profile: Profile;
  kind: "screenshots" | "videos";
  hotkey: string;
  /** The same on the controller. */
  padHotkey: string;
  captures: Captures<T>;
  /** A game's versions, by profile id, when it has several. */
  versions?: Map<string, string>;
  queryKey: (profileId: string) => readonly unknown[];
  remove: (capture: Of<T>) => Promise<unknown>;
  /** Inside the thumbnail button. */
  tile: (capture: Of<T>) => ReactNode;
  viewer: (capture: Of<T>) => ReactNode;
}) {
  const { t, i18n } = useTranslation();
  const queryClient = useQueryClient();
  const [viewing, setViewingAt] = useState<number | null>(null);
  // Deleting takes a second click.
  const [confirming, setConfirming] = useState(false);
  const setViewing = (i: number | null) => {
    setViewingAt(i);
    setConfirming(false);
  };

  // Only this tab's kind, of every version: each into a folder of its own.
  const copy = useCopyCaptures(
    versions ? [...versions.keys()] : [profile.id],
    kind === "screenshots" ? "screenshot" : "video",
    !!versions,
  );
  const openFolder = useMutation({
    mutationFn: (profileId: string) => unwrap(commands.openCaptureFolder(profileId)),
  });
  const remove = useMutation({
    mutationFn: removeCapture,
    onSuccess: async (_, capture) => {
      await queryClient.invalidateQueries({ queryKey: queryKey(capture.profileId) });
      setViewing(null);
    },
  });

  const all = captures.data ?? [];
  // This page's version first, the others as the Versions tab has them;
  // those without any left out.
  const ids = [profile.id, ...[...(versions?.keys() ?? [])].filter((id) => id !== profile.id)];
  const groups = ids
    .map((id) => ({ id, captures: all.filter((c) => c.profileId === id) }))
    .filter((g) => g.captures.length > 0);
  // The viewer steps through them in that order.
  const list = groups.flatMap((g) => g.captures);
  const shown = viewing === null ? undefined : list[viewing];
  const error = captures.error ?? openFolder.error ?? remove.error;
  const version = (c: Of<T>) => versions?.get(c.profileId);
  const title = (c: Of<T>) =>
    [c.takenAt ? formatDateTime(i18n.language, c.takenAt) : c.file, version(c)]
      .filter(Boolean)
      .join(" · ");

  function folderButton(profileId: string) {
    return (
      <Button variant="secondary" onClick={() => openFolder.mutate(profileId)}>
        <FolderOpen className="size-4" aria-hidden />
        {t("screenshots.openFolder")}
      </Button>
    );
  }

  function grid(items: Of<T>[]) {
    return (
      <ul className="grid grid-cols-[repeat(auto-fill,minmax(12rem,1fr))] gap-3">
        {items.map((capture) => {
          const i = list.indexOf(capture);
          return (
            <li key={`${capture.profileId}/${capture.file}`}>
              <button
                type="button"
                onClick={() => setViewing(i)}
                className="relative block w-full overflow-hidden rounded-lg border border-border bg-black transition hover:border-muted"
                aria-label={t(`${kind}.view`, { date: title(capture) })}
              >
                {tile(capture)}
              </button>
            </li>
          );
        })}
      </ul>
    );
  }

  return (
    <div className="grid gap-4">
      {/* Without any, the empty state says the same and the folder is empty. */}
      {list.length > 0 && (
        // The buttons keep their place on the right; the hint wraps beside them.
        <div className="flex items-center gap-3">
          <p className="mr-auto text-sm text-muted">
            {t(`${kind}.hint`, { key: hotkey, pad: padHotkey })}
          </p>
          <div className="flex shrink-0 gap-2">
            {copy.button}
            {/* With versions, each group has its own. */}
            {!versions && folderButton(profile.id)}
          </div>
        </div>
      )}
      {copy.result}
      {error && <Notice tone="error">{errorMessage(t, error)}</Notice>}
      {captures.isPending && <Loading />}
      {captures.data?.length === 0 && (
        <EmptyState title={t(`${kind}.emptyTitle`)}>
          <p className="max-w-md text-sm text-muted">
            {t(`${kind}.empty`, { key: hotkey, pad: padHotkey })}
          </p>
        </EmptyState>
      )}
      {versions
        ? groups.map((g) => (
            <section key={g.id} className="grid gap-2" aria-labelledby={`${kind}-${g.id}`}>
              <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                <h3 id={`${kind}-${g.id}`} className="mr-auto text-sm font-semibold text-muted">
                  {versions.get(g.id)}
                </h3>
                {folderButton(g.id)}
              </div>
              {grid(g.captures)}
            </section>
          ))
        : grid(list)}

      {shown && viewing !== null && (
        <Dialog wide closeButton title={title(shown)} onClose={() => setViewing(null)}>
          {viewer(shown)}
          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="ghost"
              onClick={() => setViewing(viewing - 1)}
              disabled={viewing === 0}
              aria-label={t(`${kind}.newer`)}
            >
              <ChevronLeft className="size-4" aria-hidden />
            </Button>
            <span className="text-sm text-muted">
              {t("screenshots.position", { n: viewing + 1, count: list.length })}
            </span>
            <Button
              variant="ghost"
              onClick={() => setViewing(viewing + 1)}
              disabled={viewing === list.length - 1}
              aria-label={t(`${kind}.older`)}
            >
              <ChevronRight className="size-4" aria-hidden />
            </Button>
            <Button
              variant="secondary"
              className="ml-auto"
              onClick={() => (confirming ? remove.mutate(shown) : setConfirming(true))}
              disabled={remove.isPending}
            >
              <Trash2 className="size-4" aria-hidden />
              {confirming ? t("screenshots.confirmDelete") : t("screenshots.delete")}
            </Button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
