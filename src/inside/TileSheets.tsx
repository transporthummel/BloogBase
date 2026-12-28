import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { commands, type Profile } from "../bindings";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { Loading } from "../ui/Loading";
import { Notice } from "../ui/Notice";
import { useShown } from "./part";

/** All tiles the levels are built from, background and foreground apart. */
export function TileSheets({ profile }: { profile: Profile }) {
  const { t } = useTranslation();
  const variant = useShown(profile);
  const tiles = useQuery({
    queryKey: ["insightTiles", profile.id, profile.installId, variant, profile.activeWorld],
    queryFn: () => unwrap(commands.insightTiles(profile.id, variant)),
    retry: false,
  });
  if (tiles.isError) return <Notice tone="error">{errorMessage(t, tiles.error)}</Notice>;
  if (!tiles.data) return <Loading />;
  const { background, foreground } = tiles.data;
  if (background.length === 0 && !foreground)
    return <p className="text-sm text-muted">{t("inside.noTiles")}</p>;
  return (
    <div className="flex flex-wrap gap-6">
      {background.map((src, i) => (
        <Sheet
          key={src}
          // Keen 1-3 have one kind only, some mods several sets of it.
          label={
            foreground
              ? t("inside.background")
              : background.length > 1
                ? t("inside.tileSet", { number: i + 1 })
                : t("inside.tiles")
          }
          src={src}
        />
      ))}
      {foreground && <Sheet label={t("inside.foreground")} src={foreground} />}
    </div>
  );
}

function Sheet({ label, src }: { label: string; src: string }) {
  return (
    <figure className="grid min-w-0 gap-2">
      <figcaption className="text-sm font-semibold">{label}</figcaption>
      <SheetImage label={label} src={src} />
    </figure>
  );
}

/** Scrolls where the sheet is bigger than there is room for. */
export function SheetImage({ label, src }: { label: string; src: string }) {
  return (
    <div
      role="group"
      aria-label={label}
      tabIndex={0}
      className="max-h-[70vh] w-fit max-w-full overflow-auto rounded-lg border border-border bg-surface-raised"
    >
      <img src={src} alt="" className="max-w-none [image-rendering:pixelated]" />
    </div>
  );
}
