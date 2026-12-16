import type { TFunction } from "i18next";
import {
  ChevronsUp,
  CircleCheck,
  DoorOpen,
  Flag,
  type LucideIcon,
  MapPin,
  Sparkles,
} from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { NewLevels } from "../bindings";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { StartButton } from "./StartButton";

/** Level numbers as a sentence lists them: "2, 3 and 7". */
function levelList(t: TFunction, levels: number[]) {
  const last = levels[levels.length - 1];
  return levels.length > 1
    ? t("newLevels.and", { list: levels.slice(0, -1).join(", "), last })
    : String(last);
}

/**
 * What a run of only a Keen 1-3 level pack's new levels does: first that it
 * takes a new game, then a line each with its icon: the levels it replaces,
 * the others marked done, where Keen starts if not where the map says, the
 * pogo where he gets it, and the ending. Before it starts, with `onStart`;
 * else only to read again, with the levels' numbers.
 */
export function NewLevelsDialog({
  newLevels,
  more = false,
  onStart,
  onClose,
}: {
  newLevels: NewLevels;
  /** Another dialog comes before the start. */
  more?: boolean;
  /** `remember`: don't show it again for this level pack. */
  onStart?: (remember: boolean) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [remember, setRemember] = useState(true);
  const list = (levels: number[]) => levelList(t, levels);
  // The game never shows its levels' numbers, so only the one asking for
  // details reads them.
  const numbers = !onStart;
  const lines: [LucideIcon, string][] = [
    [
      Sparkles,
      t(numbers ? "newLevels.replaces" : "newLevels.count", {
        count: newLevels.levels.length,
        levels: list(newLevels.levels),
      }),
    ],
    [CircleCheck, t("newLevels.done")],
  ];
  if (newLevels.start != null) {
    lines.push([
      MapPin,
      numbers ? t("newLevels.start", { level: newLevels.start }) : t("newLevels.startNear"),
    ]);
  }
  if (newLevels.secretExits.length > 0) {
    lines.push([
      DoorOpen,
      t(numbers ? "newLevels.secretExits" : "newLevels.secretExitsCount", {
        count: newLevels.secretExits.length,
        levels: list(newLevels.secretExits),
      }),
    ]);
  }
  if (newLevels.pogo) lines.push([ChevronsUp, t("newLevels.pogo")]);
  lines.push([Flag, t("newLevels.ending")]);
  return (
    <Dialog title={t("newLevels.dialogTitle")} onClose={onClose}>
      {/* First, and by itself: all the player has to do. */}
      <p className="text-sm">
        <strong className="font-semibold">{t("newLevels.newGame")}</strong>{" "}
        {t("newLevels.loadLater")}
      </p>
      <ul className="grid gap-2 text-sm">
        {lines.map(([Icon, text]) => (
          <li key={text} className="flex items-start gap-2">
            <Icon className="mt-0.5 size-4 shrink-0 text-muted" aria-hidden />
            <span>{text}</span>
          </li>
        ))}
      </ul>
      {onStart ? (
        // The tick on a line of its own: beside it, Play dropped below Cancel.
        <div className="grid gap-4">
          <label className="flex items-center gap-2 justify-self-start text-sm">
            <input
              type="checkbox"
              checked={remember}
              onChange={(e) => setRemember(e.target.checked)}
            />
            {t("controls.dontShow")}
          </label>
          <div className="flex justify-end gap-3">
            <Button variant="ghost" onClick={onClose}>
              {t("common.cancel")}
            </Button>
            <StartButton more={more} data-autofocus onClick={() => onStart(remember)} />
          </div>
        </div>
      ) : (
        <div className="flex justify-end">
          <Button variant="secondary" data-autofocus onClick={onClose}>
            {t("common.close")}
          </Button>
        </div>
      )}
    </Dialog>
  );
}
