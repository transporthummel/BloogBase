import type { TFunction } from "i18next";
import { Music } from "lucide-react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type Piece,
  type Profile,
  type SoundInfo,
  type SoundName,
  type Sounds,
} from "../bindings";
import { unwrap } from "../ipc";
import en from "../locales/en.json";
import { useShown } from "./part";
import { useExport } from "./useExport";

export const pieceTitle = (t: TFunction, { title, number }: Piece) =>
  title ?? t("inside.piece", { number });

/** What the sounds of Keen 1-3 are called in their files, said plainly. */
const known = (name: string | null | undefined) => {
  const key = name?.toLowerCase() ?? "";
  return key in en.inside.soundNames ? (key as keyof typeof en.inside.soundNames) : null;
};

export const soundTitle = (t: TFunction, { name, number }: SoundInfo) => {
  const key = known(name);
  return key ? t(`inside.soundNames.${key}`) : (name ?? t("inside.soundNumber", { number }));
};

/** The name in the file, for those who know it, where the title is another. */
export const soundFileName = ({ name }: SoundInfo) => (known(name) ? name : null);

/**
 * "Sounds and music…": every piece of music, and every sound as from
 * each sound card it is there for, as WAV files.
 */
export function useExportSounds(profile: Profile, sounds?: Sounds) {
  const { musicList = [], soundList = [] } = sounds ?? {};
  const { t, i18n } = useTranslation();
  const variant = useShown(profile);
  const english = i18n.getFixedT("en");
  const card = (kind: "adlib" | "speaker", name: string): SoundName[] =>
    soundList
      .filter((s) => s[kind])
      .map((s) => ({
        kind,
        number: s.number,
        name: soundTitle(english, s),
        folder: `Sounds (${name})`,
      }));
  const files: SoundName[] = [
    ...musicList.map((piece) => ({
      kind: "music" as const,
      number: piece.number,
      name: pieceTitle(english, piece),
      folder: "Music",
    })),
    ...card("adlib", "AdLib"),
    ...card("speaker", "PC Speaker"),
  ];
  const run = useExport(profile, {
    // Keen 1-3 have no music.
    label: t(musicList.length > 0 ? "inside.exportSounds" : "inside.exportSoundsOnly"),
    icon: <Music className="size-4" />,
    write: (dest, folder) => {
      // Not the name of the folder the level pictures go into.
      const own = `${folder} - Sounds and music`;
      return unwrap(commands.exportSounds(profile.id, variant, files, dest, own));
    },
    done: ({ files }) => t("inside.exportedSounds", { count: files }),
  });
  return { ...run, item: files.length > 0 ? run.item : null };
}
