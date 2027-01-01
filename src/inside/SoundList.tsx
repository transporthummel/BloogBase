import { convertFileSrc } from "@tauri-apps/api/core";
import type { TFunction } from "i18next";
import { LoaderCircle, Pause, Play, Volume2, X } from "lucide-react";
import { type ReactNode, useEffect, useReducer, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type Piece,
  type Profile,
  type SoundInfo,
  type SoundKind,
  type Sounds,
} from "../bindings";
import { Chip } from "../discover/Filters";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { useProfiles } from "../library/queries";
import { formatDuration } from "../profile/captures";
import { PageFooter } from "../shell/PageFooter";
import { Button } from "../ui/Button";
import { Disclosure } from "../ui/Disclosure";
import { Notice } from "../ui/Notice";
import { anyNamed, pieceTitle, soundFileName, soundTitle } from "./exportSounds";
import { useShown } from "./part";
import { SoundPlayer } from "./player";

/** A player that ends with the page, and when a game starts. */
function usePlayer() {
  const [, changed] = useReducer((n: number) => n + 1, 0);
  const [player] = useState(() => new SoundPlayer(changed));
  useEffect(() => () => player.destroy(), [player]);
  const running = useProfiles().data?.some((p) => p.running) ?? false;
  useEffect(() => {
    if (running) player.stop();
  }, [running, player]);
  // The position moves along.
  const { playing } = player;
  useEffect(() => {
    if (!playing) return;
    const timer = setInterval(changed, 200);
    return () => clearInterval(timer);
  }, [playing]);
  return player;
}

/**
 * The mod's own and the game's apart, in this order, where there are both;
 * else one list named `label`.
 */
function Groups<T extends { own?: boolean | null }>({
  list,
  label,
  className,
  children,
}: {
  list: T[];
  label: string;
  className: string;
  children: (item: T) => ReactNode;
}) {
  const { t } = useTranslation();
  const own = list.filter((l) => l.own);
  if (own.length === 0 || own.length === list.length)
    return (
      <ul className={className} aria-label={label}>
        {list.map(children)}
      </ul>
    );
  const groups = [
    [t("inside.fromMod"), own],
    [t("inside.fromGame"), list.filter((l) => !l.own)],
  ] as const;
  return groups.map(([name, items], i) => (
    <div key={name} className={`grid gap-2 ${i > 0 ? "mt-4" : ""}`}>
      <p aria-hidden className="text-sm font-semibold">
        {name}
      </p>
      <ul className={className} aria-label={`${label}: ${name}`}>
        {items.map(children)}
      </ul>
    </div>
  ));
}

/** The music and sounds of a game or mod, to listen to. */
export function SoundList({ profile, sounds }: { profile: Profile; sounds: Sounds }) {
  const { t } = useTranslation();
  const player = usePlayer();
  const variant = useShown(profile);
  const { musicList, soundList } = sounds;
  const both = soundList.some((s) => s.adlib) && soundList.some((s) => s.speaker);
  const [chosen, setChosen] = useState<"adlib" | "speaker">("adlib");
  const kind = both || soundList.some((s) => s[chosen]) ? chosen : "speaker";
  const play = (kind: SoundKind, number: number) => {
    void player.play(
      `${kind} ${number}`,
      async () =>
        convertFileSrc(await unwrap(commands.insightSound(profile.id, variant, kind, number))),
      // As in the games.
      kind === "music",
    );
  };
  // Folded where a mod has none of its own, and where there is nothing to
  // choose by but numbers.
  const open = anyNamed(soundList) && (!profile.modId || soundList.some((s) => s.own));
  // Beside what was to be played.
  const error = (name: string) =>
    player.failed === name && <Notice tone="error">{errorMessage(t, player.error)}</Notice>;
  const song = musicList.find((piece) => player.current === `music ${piece.number}`);
  return (
    <>
      {song && <NowPlaying title={pieceTitle(t, song)} seconds={song.seconds} player={player} />}
      {musicList.length > 0 && (
        <Groups
          list={musicList}
          className="grid grid-cols-[repeat(auto-fill,minmax(min(20rem,100%),1fr))] gap-2"
          label={t("settings.music")}
        >
          {(piece) => (
            <MusicRow
              key={piece.number}
              piece={piece}
              player={player}
              onPlay={() => play("music", piece.number)}
              error={error(`music ${piece.number}`)}
            />
          )}
        </Groups>
      )}
      {soundList.length > 0 && (
        <Disclosure title={t("inside.listen")} level={3} defaultOpen={open}>
          {both && (
            <div
              role="group"
              aria-label={t("inside.soundCard")}
              className="flex flex-wrap items-center gap-2"
            >
              <span aria-hidden className="text-sm text-muted">
                {t("inside.soundCard")}
              </span>
              <Chip on={kind === "adlib"} onClick={() => setChosen("adlib")}>
                {t("inside.adlib")}
              </Chip>
              <Chip on={kind === "speaker"} onClick={() => setChosen("speaker")}>
                {t("inside.speaker")}
              </Chip>
            </div>
          )}
          <Groups
            list={soundList}
            label={t("inside.soundOnly")}
            className="grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-2"
          >
            {(sound) => (
              // As high as the others in its row, where one has a longer name.
              <li key={sound.number} className="flex flex-col gap-1">
                <SoundButton
                  sound={sound}
                  playing={player.current === `${kind} ${sound.number}` && player.playing}
                  silent={!sound[kind]}
                  onPlay={() => play(kind, sound.number)}
                />
                {error(`${kind} ${sound.number}`)}
              </li>
            )}
          </Groups>
        </Disclosure>
      )}
    </>
  );
}

