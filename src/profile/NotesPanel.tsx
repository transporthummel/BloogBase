import { useMutation, useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type Profile } from "../bindings";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { Notice } from "../ui/Notice";
import { notesKey, useNote } from "./notes";

/** How long typing has to pause before the notes are saved. */
const SAVE_AFTER_MS = 300;

/**
 * The player's own notes on a game or mod, the same for all its versions,
 * variants and worlds. They save themselves.
 */
export function NotesPanel({
  profile,
  severalVersions,
}: {
  profile: Profile;
  /** The library has more than one version of the game. */
  severalVersions: boolean;
}) {
  const { t } = useTranslation();
  const note = useNote(profile);
  const scope = severalVersions
    ? t("notes.allVersions")
    : profile.worlds
      ? t("notes.allWorlds")
      : profile.variantCount > 0
        ? t("notes.allVariants")
        : null;

  const hint = (
    <p id="notes-hint" className="text-sm text-muted">
      {t("notes.hint")}
      {scope && ` ${scope}`}
    </p>
  );

  return (
    <div className="grid gap-3">
      {note.data === undefined && hint}
      {note.error && <Notice tone="error">{errorMessage(t, note.error)}</Notice>}
      {note.data !== undefined && <NotesField profile={profile} saved={note.data} hint={hint} />}
    </div>
  );
}

function NotesField({
  profile,
  saved,
  hint,
}: {
  profile: Profile;
  saved: string;
  hint: ReactNode;
}) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [text, setText] = useState(saved);
  // Typed but not on its way to the database yet.
  const unsaved = useRef<string | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const save = useMutation({
    mutationFn: (value: string) => unwrap(commands.setProfileNote(profile.id, value)),
    // One after the other, so the last text wins.
    scope: { id: "notes" },
    onError: (_, value) => {
      // Tried again with the next change, or on leaving the field.
      unsaved.current ??= value;
    },
  });

  function flush() {
    window.clearTimeout(timer.current);
    if (unsaved.current === null) return;
    const value = unsaved.current;
    unsaved.current = null;
    save.mutate(value);
  }
  // The latest one, for leaving the tab or page while typing.
  const latest = useRef(flush);
  useEffect(() => {
    latest.current = flush;
  });
  useEffect(() => () => latest.current(), []);

  return (
    <>
      {/* Above the field, whose end may be out of sight. Keeps its room, so
          nothing moves. Not announced: it would be at every pause in typing. */}
      <div className="flex items-baseline justify-between gap-4">
        {hint}
        <p className="min-w-20 shrink-0 text-right text-xs text-muted">
          {save.isSuccess && save.variables === text && t("notes.saved")}
        </p>
      </div>
      <textarea
        aria-label={t("notes.tab")}
        aria-describedby="notes-hint"
        rows={14}
        value={text}
        placeholder={t("notes.placeholder")}
        onChange={(e) => {
          const value = e.target.value;
          setText(value);
          // Another version's page shows it right away.
          queryClient.setQueryData(notesKey(profile), value);
          unsaved.current = value;
          window.clearTimeout(timer.current);
          timer.current = window.setTimeout(() => latest.current(), SAVE_AFTER_MS);
        }}
        onBlur={flush}
        className="w-full resize-y rounded-lg border border-border bg-surface-raised px-3 py-2 text-sm leading-relaxed placeholder:text-muted"
      />
      {save.error && <Notice tone="error">{errorMessage(t, save.error)}</Notice>}
    </>
  );
}
