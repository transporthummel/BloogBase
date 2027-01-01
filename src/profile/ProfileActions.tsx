import { useMutation, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import {
  ArrowLeftRight,
  Bug,
  ChevronDown,
  ChevronRight,
  CircleAlert,
  FileArchive,
  FolderOpen,
  FolderOutput,
  Keyboard,
  MonitorCog,
  PackageOpen,
  Pencil,
  RefreshCw,
  Save,
  SaveOff,
  Trash2,
} from "lucide-react";
import { type ReactElement, type ReactNode, useId, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import {
  commands,
  type Firing,
  type Game,
  type Install,
  type Mod,
  type Profile,
  type QuickSave,
  type WorldStart,
} from "../bindings";
import { errorMessage } from "../errors";
import { unwrap } from "../ipc";
import { keysContext } from "../platform";
import { forgetRemovedCovers } from "../library/covers";
import { installsKey, modsKey, profilesKey, useInstalls } from "../library/queries";
import { AddModDialog } from "../mods/AddModDialog";
import { SuggestToIndex } from "../mods/KeenwikiImport";
import { ModReportDialog } from "../mods/ModReport";
import { IndexModUpdate, ModUpdate } from "../mods/ModUpdate";
import { checksKeenwiki, useModUpdateCheck } from "../mods/modUpdateCheck";
import { WhyExactVersion } from "../mods/OtherVersion";
import { useOwnedVersions } from "../mods/ownedVersions";
import { RemoveModDialog } from "../mods/RemoveModDialog";
import { RenameModDialog } from "../mods/RenameModDialog";
import { useUpdatingMods } from "../jobs/queries";
import { InstallRuntimeButton } from "../runtime/InstallRuntimeButton";
import { useRuntimeStatus } from "../runtime/queries";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { Menu, type MenuItem } from "../ui/Menu";
import { Notice } from "../ui/Notice";
import { PlayButton } from "../ui/PlayButton";
import { SplitButton } from "../ui/SplitButton";
import { oneButtonFiringKey, profileFiringKey } from "./firing";
import { profileQuickSaveKey, quickSaveAvailable } from "./quicksave";
import { ExportDialog } from "./ExportDialog";
import { GetGame } from "./GetGame";
import { NewLevelsDialog } from "./NewLevelsDialog";
import { RemoveGameDialog } from "./RemoveGameDialog";
import { type OtherVersions, usePlayChoices } from "./playChoices";
import {
  byVersion,
  currentGameVersion,
  isPrerelease,
  recommendedVersion,
  versionsInTurn,
} from "../library/gameVersions";

/** A game's versions on its page: all of them, this one too. */
export type PageVersions = OtherVersions & { current: Profile };

type Open =
  | "removing"
  | "renaming"
  | "replacing"
  | "reporting"
  | "picking"
  | "exporting"
  /** What "Play new levels" does, to read again. */
  | "newLevels"
  /** From the remove dialog, which comes back after it. */
  | "exportingFirst"
  | null;

/** Play, the More menu with its dialogs, and what the player should know before playing. */
export function ProfileActions({
  profile,
  game,
  mod,
  canPlay,
  onPlay,
  modCount,
  versions,
}: {
  profile: Profile;
  game?: Game;
  mod?: Mod;
  canPlay: boolean;
  /**
   * With the world to play, for a mod that keeps worlds, or a variant;
   * `onlyNew` for a level pack's new levels alone.
   */
  onPlay: (world: WorldStart | null, variant?: string, onlyNew?: boolean) => void;
  /** For a game: the mods played on it. */
  modCount: number;
  /** A game's versions, where it has more than one: the arrow starts the others. */
  versions?: PageVersions;
}) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [open, setOpen] = useState<Open>(null);
  const close = () => setOpen(null);
  const openFolder = useMutation({
    mutationFn: (of: { modId: string } | { installId: string }) =>
      unwrap(
        "modId" in of ? commands.openModFolder(of.modId) : commands.openGameFolder(of.installId),
      ),
  });
  const installs = useQuery({
    // Under the installs key, so it follows changes to the library.
    queryKey: [...installsKey, "mod", profile.modId],
    queryFn: () => unwrap(commands.modInstalls(profile.modId!)),
    enabled: profile.modId !== null,
  });
  const runtime = useRuntimeStatus();
  // No DOSBox to start it with; until the status is known, nothing to say.
  const noDosbox = !!runtime.data && !runtime.data.active;
  const blocked = profile.missingGame !== null || noDosbox;
  // Its update is swapping the files: Play waits for it.
  const updating = useUpdatingMods().has(profile.modId ?? "");
  const check = useModUpdateCheck(mod);
  // As the Versions tab lists them, this page's left out.
  const others = versions
    ? versionsInTurn(versions.profiles, game, profile, versions.current).slice(1)
    : [];
  const choices = usePlayChoices(profile, onPlay, {
    versions: versions && { ...versions, profiles: others },
  });
  // One-button firing works in version 1.31 for every mod (`firing.rs`):
  // whether this one can go on a copy of it.
  const firingInstall =
    profile.modId !== null &&
    !!installs.data?.some((i) => i.versionId === `${profile.gameId}-1.31`);
  // A KeenWiki mod's page may have a newer version; the index's shows by itself.
  const checkable = checksKeenwiki(mod);

  const actions: MenuItem[] = [];
  if (mod && installs.data && installs.data.length > 1)
    actions.push({
      label: t("profile.playOn"),
      icon: <ArrowLeftRight className="size-4" />,
      onSelect: () => setOpen("picking"),
      disabled: profile.running,
    });
  if (mod) {
    actions.push({
      label: t("profile.openModFolder"),
      icon: <FolderOpen className="size-4" />,
      onSelect: () => openFolder.mutate({ modId: mod.id }),
    });
    if (checkable)
      actions.push({
        label: t("modUpdate.check"),
        icon: <RefreshCw className="size-4" />,
        onSelect: () => check.mutate(),
        disabled: check.isPending,
      });
    // One from the index takes its name and updates from it; other files of it go alongside.
    if (!mod.indexId)
      actions.push(
        {
          label: t("profile.renameMod"),
          icon: <Pencil className="size-4" />,
          onSelect: () => setOpen("renaming"),
        },
        {
          label: t("profile.replaceMod"),
          icon: <FileArchive className="size-4" />,
          onSelect: () => setOpen("replacing"),
          disabled: profile.running,
        },
      );
    // Right after a first start that went wrong, the game's end offers it too.
    if (profile.sessionCount > 0)
      actions.push({
        label: t("modReport.button"),
        icon: <Bug className="size-4" />,
        onSelect: () => setOpen("reporting"),
      });
  }
  // A game's own files: the full game, shareware episode or demo.
  if (profile.modId === null && profile.installId != null) {
    const installId = profile.installId;
    actions.push({
      label: t("profile.openGameFolder"),
      icon: <FolderOpen className="size-4" />,
      onSelect: () => openFolder.mutate({ installId }),
    });
  }
  // A folder that plays without BloogBase, saves and all.
  actions.push({
    label: t("profile.export"),
    icon: <FolderOutput className="size-4" />,
    onSelect: () => setOpen("exporting"),
    disabled: profile.running,
  });
  actions.push({
    // It asks first, as Export does.
    label: t("profile.removeEllipsis"),
    icon: <Trash2 className="size-4" />,
    onSelect: () => setOpen("removing"),
    disabled: profile.running,
    danger: true,
    separated: true,
  });

  return (
    <div className="grid gap-3">
      {/* Wraps in a narrow hero (800 px window, split button) rather than clip "Options". */}
      <div className="flex flex-wrap items-stretch gap-2">
        {profile.missingGame !== null ? (
          // What to do about it, rather than a Play that can't, as on the card.
          <GetGame
            profile={profile}
            game={game}
            variant="primary"
            className="min-w-44 px-8 py-3 text-base"
          />
        ) : choices.split && !blocked && !profile.running && !updating ? (
          <SplitButton
            onClick={choices.split.play}
            disabled={!canPlay}
            // min-w-40: with its menu half and "Options" beside it, the row
            // fits the hero's text column from 1024 px up.
            className="min-w-40 px-6 py-3 text-base"
            menuLabel={t(`${choices.split.kind}.more`)}
            items={choices.split.items}
          >
            {choices.split.label}
          </SplitButton>
        ) : (
          <PlayButton
            onClick={() => (profile.worlds ? choices.newWorld() : onPlay(null))}
            disabled={!canPlay || profile.running || updating || blocked}
            // Red while something is missing: the notice below says what.
            variant={blocked ? "danger" : "primary"}
            className={`min-w-44 px-8 py-3 text-base ${blocked ? "disabled:opacity-100" : ""}`}
          >
            {noDosbox
              ? t("runtime.missing")
              : updating
                ? t("library.updating")
                : profile.running
                  ? t("library.running")
                  : profile.worlds
                    ? choices.newLabel
                    : t("library.play")}
          </PlayButton>
        )}
        <Menu
          label={t("profile.more")}
          trigger={
            <>
              {t("profile.more")}
              <ChevronDown className="size-4" aria-hidden />
            </>
          }
          className="px-4 text-base"
          items={actions}
        />
      </div>
      {profile.missingGame === null && (
        <Link
          to="/profiles/$profileId/inside"
          params={{ profileId: profile.id }}
          title={t("inside.what")}
          // Small and without a fill: a button, but far behind Play.
          className="inline-flex w-fit items-center gap-2 rounded-lg border border-border px-3 py-1.5 text-sm font-semibold transition hover:border-muted hover:bg-surface-raised active:translate-y-px active:duration-0"
        >
          <PackageOpen className="size-4 text-muted" aria-hidden />
          {t("inside.title")}
          <ChevronRight className="-mr-1 size-4 text-muted" aria-hidden />
        </Link>
      )}
      {choices.split?.kind === "newLevels" && profile.newLevels && !blocked && (
        <p className="text-sm text-muted">
          {/* Keen 4-6 mark nothing done: one level plays on its own. */}
          {t(profile.newLevels.oneLevel ? "newLevels.hintLevel" : "newLevels.hint", {
            button: choices.split.label,
            count: profile.newLevels.levels.length,
          })}
          {/* Keen 4-6's dialog says it all on every start. */}
          {!profile.newLevels.oneLevel && (
            <>
              {" "}
              <button
                type="button"
                className="cursor-pointer text-ink underline underline-offset-2"
                onClick={() => setOpen("newLevels")}
              >
                {t("newLevels.details")}
              </button>
            </>
          )}
        </p>
      )}
      {profile.missingGame != null && (
        <MissingGame profile={profile} missingGame={profile.missingGame} game={game} />
      )}
      {noDosbox && (
        <div className="grid justify-items-start gap-2">
          <Missing>{t("runtime.missingHint")}</Missing>
          {runtime.data?.downloadAvailable ? (
            <InstallRuntimeButton
              label={t("runtime.install", { version: runtime.data.pinnedVersion })}
            />
          ) : (
            <p className="text-sm">{t("errors.unsupportedPlatform")}</p>
          )}
        </div>
      )}
      {checkable && <ModUpdate mod={mod} check={check} disabled={profile.running} />}
      {mod?.indexId && <IndexModUpdate mod={mod} />}
      {mod?.source === "keenwiki" && !mod.indexId && (
        <p className="text-sm">
          <SuggestToIndex modId={mod.id} />
        </p>
      )}
      <KeyNotes
        profileId={profile.id}
        mod={profile.modId !== null}
        game={game}
        versions={versions}
        onPickVersion={firingInstall && !profile.running ? () => setOpen("picking") : undefined}
        // Nothing to press yet while the game is missing.
        quickSave={profile.missingGame === null}
      />
      <MachineNote profileId={profile.id} />
      {openFolder.error && <Notice tone="error">{errorMessage(t, openFolder.error)}</Notice>}

      {open === "removing" && profile.modId === null && profile.installId != null && (
        <RemoveGameDialog
          profile={profile}
          installId={profile.installId}
          modCount={modCount}
          version={versions?.labels.get(profile.id)}
          others={versions && { profiles: others, labels: versions.labels }}
          onClose={close}
          onExport={() => setOpen("exportingFirst")}
          onRemoved={() => {
            forgetRemovedCovers(queryClient);
            queryClient.invalidateQueries({ queryKey: modsKey });
            queryClient.invalidateQueries({ queryKey: installsKey });
            // On to the game's version current now, if one is left.
            const next =
              others.length > 0
                ? currentGameVersion([...others].sort(byVersion(game)), game)
                : undefined;
            if (next) navigate({ to: "/profiles/$profileId", params: { profileId: next.id } });
            else navigate({ to: "/" });
          }}
        />
      )}
      {open === "removing" && profile.modId != null && (
        <RemoveModDialog
          profile={{ ...profile, modId: profile.modId }}
          onClose={close}
          onExport={() => setOpen("exportingFirst")}
          onRemoved={() => {
            // With the mods played over it, removed with it.
            forgetRemovedCovers(queryClient);
            queryClient.invalidateQueries({ queryKey: modsKey });
            navigate({ to: "/" });
          }}
        />
      )}
      {choices.dialog}
      {open === "newLevels" && profile.newLevels && (
        <NewLevelsDialog newLevels={profile.newLevels} onClose={close} />
      )}
      {open === "exporting" && (
        <ExportDialog
          profile={profile}
          version={versions?.labels.get(profile.id)}
          onClose={close}
        />
      )}
      {open === "exportingFirst" && (
        <ExportDialog
          profile={profile}
          version={versions?.labels.get(profile.id)}
          onClose={() => setOpen("removing")}
        />
      )}
      {open === "reporting" && (
        <ModReportDialog profileId={profile.id} name={profile.label} onClose={close} />
      )}
      {open === "renaming" && mod && <RenameModDialog mod={mod} onClose={close} />}
      {open === "replacing" && mod && (
        <AddModDialog
          replacing={mod.id}
          onClose={close}
          onInstalled={() => {
            close();
            queryClient.invalidateQueries({ queryKey: profilesKey });
          }}
        />
      )}
      {open === "picking" && mod && profile.installId != null && installs.data && (
        <GamePicker
          modId={mod.id}
          installId={profile.installId}
          installs={installs.data}
          game={game}
          disabled={profile.running}
          onClose={close}
        />
      )}
    </div>
  );
}

/** Why Play is red: something it needs isn't there yet. */
function Missing({ children }: { children: ReactNode }) {
  return (
    <p role="status" className="flex items-start gap-1.5 text-sm text-muted">
      <CircleAlert className="mt-0.5 size-4 shrink-0 text-danger" aria-hidden />
      <span>{children}</span>
    </p>
  );
}

/** What a mod waits for, and where to get it. */
function MissingGame({
  profile,
  missingGame,
  game,
}: {
  profile: Profile;
  missingGame: string;
  game?: Game;
}) {
  const { t } = useTranslation();
  // A copy of another version: say which, and why it won't do.
  const requires = profile.missingVersions;
  const yours = useOwnedVersions(profile.gameId, game);
  return (
    <Missing>
      {t("mods.waitingHint", {
        game: missingGame,
        yours,
        context: yours && requires.length > 0 ? "otherVersion" : undefined,
      })}
      {yours && requires.length > 0 && (
        <>
          {" "}
          <WhyExactVersion requires={requires} />
        </>
      )}
    </Missing>
  );
}

/** Which copy of the game a mod plays on, when more than one fits. */
function GamePicker({
  modId,
  installId,
  installs,
  game,
  disabled,
  onClose,
}: {
  modId: string;
  installId: string;
  installs: Install[];
  game?: Game;
  disabled: boolean;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const change = useMutation({
    mutationFn: (id: string) => unwrap(commands.setModInstall(modId, id)),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: profilesKey });
      queryClient.invalidateQueries({ queryKey: profileFiringKey(modId) });
      queryClient.invalidateQueries({ queryKey: profileQuickSaveKey(modId) });
    },
  });
  const versionLabel = (versionId: string | null) =>
    game?.versions.find((v) => v.id === versionId)?.label ?? t("library.unknownVersion");

  return (
    <Dialog title={t("mods.playOn")} onClose={onClose}>
      <select
        aria-label={t("mods.playOn")}
        data-autofocus
        className="min-w-0 truncate rounded-lg border border-border bg-surface-raised px-2 py-1.5 text-sm"
        value={installId}
        disabled={disabled || change.isPending}
        onChange={(e) => change.mutate(e.target.value)}
      >
        {installs.map((i) => (
          <option key={i.id} value={i.id}>
            {game?.shortTitle ?? i.label} ({versionLabel(i.versionId ?? null)})
          </option>
        ))}
      </select>
      <p className="text-sm text-muted">{t("mods.changeGameHint")}</p>
      {change.error && <Notice tone="error">{errorMessage(t, change.error)}</Notice>}
      <div className="flex justify-end">
        <Button variant="secondary" onClick={onClose}>
          {t("common.close")}
        </Button>
      </div>
    </Dialog>
  );
}

