import type { TFunction } from "i18next";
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
import { useShown } from "./part";
import { useExport } from "./useExport";

export const pieceTitle = (t: TFunction, { title, number }: Piece) =>
  title ?? t("inside.piece", { number });

export const soundTitle = (t: TFunction, { name, number }: SoundInfo) =>
  name ?? t("inside.soundNumber", { number });

/**
 * "Export sounds and music…": every piece of music, and every sound as from
 * each sound card it is there for, as WAV files.
 */
export function useExportSounds(profile: Profile, { musicList, soundList }: Sounds) {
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
  const { button, result } = useExport(profile, {
    label: t("inside.exportSounds"),
    write: (dest, folder) => {
      // Not the name of the folder the level pictures go into.
      const own = `${folder} - Sounds and music`;
      return unwrap(commands.exportSounds(profile.id, variant, files, dest, own));
    },
    done: ({ files }) => t("inside.exportedSounds", { count: files }),
  });
  return { button: files.length > 0 && button, result };
}
