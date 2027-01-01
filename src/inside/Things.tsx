import { useState } from "react";
import { useTranslation } from "react-i18next";
import { type Places, type Profile, type Thing } from "../bindings";
import { Button } from "../ui/Button";
import { thingName } from "./exportThings";
import type { LevelView } from "./LevelMap";
import { useThings } from "./useThings";

type Counts = Pick<Places, "easy" | "normal" | "hard">;

function total(places: Places[]): Counts {
  const sum = (key: keyof Counts) => places.reduce((n, p) => n + p[key], 0);
  return { easy: sum("easy"), normal: sum("normal"), hard: sum("hard") };
}

/** All enemies or items, with how many there are in the whole game. */
export function ThingList({ things }: { things: Thing[] }) {
  const { t } = useTranslation();
  return (
    <ul className="grid grid-cols-[repeat(auto-fill,minmax(17rem,1fr))] gap-2">
      {things.map((thing) => {
        const { easy, normal, hard } = total(thing.levels);
        return (
          <li
            key={`${thing.id} ${thing.look}`}
            className="flex items-center gap-3 rounded-lg border border-border bg-surface px-3 py-2"
          >
            <span className="flex size-16 shrink-0 items-center justify-center rounded bg-sprite p-1">
              {thing.image && (
                <img
                  src={thing.image}
                  alt=""
                  className="max-h-full max-w-full object-contain [image-rendering:pixelated] [zoom:2]"
                />
              )}
            </span>
            <span className="grid min-w-0">
              <span className="text-sm font-semibold">{thingName(t, thing)}</span>
              {thing.id === "drop" && (
                <span className="text-sm text-muted">{t("inside.things.dropRule")}</span>
              )}
              {thing.levels.length === 0 ? (
                <span className="text-sm text-muted">{t("inside.player")}</span>
              ) : (
                <>
                  <span className="text-sm text-muted">
                    {easy === hard
                      ? t("inside.thingCount", { count: hard })
                      : t("inside.thingCounts", { easy, normal, hard })}
                  </span>
                  <span className="text-xs text-muted">
                    {t("inside.thingLevels", { count: thing.levels.length })}
                  </span>
                </>
              )}
            </span>
          </li>
        );
      })}
    </ul>
  );
}

/** What there is in one level, small: on the difficulty it's shown on, else from easy to hard. */
export function LevelThings({
  profile,
  level,
  view,
}: {
  profile: Profile;
  level: number;
  view: LevelView;
}) {
  const { t } = useTranslation();
  // Stays for the levels next to it.
  const [named, setNamed] = useState(false);
  const things = useThings(profile);
  const { enemies = [], items = [] } = things.data ?? {};
  // Without Keen, who is in every level.
  const all = [...enemies, ...items].filter((thing) => thing.levels.length > 0);
  // Without pictures of the sprites there is no difficulty to choose.
  const difficulty = things.data?.sprites ? view : null;
  const here = all.flatMap((thing) => {
    const places = thing.levels.find((l) => l.level === level);
    // One that isn't there on this difficulty isn't "in this level".
    return places && (!difficulty || places[difficulty] > 0) ? [{ thing, places }] : [];
  });
  if (all.length === 0) return null;
  return (
    // As high in every level, so the arrows above stay put. In a low window the
    // named ones take the room they need and the dialog scrolls, not the list.
    <div
      className={`flex shrink-0 items-start gap-4 ${named ? "h-28 [@media(max-height:700px)]:h-auto" : "h-14"}`}
    >
      <ul
        aria-label={t("inside.inLevel")}
        className="flex max-h-full min-w-0 flex-1 flex-wrap content-start gap-x-4 gap-y-2 overflow-y-auto"
      >
        {here.map(({ thing, places }) => {
          const { easy, hard } = places;
          const name = thingName(t, thing);
          return (
            <li
              key={`${thing.id} ${thing.look}`}
              title={name}
              className="flex items-center gap-1.5 text-sm"
            >
              {thing.image && (
                <img
                  src={thing.image}
                  alt={named ? "" : name}
                  className="size-6 rounded-sm object-contain light:bg-sprite light:p-0.5 [image-rendering:pixelated]"
                />
              )}
              {(named || !thing.image) && <span>{name}</span>}
              <span className="text-muted">
                {difficulty
                  ? places[difficulty]
                  : easy === hard
                    ? hard
                    : t("inside.fromTo", { from: easy, to: hard })}
              </span>
            </li>
          );
        })}
      </ul>
      {here.some(({ thing }) => thing.image) && (
        <Button
          variant={named ? "secondary" : "ghost"}
          aria-pressed={named}
          onClick={() => setNamed(!named)}
        >
          {t("inside.showNames")}
        </Button>
      )}
    </div>
  );
}