/**
 * For a version of a game without something: the version in the library that
 * has it, the recommended one first, never a demo or beta. `statusQuery` asks
 * for a version's status, `works` judges it; asked only while `enabled`.
 */
function useWorkingVersion<S>({
  profileId,
  game,
  versions,
  enabled,
  statusQuery,
  works,
}: {
  profileId: string;
  game?: Game;
  versions?: PageVersions;
  enabled: boolean;
  statusQuery: (profileId: string) => { queryKey: readonly string[]; queryFn: () => Promise<S> };
  works: (status: S | undefined) => boolean;
}) {
  const best = versions && recommendedVersion(versions.profiles, game);
  const others = (versions?.profiles ?? [])
    .filter((p) => p.id !== profileId && !isPrerelease(game, p))
    .sort((a, b) => Number(b === best) - Number(a === best));
  const statuses = useQueries({
    queries: others.map((p) => ({ ...statusQuery(p.id), enabled })),
  });
  if (!enabled) return undefined;
  // Waits for those before it, so the link doesn't change under the player.
  const at = statuses.findIndex((q) => q.isPending || works(q.data));
  if (at < 0 || !works(statuses[at].data)) return undefined;
  const label = versions?.labels.get(others[at].id);
  return label ? { id: others[at].id, label } : undefined;
}

