import { useNavigate } from "@tanstack/react-router";
import { Bug } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { events, type Repair } from "../bindings";
import { useProfiles } from "../library/queries";
import { ModReportDialog } from "../mods/ModReport";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";

type Ended = {
  profileId: string;
  message: string | null;
  startProblem: boolean;
  /** A new world was to begin, but the mod generated none (§9.6). */
  noWorld: boolean;
  /** Saves the game couldn't write completely. */
  repaired: Repair[];
};

/** What to say about an incomplete save, by what became of it. */
const SAVE_TEXT = {
  restored: "exitMessage.saveRestored",
  removed: "exitMessage.saveRemoved",
  failed: "exitMessage.saveFailed",
} as const;

/**
 * Shows what a game printed on the DOS screen when it ended, e.g. a
 * patcher's error: DOSBox closes right away, so nobody could read it. When a
 * mod's first session with its setup ended like that, or after only a few
 * seconds, it offers to report that the mod doesn't start. Also lists the
 * saves the game couldn't write completely and what became of them, and
 * leads to the profile's saves.
 */
export function ExitMessage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [ended, setEnded] = useState<Ended[]>([]);
  const [reporting, setReporting] = useState<{ profileId: string; name: string } | null>(null);
  const profiles = useProfiles();

  useEffect(() => {
    const unlisten = events.playSessionEnded.listen(({ payload }) => {
      const { profileId, message, startProblem, noWorld, repaired } = payload;
      if (message || startProblem || noWorld || repaired.length > 0)
        setEnded((e) => [
          ...e,
          { profileId, message: message ?? null, startProblem, noWorld, repaired },
        ]);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  if (reporting) {
    return (
      <ModReportDialog
        profileId={reporting.profileId}
        name={reporting.name}
        onClose={() => setReporting(null)}
      />
    );
  }
  const first = ended[0];
  if (!first) return null;
  const name = profiles.data?.find((p) => p.id === first.profileId)?.label ?? first.profileId;
  const close = () => setEnded((e) => e.slice(1));
  const report = first.startProblem && (
    <Button
      variant="secondary"
      onClick={() => {
        close();
        setReporting({ profileId: first.profileId, name });
      }}
    >
      <Bug className="size-4" aria-hidden />
      {t("modReport.button")}
    </Button>
  );

  const saves = first.repaired.length > 0 && (
    <div className="text-sm">
      <ul className="grid gap-2 select-text">
        {first.repaired.map(({ file, slot, outcome }) => (
          <li key={file}>
            {t(SAVE_TEXT[outcome], {
              save: slot === null ? file : t("saves.slotFile", { slot, file }),
            })}
          </li>
        ))}
      </ul>
      <p className="mt-2">{t("exitMessage.saveHint")}</p>
    </div>
  );
  const toSaves = first.repaired.length > 0 && (
    <Button
      variant="secondary"
      onClick={() => {
        close();
        navigate({
          to: "/profiles/$profileId",
          params: { profileId: first.profileId },
          search: { show: "saves" },
          // Opens the tab again if that's the page already, on another tab.
          state: { asked: Date.now() },
        });
      }}
    >
      {t("exitMessage.toSaves")}
    </Button>
  );

  if (!first.message && !first.startProblem) {
    const title = first.noWorld ? "exitMessage.noWorldTitle" : "exitMessage.saveTitle";
    return (
      <Dialog title={t(title, { name })} onClose={close}>
        {first.noWorld && <p className="text-sm">{t("exitMessage.noWorldText")}</p>}
        {saves}
        <div className="flex flex-wrap justify-end gap-2">
          {toSaves}
          <Button data-autofocus onClick={close}>
            {t("common.close")}
          </Button>
        </div>
      </Dialog>
    );
  }
  if (!first.message) {
    return (
      <Dialog title={t("exitMessage.shortTitle", { name })} onClose={close}>
        {first.noWorld && <p className="text-sm">{t("exitMessage.noWorldText")}</p>}
        {saves}
        <p className="text-sm">{t("exitMessage.shortText")}</p>
        <div className="flex flex-wrap justify-end gap-2">
          {report}
          {toSaves}
          <Button data-autofocus onClick={close}>
            {t("exitMessage.fine")}
          </Button>
        </div>
      </Dialog>
    );
  }
  return (
    <Dialog title={t("exitMessage.title", { name })} onClose={close}>
      <p className="text-sm">{t("exitMessage.text")}</p>
      {first.noWorld && <p className="text-sm">{t("exitMessage.noWorldText")}</p>}
      <pre className="max-h-[50vh] overflow-auto rounded-lg bg-black p-3 font-mono text-sm whitespace-pre-wrap text-[#aaa] select-text">
        {first.message}
      </pre>
      {saves}
      <div className="flex flex-wrap justify-end gap-2">
        {report}
        {toSaves}
        <Button data-autofocus onClick={close}>
          {t("common.close")}
        </Button>
      </div>
    </Dialog>
  );
}
