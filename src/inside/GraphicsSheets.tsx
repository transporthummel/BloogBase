import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { commands, type Profile } from "../bindings";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { Loading } from "../ui/Loading";
import { Notice } from "../ui/Notice";
import { useShown } from "./part";
import { SheetImage } from "./TileSheets";

/** The sprites or pictures of a game, or those a mod has of its own. */
export function GraphicsSheets({
  profile,
  kind,
  label,
}: {
  profile: Profile;
  kind: "sprites" | "pictures";
  label: string;
}) {
  const { t } = useTranslation();
  const variant = useShown(profile);
  const graphics = useQuery({
    queryKey: ["insightGraphics", profile.id, profile.installId, variant, profile.activeWorld],
    queryFn: () => unwrap(commands.insightGraphics(profile.id, variant)),
    retry: false,
  });
  if (graphics.isError) return <Notice tone="error">{errorMessage(t, graphics.error)}</Notice>;
  if (!graphics.data) return <Loading />;
  const sheet = graphics.data[kind];
  if (!sheet) return <p className="text-sm text-muted">{t("inside.noGraphics")}</p>;
  return (
    <>
      {sheet.compared && (
        <p className="text-sm text-muted">
          {sheet.shown === 0
            ? t("inside.graphicsSame")
            : t("inside.graphicsOwn", { count: sheet.total, own: sheet.shown })}
        </p>
      )}
      {sheet.image && <SheetImage label={label} src={sheet.image} />}
    </>
  );
}