const noteLink = "cursor-pointer text-ink underline underline-offset-2";

/** "It works in v1.31.", after a note that something doesn't work here; `link` goes there. */
function WorksIn({
  version,
  link,
  both = false,
}: {
  version: string;
  link: ReactElement;
  both?: boolean;
}) {
  return (
    <>
      {" "}
      <Trans
        i18nKey={both ? "profile.bothWorkIn" : "profile.worksIn"}
        values={{ version }}
        components={{ v: link }}
      />
    </>
  );
}

function VersionLink({ profileId, children }: { profileId: string; children?: ReactNode }) {
  return (
    <Link to="/profiles/$profileId" params={{ profileId }} className={noteLink}>
      {children}
    </Link>
  );
}

const quickSaveQuery = (profileId: string) => ({
  queryKey: profileQuickSaveKey(profileId),
  queryFn: () => unwrap(commands.profileQuicksave(profileId)),
});

const firingQuery = (profileId: string) => ({
  queryKey: profileFiringKey(profileId),
  queryFn: () => unwrap(commands.profileFiring(profileId)),
});

const firingAvailable = (s: Firing | null | undefined) => s === "patchable" || s === "builtIn";

/**
 * What the keys do here: one-button firing and quicksave, in one line for a
 * version that has neither where another has both.
 */