/** Where in Keen 1-3 a piece plays, with what the author wrote beside it. */
function levelsOf(t: TFunction, { levels }: Piece) {
  return levels
    .map(({ level, note }) => {
      const name =
        level === 80
          ? t("inside.worldMap")
          : level === 81
            ? t("inside.ending")
            : level === 90
              ? t("inside.titleAndMenus")
              : t("inside.level", { number: level });
      return note ? `${name} (${note})` : name;
    })
    .join(" · ");
}

const playClass =
  "flex size-9 shrink-0 items-center justify-center rounded-lg border border-border bg-surface-raised shadow-key transition hover:border-muted active:translate-y-px active:shadow-key-down active:duration-0";

function MusicRow({
  piece,
  player,
  onPlay,
  error,
}: {
  piece: Piece;
  player: SoundPlayer;
  onPlay: () => void;
  error: ReactNode;
}) {
  const { t } = useTranslation();
  const title = pieceTitle(t, piece);
  const current = player.current === `music ${piece.number}`;
  const playing = current && player.playing;
  const Icon = current && player.loading ? LoaderCircle : playing ? Pause : Play;
  const levels = levelsOf(t, piece);
  return (
    <li className="flex flex-wrap items-center gap-3 rounded-lg border border-border bg-surface px-3 py-2">
      <button
        type="button"
        aria-label={t(playing ? "inside.pauseSound" : "inside.playSound", { name: title })}
        onClick={() => (current && !player.loading ? player.toggle() : onPlay())}
        className={playClass}
      >
        <Icon
          className={`size-4 ${Icon === LoaderCircle ? "animate-spin motion-reduce:animate-none" : ""}`}
          aria-hidden
        />
      </button>
      <span className="grid min-w-0 flex-1">
        <span className="text-sm font-semibold break-words">{title}</span>
        {levels && <span className="text-xs text-muted">{levels}</span>}
        {current && !player.loading && (
          <input
            type="range"
            min={0}
            max={player.duration}
            step="any"
            value={player.time}
            onChange={(e) => player.seek(Number(e.target.value))}
            aria-label={t("videos.position")}
            className="mt-1 w-full accent-accent"
          />
        )}
      </span>
      <span className="text-sm text-muted tabular-nums">
        {current && !player.loading && `${formatDuration(Math.floor(player.time))} / `}
        {formatDuration(piece.seconds)}
      </span>
      {error && <div className="basis-full">{error}</div>}
    </li>
  );
}

/**
 * The music playing, at the bottom of the window: it goes on and on, and its
 * row may be far out of sight.
 */
function NowPlaying({
  title,
  seconds,
  player,
}: {
  title: string;
  seconds: number;
  player: SoundPlayer;
}) {
  const { t } = useTranslation();
  const Icon = player.loading ? LoaderCircle : player.playing ? Pause : Play;
  return (
    <PageFooter>
      <section aria-label={t("inside.nowPlaying")} className="border-t border-border bg-surface">
        {/* Lined up with the page content above. */}
        <div className="mx-auto flex max-w-7xl items-center gap-3 px-6 py-2 xl:px-8">
          <button
            type="button"
            aria-label={t(player.playing ? "inside.pauseSound" : "inside.playSound", {
              name: title,
            })}
            disabled={player.loading}
            onClick={() => player.toggle()}
            className={playClass}
          >
            <Icon
              className={`size-4 ${player.loading ? "animate-spin motion-reduce:animate-none" : ""}`}
              aria-hidden
            />
          </button>
          <span className="min-w-0 flex-1 truncate text-sm font-semibold">{title}</span>
          <span className="text-sm text-muted tabular-nums">
            {formatDuration(Math.floor(player.time))} / {formatDuration(seconds)}
          </span>
          <Button
            variant="ghost"
            className="px-2!"
            aria-label={t("inside.stopMusic")}
            title={t("inside.stopMusic")}
            onClick={() => player.stop()}
          >
            <X className="size-4" aria-hidden />
          </Button>
        </div>
      </section>
    </PageFooter>
  );
}

function SoundButton({
  sound,
  playing,
  silent,
  onPlay,
}: {
  sound: SoundInfo;
  playing: boolean;
  /** Nothing to hear of it on the chosen card. */
  silent: boolean;
  onPlay: () => void;
}) {
  const { t } = useTranslation();
  const name = soundTitle(t, sound);
  const fileName = soundFileName(sound);
  return (
    <button
      type="button"
      onClick={onPlay}
      disabled={silent}
      aria-label={t("inside.playSound", { name })}
      title={silent ? t("inside.silent") : undefined}
      className="flex grow items-center gap-2 rounded-lg border border-border bg-surface px-3 py-2 text-left text-sm transition hover:border-muted hover:bg-surface-raised disabled:pointer-events-none disabled:opacity-50"
    >
      {playing ? (
        <Volume2 className="size-4 shrink-0 text-accent" aria-hidden />
      ) : (
        <Play className="size-4 shrink-0" aria-hidden />
      )}
      <span className="grid min-w-0 flex-1">
        <span className="break-words">{name}</span>
        {fileName && <span className="truncate text-xs text-muted">{fileName}</span>}
      </span>
    </button>
  );
}
