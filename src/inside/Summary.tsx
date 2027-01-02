import type { TFunction } from "i18next";
import {
  Gem,
  Ghost,
  Globe,
  Image,
  type LucideIcon,
  Map as MapIcon,
  Music,
  Palette,
  Volume2,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import type { Insight, LevelInfo, Profile, Things } from "../bindings";
import { WorldDetails } from "../profile/WorldDetails";
import { useActiveWorld, useWorlds } from "../profile/worlds";
import { Badge } from "../ui/Badge";
import { Card } from "../ui/Card";

/** How many levels there are, and of a mod how many are new or changed. */
function countLevels(t: TFunction, levels: LevelInfo[]): string {
  const count = levels.length;
  const fresh = levels.filter((l) => l.change === "new").length;
  const changed = levels.filter((l) => l.change === "changed").length;
  if (levels.every((l) => l.change === null)) return t("inside.levelCount", { count });
  if (fresh + changed === 0) return t("inside.noneNew", { count });
  if (fresh === count) return t("inside.allNew", { count });
  if (changed === count) return t("inside.allChanged", { count });
  if (changed === 0) return t("inside.someNew", { count, fresh, changed });
  if (fresh === 0) return t("inside.someChanged", { count, fresh, changed });
  return t("inside.newAndChanged", { count, fresh, changed });
}

/** What matters most, at a glance. */
export function Summary({
  profile,
  insight,
  things,
}: {
  profile: Profile;
  insight: Insight;
  things?: Things;
}) {
  const { t } = useTranslation();
  const definition = useWorlds(profile).data?.definition;
  const world = useActiveWorld(profile);
  const levels = insight.levels.filter((l) => l.kind === "level");
  const worldMap = insight.levels.find((l) => l.kind === "worldMap");
  // A game has nothing new to tell of, so it's how much there is of each.
  const counts = [
    [Ghost, "inside.enemyCount", things?.enemies.length],
    [Gem, "inside.itemCount", things?.items.length],
    [Volume2, "inside.soundCount", insight.sounds?.sounds.total],
    [Music, "inside.musicCount", insight.sounds?.music.total],
  ] as const;
  const levelCount = levels.length > 0 && countLevels(t, levels);
  // Leftovers and secrets among them, so they don't count as more to play.
  const offMap = levels.filter((l) => l.offMap).length;
  const all: [LucideIcon, string | false][] = [
    [
      MapIcon,
      levelCount && offMap > 0
        ? `${levelCount} (${t("inside.offMapCount", { count: offMap })})`
        : levelCount,
    ],
    [
      Globe,
      (worldMap?.change === "changed" || worldMap?.change === "new") && t("inside.newWorldMap"),
    ],
    [Image, !!insight.newTitle && t("inside.newTitle")],
    [Palette, !!insight.contents?.graphics && t("inside.newGraphics")],
    [Volume2, (!!insight.contents?.sound || !!insight.sounds?.music.own) && t("inside.newSound")],
  ];
  if (profile.modId === null)
    for (const [icon, key, count] of counts) all.push([icon, !!count && t(key, { count })]);
  const facts = all.filter(([, fact]) => !!fact);
  if (facts.length === 0) return null;
  return (
    <Card className="flex flex-wrap items-center gap-x-6 gap-y-2 p-5">
      {profile.levelPack && <Badge>{t("discover.kind.levelpack")}</Badge>}
      <ul className="flex flex-wrap gap-x-6 gap-y-2 text-sm font-semibold">
        {facts.map(([Icon, fact]) => (
          <li key={String(fact)} className="flex items-center gap-2">
            <Icon className="size-4 shrink-0" aria-hidden />
            {fact}
          </li>
        ))}
      </ul>
      {definition && world && (
        // Takes no room where a world has no details.
        <div className="w-full empty:hidden">
          <WorldDetails definition={definition} world={world} />
        </div>
      )}
    </Card>
  );
}