function KeyNotes({
  quickSave,
  onPickVersion,
  ...of
}: {
  profileId: string;
  mod: boolean;
  game?: Game;
  versions?: PageVersions;
  onPickVersion?: () => void;
  quickSave: boolean;
}) {
  const { t } = useTranslation();
  const firing = useFiringElsewhere(of);
  const saving = useQuickSaveElsewhere(of);
  if (quickSave && firing && firing.id === saving?.id)
    return (
      <p className="flex items-start gap-1.5 text-sm text-muted">
        <Keyboard className="mt-0.5 size-4 shrink-0" aria-hidden />
        <span>
          {t("profile.firing.neitherGame")}
          <WorksIn version={firing.label} link={<VersionLink profileId={firing.id} />} both />
        </span>
      </p>
    );
  return (
    <>
      <FiringNote {...of} onPickVersion={onPickVersion} />
      {quickSave && <QuickSaveNote {...of} />}
    </>
  );
}

type NoteOf = { profileId: string; mod: boolean; game?: Game; versions?: PageVersions };

/** The version of a game in the library that has one-button firing, where this one doesn't. */
function useFiringElsewhere({ profileId, mod, game, versions }: NoteOf) {
  const enabled = useQuery({
    queryKey: oneButtonFiringKey,
    queryFn: () => unwrap(commands.oneButtonFiring()),
  });
  const s = useQuery(firingQuery(profileId)).data;
  return useWorkingVersion({
    profileId,
    game,
    versions,
    enabled: s === "otherVersion" && !mod && !!enabled.data,
    statusQuery: firingQuery,
    works: firingAvailable,
  });
}

