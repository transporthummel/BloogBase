import { ChevronDown, FolderOutput } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Insight, Profile, Things } from "../bindings";
import { Menu } from "../ui/Menu";
import { useExportLevels } from "./exportLevels";
import { useExportSounds } from "./exportSounds";
import { useExportThings } from "./exportThings";
import { useThumbnails } from "./useThumbnails";

/** One menu for all that can be exported, beside `children`; below, what came of it. */
export function Exports({
  profile,
  insight,
  things,
  children,
}: {
  profile: Profile;
  insight: Insight;
  things?: Things;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const { thumbnails } = useThumbnails(profile);
  const levels = useExportLevels(profile, insight.levels);
  const pictures = useExportThings(profile, things);
  const sounds = useExportSounds(profile, insight.sounds ?? undefined);
  const items = [
    // Not where none can be drawn.
    insight.levels.length > 0 && thumbnails ? levels.item : null,
    pictures.item,
    sounds.item,
  ].filter((item) => item !== null);
  const exporting = levels.exporting || pictures.exporting || sounds.exporting;
  const label = t(exporting ? "export.exporting" : "inside.export");
  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-3">
        {children}
        {items.length > 0 && (
          <Menu
            label={label}
            items={items}
            trigger={
              <>
                <FolderOutput className="size-4" aria-hidden />
                {label}
                <ChevronDown className="size-4" aria-hidden />
              </>
            }
          />
        )}
      </div>
      {levels.result}
      {pictures.result}
      {sounds.result}
    </>
  );
}
