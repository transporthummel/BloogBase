import { FolderOutput } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "../ui/Button";

/** A remove dialog's offer to export the game or mod before it goes. */
export function ExportFirst({ onExport }: { onExport: () => void }) {
  const { t } = useTranslation();
  return (
    <div className="grid justify-items-start gap-2">
      <p className="text-sm text-muted">{t("export.firstHint")}</p>
      <Button variant="secondary" onClick={onExport}>
        <FolderOutput className="size-4" aria-hidden />
        {t("export.first")}
      </Button>
    </div>
  );
}