/** The same for quicksave. */
function useQuickSaveElsewhere({ profileId, mod, game, versions }: NoteOf) {
  const s = useQuery(quickSaveQuery(profileId)).data;
  return useWorkingVersion({
    profileId,
    game,
    versions,
    enabled: s === "otherVersion" && !mod,
    statusQuery: quickSaveQuery,
    works: quickSaveAvailable,
  });
}

/** How Keen 1-3 shoot here, where it isn't the usual Ctrl and Alt or can't be changed. */
function FiringNote({
  profileId,
  mod,
  game,
  versions,
  onPickVersion,
}: {
  profileId: string;
  mod: boolean;
  game?: Game;
  versions?: PageVersions;
  /** For a mod that can go on version 1.31: picks the copy it's played on. */
  onPickVersion?: () => void;
}) {
  const { t } = useTranslation();
  const enabled = useQuery({
    queryKey: oneButtonFiringKey,
    queryFn: () => unwrap(commands.oneButtonFiring()),
  });
  const s = useQuery(firingQuery(profileId)).data;
  const working = useFiringElsewhere({ profileId, mod, game, versions });
  const installs = useInstalls().data;
  // The copy to play the mod on is still to get, from Discover.
  const missing = !!game && !!installs?.every((i) => i.versionId !== `${game.id}-1.31`);
  // A mod's own one-button firing is worth knowing even with the setting off.
  if (!s || (s !== "builtIn" && !enabled.data)) return null;
  return (
    <p className="flex items-start gap-1.5 text-sm text-muted">
      <Keyboard className="mt-0.5 size-4 shrink-0" aria-hidden />
      <span>
        {s === "unavailable" ? (
          t(mod ? "profile.firing.unavailableMod" : "profile.firing.unavailableGame")
        ) : s === "otherVersion" ? (
          <>
            {t(mod ? "profile.firing.otherVersionMod" : "profile.firing.otherVersionGame")}
            {working && (
              <WorksIn version={working.label} link={<VersionLink profileId={working.id} />} />
            )}
            {mod && missing && (
              <>
                {" "}
                <Trans
                  i18nKey="profile.needsVersion"
                  values={{ version: `${game.shortTitle} v1.31` }}
                  components={{
                    v: <Link to="/discover" search={{ tab: "games" }} className={noteLink} />,
                  }}
                />
              </>
            )}
            {mod && !missing && (
              <WorksIn
                version="v1.31"
                link={
                  onPickVersion ? (
                    <button
                      type="button"
                      title={t("profile.playOn")}
                      className={noteLink}
                      onClick={onPickVersion}
                    />
                  ) : (
                    <span />
                  )
                }
              />
            )}
          </>
        ) : (
          t(`profile.firing.${s === "patchable" ? "on" : s}`, { context: keysContext() })
        )}
      </span>
    </p>
  );
}

