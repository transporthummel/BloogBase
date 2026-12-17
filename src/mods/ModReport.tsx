import { useTranslation } from "react-i18next";
import { REPO_URL } from "../about/About";
import { commands } from "../bindings";
import { unwrap } from "../ipc";
import { ReportDialog } from "../ui/ReportDialog";

/** The title of an issue or email about a mod that doesn't start. */
function modReportTitle(name: string) {
  return `Mod doesn't start: ${name}`;
}

/** What a report about a mod that doesn't start needs, to copy into a new issue or email. */
export function ModReportDialog({
  profileId,
  name,
  onClose,
}: {
  profileId: string;
  name: string;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  return (
    <ReportDialog
      title={t("modReport.title", { name })}
      hint={t("modReport.hint")}
      paste={t("modReport.paste")}
      queryKey={["modReport", profileId]}
      load={() => unwrap(commands.modReport(profileId))}
      issueUrl={`${REPO_URL}/issues/new?title=${encodeURIComponent(modReportTitle(name))}`}
      mailSubject={`BloogBase: ${modReportTitle(name)}`}
      onClose={onClose}
    />
  );
}