/**
 * That F6 and F9 save and load here, or that they don't; why, on asking.
 * For a version of a game, the way to one where they do, if the library has it.
 */
function QuickSaveNote({
  profileId,
  mod,
  game,
  versions,
}: {
  profileId: string;
  mod: boolean;
  game?: Game;
  versions?: PageVersions;
}) {
  const { t } = useTranslation();
  const [why, setWhy] = useState(false);
  const reasonId = useId();
  const s = useQuery(quickSaveQuery(profileId)).data;
  const working = useQuickSaveElsewhere({ profileId, mod, game, versions });
  if (!s) return null;
  if (quickSaveAvailable(s)) {
    // A mod's own QuickSave has its own rules on where it works.
    const onMap = game?.engine === "vorticons" && s !== "modsOwn";
    return (
      <p className="flex items-start gap-1.5 text-sm text-muted">
        <Save className="mt-0.5 size-4 shrink-0" aria-hidden />
        <span>{t(onMap ? "profile.quicksave.worksOnMap" : "profile.quicksave.works")}</span>
      </p>
    );
  }
  const { note, reason } = quickSaveNote(s, mod);
  return (
    <div className="flex items-start gap-1.5 text-sm text-muted">
      <SaveOff className="mt-0.5 size-4 shrink-0" aria-hidden />
      <div>
        <p>
          {t(note)}
          {working && (
            <WorksIn version={working.label} link={<VersionLink profileId={working.id} />} />
          )}
          {reason && (
            <>
              {" "}
              <button
                type="button"
                aria-expanded={why}
                aria-controls={reasonId}
                className={noteLink}
                onClick={() => setWhy(!why)}
              >
                {t("profile.quicksave.why")}
              </button>
            </>
          )}
        </p>
        {reason && (
          <p id={reasonId} hidden={!why} className="mt-1">
            {t(reason)}
          </p>
        )}
      </div>
    </div>
  );
}

function quickSaveNote(s: Exclude<QuickSave, "patchable" | "builtIn" | "modsOwn">, mod: boolean) {
  const note = mod ? "profile.quicksave.notInMod" : "profile.quicksave.notInCopy";
  switch (s) {
    case "otherVersion":
      return mod
        ? ({ note, reason: "profile.quicksave.whyOtherVersion" } as const)
        : // The version is the reason.
          ({ note: "profile.quicksave.otherVersionGame", reason: null } as const);
    case "ownExe":
      return {
        note,
        reason: mod ? "profile.quicksave.whyOwnExeMod" : "profile.quicksave.whyOwnExeGame",
      } as const;
    case "modPatches":
      return { note, reason: "profile.quicksave.whyModPatches" } as const;
    case "oldPatcher":
      return { note, reason: "profile.quicksave.whyOldPatcher" } as const;
    case "unknown":
      return { note, reason: "profile.quicksave.whyUnknown" } as const;
  }
}

/** The machine DOSBox runs as for a mod that needs another than the usual one. */
function MachineNote({ profileId }: { profileId: string }) {
  const { t } = useTranslation();
  const machine = useQuery({
    queryKey: ["machine", profileId],
    queryFn: () => unwrap(commands.profileMachine(profileId)),
  });
  if (!machine.data) return null;
  return (
    <p className="flex items-start gap-1.5 text-sm text-muted">
      <MonitorCog className="mt-0.5 size-4 shrink-0" aria-hidden />
      {t(`profile.machine.${machine.data}`)}
    </p>
  );
}
