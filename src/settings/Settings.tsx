import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { Eraser, Keyboard, RefreshCw, RotateCcw, Wand } from "lucide-react";
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type BackupSettings,
  type Controller,
  type DisplayOptions,
  type PadSounds,
  type WhenInactive,
} from "../bindings";
import { padSoundsKey, playPadSound } from "../gamepad/sounds";
import { ConfigEditor } from "../config/LazyConfigEditor";
import { controllerConnectedKey, controllerLayoutKey } from "../profile/controller";
import { oneButtonFiringKey } from "../profile/firing";
import { configKey } from "../config/queries";
import { errorMessage } from "../errors";
import { isWindows, keysContext } from "../platform";
import { useAppUpdate, useCheckForUpdate } from "../updates/queries";
import { UpdateCard } from "../updates/UpdateCard";
import { unwrap } from "../ipc";
import { setupStatusKey } from "../setup/queries";
import {
  getShowTrivia,
  getTheme,
  resetPreferences,
  setLanguage,
  setShowTrivia,
  setTheme,
  type Language,
  type Theme,
} from "../preferences";
import { InstallRuntimeButton } from "../runtime/InstallRuntimeButton";
import { useRuntimeStatus } from "../runtime/queries";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { Notice } from "../ui/Notice";
import { PageHeader } from "../ui/PageHeader";
import { SectionNav } from "../ui/SectionNav";
import { ScoreBoxField, SoundSection } from "./GameSettings";
import { KeysDialog } from "./KeysDialog";
import { Check, Field, Group, selectClass } from "./parts";
import { useGameSettings } from "./queries";

/** The cards of the page, in order, for the list that jumps to them. */
const sectionIds = [
  "appearance",
  "picture",
  "soundBackground",
  "controls",
  "saves",
  "dosbox",
  "app",
] as const;
type SectionId = (typeof sectionIds)[number];

export function Settings() {
  const { t, i18n } = useTranslation();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [theme, setThemeState] = useState(getTheme);
  const [showTrivia, setShowTriviaState] = useState(getShowTrivia);
  const info = useQuery({ queryKey: ["appInfo"], queryFn: () => unwrap(commands.appInfo()) });
  const titles: Record<SectionId, string> = {
    appearance: t("settings.appearance"),
    picture: t("settings.display"),
    soundBackground: t("settings.soundBackground"),
    controls: t("settings.controls"),
    saves: t("settings.backups"),
    dosbox: t("runtime.title"),
    app: t("settings.app"),
  };

  return (
    <>
      <PageHeader title={t("settings.title")} />
      {/* Once for the page instead of under each card of game settings. */}
      <p className="-mt-3 mb-6 text-sm text-muted">{t("settings.nextStart")}</p>
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-[minmax(0,42rem)_12rem] lg:items-start">
        <SectionNav
          beside
          label={t("settings.sections")}
          sections={sectionIds.map((id) => ({ id: `settings-${id}`, title: titles[id] }))}
        />
        <div className="grid min-w-0 gap-4 lg:order-first">
          <Section id="appearance" title={titles.appearance}>
            <Field label={t("settings.language")}>
              <select
                className={`${selectClass} w-44`}
                value={i18n.language}
                onChange={(e) => {
                  const lng = e.target.value as Language;
                  setLanguage(lng);
                  i18n.changeLanguage(lng);
                }}
              >
                <option value="en">English</option>
                <option value="de">Deutsch</option>
              </select>
            </Field>
            <Field label={t("settings.theme")}>
              <select
                className={`${selectClass} w-44`}
                value={theme}
                onChange={(e) => {
                  const value = e.target.value as Theme;
                  setTheme(value);
                  setThemeState(value);
                }}
              >
                <option value="dark">{t("settings.themeDark")}</option>
                <option value="light">{t("settings.themeLight")}</option>
                <option value="system">{t("settings.themeSystem")}</option>
              </select>
            </Field>
            <Check
              label={t("settings.showTrivia")}
              hint={t("settings.showTriviaHint")}
              checked={showTrivia}
              onChange={(e) => {
                setShowTrivia(e.target.checked);
                setShowTriviaState(e.target.checked);
              }}
            />
          </Section>
          <Section id="picture" title={titles.picture}>
            <DisplaySection>
              <ScoreBoxField />
              <NoticesField />
            </DisplaySection>
          </Section>
          <Section id="soundBackground" title={titles.soundBackground}>
            <SoundSection />
            <RoomSoundSection />
            <InactiveSection />
            <LegacyPcSection />
          </Section>
          <Section id="controls" title={titles.controls}>
            <ControlsSection />
          </Section>
          <Section id="saves" title={titles.saves}>
            <BackupSection />
          </Section>
          <Section id="dosbox" title={titles.dosbox}>
            <RuntimeSection />
            <GlobalConfigSection />
          </Section>
          <Section id="app" title={titles.app}>
            <UpdateSection />
            <KeenwikiCacheSection />
            <Group title={t("settings.setup")}>
              <p className="text-sm text-muted">{t("settings.rerunHint")}</p>
              <div>
                <Button
                  variant="secondary"
                  onClick={async () => {
                    await commands.setSetupStep("welcome");
                    await queryClient.invalidateQueries({ queryKey: setupStatusKey });
                    navigate({ to: "/setup" });
                  }}
                >
                  <Wand className="size-4" aria-hidden />
                  {t("settings.rerunSetup")}
                </Button>
              </div>
            </Group>
            <Group title={t("settings.about")}>
              <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
                <dt className="text-muted">{t("settings.version")}</dt>
                <dd className="font-pixel text-xs leading-5">{info.data?.version}</dd>
                <dt className="text-muted">{t("settings.dataDir")}</dt>
                <dd className="break-all select-text">{info.data?.dataDir}</dd>
              </dl>
              <p className="text-sm">
                <Link to="/about" className="underline underline-offset-2">
                  {t("settings.aboutMore")}
                </Link>
              </p>
            </Group>
            <ResetSection
              onReset={() => {
                setThemeState(getTheme());
                setShowTriviaState(getShowTrivia());
              }}
            />
          </Section>
        </div>
      </div>
    </>
  );
}

function UpdateSection() {
  const { t } = useTranslation();
  const update = useAppUpdate({ enabled: false });
  const checkNow = useCheckForUpdate();
  const info = useQuery({ queryKey: ["appInfo"], queryFn: () => unwrap(commands.appInfo()) });
  return (
    <Group title={t("updates.title")}>
      {info.data?.updatesByPackageManager ? (
        <p className="text-sm">{t("updates.byPackageManager")}</p>
      ) : update.data ? (
        <UpdateCard update={update.data} />
      ) : (
        <>
          {checkNow.isSuccess && <Notice>{t("updates.upToDate")}</Notice>}
          {checkNow.isError && (
            <Notice tone="error">
              {t("updates.checkFailed", { message: String(checkNow.error) })}
            </Notice>
          )}
          <div>
            <Button
              variant="secondary"
              onClick={() => checkNow.mutate()}
              disabled={checkNow.isPending}
            >
              <RefreshCw className="size-4" aria-hidden />
              {t("updates.check")}
            </Button>
          </div>
        </>
      )}
    </Group>
  );
}

function RuntimeSection() {
  const { t } = useTranslation();
  const st = useRuntimeStatus().data;
  const active = st?.active;

  return (
    <Group title={t("settings.dosbox")}>
      <p className="text-sm">
        {!st
          ? null
          : active
            ? t("runtime.activeManaged", { version: active.version })
            : t("runtime.notInstalled")}
      </p>
      {active && <p className="text-xs break-all text-muted select-text">{active.path}</p>}
      {st?.downloadAvailable && active?.version !== st.pinnedVersion && (
        <InstallRuntimeButton
          label={
            active
              ? t("runtime.update", { version: st.pinnedVersion })
              : t("runtime.install", { version: st.pinnedVersion })
          }
        />
      )}
      {st && !st.downloadAvailable && <Notice>{t("errors.unsupportedPlatform")}</Notice>}
    </Group>
  );
}

// Under "config" so saving the DOSBox settings refreshes what they override.
const displayOptionsKey = ["config", "display"] as const;

/** The simple DOSBox options for all games, and a way to save them. */
function useDisplayOptions() {
  const queryClient = useQueryClient();
  const view = useQuery({
    queryKey: displayOptionsKey,
    queryFn: () => unwrap(commands.displayOptions()),
  });
  const update = useMutation({
    mutationFn: (o: DisplayOptions) => unwrap(commands.setDisplayOptions(o)),
    // Also the per-game views of what DOSBox gets.
    onSettled: () => queryClient.invalidateQueries({ queryKey: ["config"] }),
  });
  return { view, update };
}

/** Simple DOSBox options for all games, so nobody needs to know DOSBox. */
export function DisplaySection({ children }: { children?: ReactNode }) {
  const { t } = useTranslation();
  const { view, update } = useDisplayOptions();
  const v = view.data;
  const options = ["crt", "vsync"] as const;

  return (
    <>
      <FullscreenField />
      {v &&
        options.map((name) => {
          const overridden = v.overridden.includes(name);
          return (
            <Check
              key={name}
              label={t(`settings.displayOption.${name}`)}
              hint={
                overridden ? t("settings.displayOverridden") : t(`settings.displayHint.${name}`)
              }
              checked={v.options[name]}
              disabled={overridden || update.isPending}
              onChange={(e) => update.mutate({ ...v.options, [name]: e.target.checked })}
            />
          );
        })}
      {children}
      {v && <p className="max-w-prose text-xs text-muted">{t("settings.displayHint.all")}</p>}
      {(view.error ?? update.error) && (
        <Notice tone="error">{errorMessage(t, view.error ?? update.error)}</Notice>
      )}
    </>
  );
}

const gameNoticesKey = ["gameNotices"] as const;

/** Whether notices show over the running game, which only Windows has. */
export function NoticesField() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const notices = useQuery({
    queryKey: gameNoticesKey,
    queryFn: () => unwrap(commands.gameNotices()),
    enabled: isWindows(),
  });
  const update = useMutation({
    mutationFn: (on: boolean) => unwrap(commands.setGameNotices(on)),
    onSettled: () => queryClient.invalidateQueries({ queryKey: gameNoticesKey }),
  });
  if (!isWindows()) return null;
  const error = notices.error ?? update.error;

  return (
    <>
      {notices.data !== undefined && (
        <Check
          label={t("settings.gameNotices")}
          hint={t("settings.gameNoticesHint")}
          checked={notices.data}
          disabled={update.isPending}
          onChange={(e) => update.mutate(e.target.checked)}
        />
      )}
      {error && <Notice tone="error">{errorMessage(t, error)}</Notice>}
    </>
  );
}

/** What the game does while another window is active. */
export function InactiveSection() {
  const { t } = useTranslation();
  const { view, update } = useDisplayOptions();
  const v = view.data;
  const overridden = v?.overridden.includes("inactive");
  const choices: WhenInactive[] = ["run", "mute", "pause"];

  return (
    <Group title={t("settings.inactive")}>
      {v && (
        <Field
          label={t("settings.inactiveLabel")}
          hint={overridden ? t("settings.displayOverridden") : t("settings.inactiveHint")}
        >
          <select
            className={`${selectClass} w-52`}
            value={v.options.inactive}
            disabled={overridden || update.isPending}
            onChange={(e) =>
              update.mutate({ ...v.options, inactive: e.target.value as WhenInactive })
            }
          >
            {choices.map((c) => (
              <option key={c} value={c}>
                {t(`settings.inactiveChoice.${c}`)}
              </option>
            ))}
          </select>
        </Field>
      )}
      {(view.error ?? update.error) && (
        <Notice tone="error">{errorMessage(t, view.error ?? update.error)}</Notice>
      )}
    </Group>
  );
}

/** A subtle reverb and chorus, as from speakers in a room; on by default. */
export function RoomSoundSection() {
  const { t } = useTranslation();
  const { view, update } = useDisplayOptions();
  const v = view.data;
  const overridden = v?.overridden.includes("roomSound");

  return (
    <Group title={t("settings.roomSound")}>
      {v && (
        <Check
          label={t("settings.roomSoundOption")}
          hint={overridden ? t("settings.displayOverridden") : t("settings.roomSoundHint")}
          checked={v.options.roomSound}
          disabled={overridden || update.isPending}
          onChange={(e) => update.mutate({ ...v.options, roomSound: e.target.checked })}
        />
      )}
      {(view.error ?? update.error) && (
        <Notice tone="error">{errorMessage(t, view.error ?? update.error)}</Notice>
      )}
    </Group>
  );
}

/** A slow hard disk you can hear, as on a PC of the time. */
export function LegacyPcSection() {
  const { t } = useTranslation();
  const { view, update } = useDisplayOptions();
  const v = view.data;
  const overridden = v?.overridden.includes("legacyPc");

  return (
    <Group title={t("settings.legacyPc")}>
      {v && (
        <Check
          label={t("settings.legacyPcOption")}
          hint={overridden ? t("settings.displayOverridden") : t("settings.legacyPcHint")}
          checked={v.options.legacyPc}
          disabled={overridden || update.isPending}
          onChange={(e) => update.mutate({ ...v.options, legacyPc: e.target.checked })}
        />
      )}
      {(view.error ?? update.error) && (
        <Notice tone="error">{errorMessage(t, view.error ?? update.error)}</Notice>
      )}
    </Group>
  );
}

const startFullscreenKey = ["startFullscreen"] as const;

type FullscreenChoice = "none" | "games" | "both";

/**
 * One choice for two settings: whether games start in fullscreen (the display
 * option) and whether BloogBase does, which takes its games along.
 */
function FullscreenField() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const { view, update } = useDisplayOptions();
  const app = useQuery({
    queryKey: startFullscreenKey,
    queryFn: () => unwrap(commands.startFullscreen()),
  });
  const updateApp = useMutation({
    mutationFn: (on: boolean) => unwrap(commands.setStartFullscreen(on)),
    onSettled: () => queryClient.invalidateQueries({ queryKey: startFullscreenKey }),
  });
  const v = view.data;
  const error = app.error ?? updateApp.error;

  if (!v || app.data === undefined) {
    return error ? <Notice tone="error">{errorMessage(t, error)}</Notice> : null;
  }
  // DOSBox settings for all games may set it; BloogBase in fullscreen still
  // takes the games along.
  const overridden = v.overridden.includes("fullscreen");
  const value: FullscreenChoice = app.data ? "both" : v.options.fullscreen ? "games" : "none";

  function choose(choice: FullscreenChoice) {
    const games = choice !== "none";
    if (!overridden && v && games !== v.options.fullscreen) {
      update.mutate({ ...v.options, fullscreen: games });
    }
    if ((choice === "both") !== app.data) updateApp.mutate(choice === "both");
  }

  return (
    <div className="grid gap-1">
      <Field
        label={t("settings.fullscreen")}
        hint={
          overridden
            ? t("settings.fullscreenOverridden")
            : t("settings.fullscreenHint", { context: keysContext() })
        }
      >
        <select
          className={`${selectClass} w-52`}
          value={value}
          disabled={update.isPending || updateApp.isPending}
          onChange={(e) => choose(e.target.value as FullscreenChoice)}
        >
          {(["none", "games", "both"] as const).map((c) => (
            <option key={c} value={c}>
              {t(`settings.fullscreenChoice.${c}`)}
            </option>
          ))}
        </select>
      </Field>
      {error && <Notice tone="error">{errorMessage(t, error)}</Notice>}
    </div>
  );
}

function ControlsSection() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [choosingKeys, setChoosingKeys] = useState(false);
  const { settings: game } = useGameSettings();
  const keysSet = game ? Object.values(game.keys).filter((k) => k !== null).length : 0;
  const firing = useQuery({
    queryKey: oneButtonFiringKey,
    queryFn: () => unwrap(commands.oneButtonFiring()),
  });
  const update = useMutation({
    mutationFn: (on: boolean) => unwrap(commands.setOneButtonFiring(on)),
    onSettled: () => queryClient.invalidateQueries({ queryKey: oneButtonFiringKey }),
  });

  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="grid gap-0.5 text-sm">
          <span>{t("settings.keysTitle")}</span>
          <span className="text-xs text-muted">
            {keysSet > 0 ? t("settings.keysSet", { count: keysSet }) : t("settings.keysNone")}
          </span>
        </div>
        <Button variant="secondary" onClick={() => setChoosingKeys(true)}>
          <Keyboard className="size-4" aria-hidden />
          {t("settings.keysOpen")}
        </Button>
      </div>
      {firing.data !== undefined && (
        <Check
          label={t("settings.oneButtonFiring")}
          hint={t("settings.oneButtonFiringHint", { context: keysContext() })}
          checked={firing.data}
          disabled={update.isPending}
          onChange={(e) => update.mutate(e.target.checked)}
        />
      )}
      <ControllerLayoutField />
      <PadSoundsField />
      {choosingKeys && <KeysDialog onClose={() => setChoosingKeys(false)} />}
      {(firing.error ?? update.error) && (
        <Notice tone="error">{errorMessage(t, firing.error ?? update.error)}</Notice>
      )}
    </>
  );
}

/** Which buttons the controller's layout has, for pads found wrongly or not at all. */
function ControllerLayoutField() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const layout = useQuery({
    queryKey: controllerLayoutKey,
    queryFn: () => unwrap(commands.controllerLayout()),
  });
  const update = useMutation({
    mutationFn: (value: Controller | null) => unwrap(commands.setControllerLayout(value)),
    onSettled: () => {
      void queryClient.invalidateQueries({ queryKey: controllerLayoutKey });
      void queryClient.invalidateQueries({ queryKey: controllerConnectedKey });
    },
  });
  if (layout.data === undefined) return null;
  return (
    <>
      <Field label={t("settings.controllerLayout")} hint={t("settings.controllerLayoutHint")}>
        <select
          className={`${selectClass} w-44`}
          value={layout.data ?? "auto"}
          disabled={update.isPending}
          onChange={(e) =>
            update.mutate(e.target.value === "auto" ? null : (e.target.value as Controller))
          }
        >
          <option value="auto">{t("settings.controllerLayoutAuto")}</option>
          <option value="xbox">{t("settings.controllerLayoutXbox")}</option>
          <option value="playstation">{t("settings.controllerLayoutPlaystation")}</option>
        </select>
      </Field>
      {update.error && <Notice tone="error">{errorMessage(t, update.error)}</Notice>}
    </>
  );
}

const PAD_SOUNDS: { value: PadSounds; label: string }[] = [
  { value: "off", label: "settings.padSoundsOff" },
  { value: "quiet", label: "settings.padSoundsQuiet" },
  { value: "medium", label: "settings.padSoundsMedium" },
  { value: "loud", label: "settings.padSoundsLoud" },
];

/** How loud the app bleeps for the controller; a change plays a sample. */
function PadSoundsField() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const level = useQuery({
    queryKey: padSoundsKey,
    queryFn: () => unwrap(commands.padSounds()),
  });
  const update = useMutation({
    mutationFn: (value: PadSounds) => unwrap(commands.setPadSounds(value)),
    onSettled: () => queryClient.invalidateQueries({ queryKey: padSoundsKey }),
  });
  if (level.data === undefined) return null;
  return (
    <>
      <Field label={t("settings.padSounds")} hint={t("settings.padSoundsHint")}>
        <select
          className={`${selectClass} w-44`}
          value={level.data}
          disabled={update.isPending}
          onChange={(e) => {
            const value = e.target.value as PadSounds;
            playPadSound("activate", performance.now(), value);
            update.mutate(value);
          }}
        >
          {PAD_SOUNDS.map((o) => (
            <option key={o.value} value={o.value}>
              {t(o.label)}
            </option>
          ))}
        </select>
      </Field>
      {update.error && <Notice tone="error">{errorMessage(t, update.error)}</Notice>}
    </>
  );
}

const backupSettingsKey = ["backupSettings"] as const;

function BackupSection() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const settings = useQuery({
    queryKey: backupSettingsKey,
    queryFn: () => unwrap(commands.backupSettings()),
  });
  const update = useMutation({
    mutationFn: (s: BackupSettings) => unwrap(commands.setBackupSettings(s)),
    onSettled: () => queryClient.invalidateQueries({ queryKey: backupSettingsKey }),
  });
  const s = settings.data;

  return (
    <>
      {s && (
        <>
          <Check
            label={t("settings.autoBackup")}
            hint={t("settings.autoBackupHint")}
            checked={s.auto}
            onChange={(e) => update.mutate({ ...s, auto: e.target.checked })}
          />
          <Field label={t("settings.keepBackups")} hint={t("settings.backupsHint")}>
            <input
              type="number"
              min={1}
              max={100}
              className={`${selectClass} w-24`}
              // A reset of all settings changes it from outside.
              key={s.keep}
              defaultValue={s.keep}
              onBlur={(e) => {
                const keep = Math.round(Number(e.target.value));
                if (keep >= 1 && keep <= 100 && keep !== s.keep) update.mutate({ ...s, keep });
              }}
            />
          </Field>
        </>
      )}
      {(settings.error ?? update.error) && (
        <Notice tone="error">{errorMessage(t, settings.error ?? update.error)}</Notice>
      )}
    </>
  );
}

export function KeenwikiCacheSection() {
  const { t } = useTranslation();
  const clear = useMutation({ mutationFn: () => unwrap(commands.clearKeenwikiCache()) });

  return (
    <Group title={t("settings.keenwikiCache")}>
      <p className="max-w-prose text-sm text-muted">{t("settings.keenwikiCacheHint")}</p>
      <div className="flex items-center gap-3">
        <Button variant="secondary" disabled={clear.isPending} onClick={() => clear.mutate()}>
          <Eraser className="size-4" aria-hidden />
          {t("settings.clearKeenwikiCache")}
        </Button>
        {clear.isSuccess && (
          <span role="status" className="text-sm text-muted">
            {t("settings.keenwikiCacheCleared")}
          </span>
        )}
      </div>
      {clear.error && <Notice tone="error">{errorMessage(t, clear.error)}</Notice>}
    </Group>
  );
}

/**
 * Puts every setting but the language back to its default, in the backend
 * and on this device; the DOSBox settings and custom patches only when ticked.
 */
export function ResetSection({ onReset }: { onReset: () => void }) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [asking, setAsking] = useState(false);
  const [dosboxConfig, setDosboxConfig] = useState(false);
  const [customPatches, setCustomPatches] = useState(false);
  const reset = useMutation({
    mutationFn: () => unwrap(commands.resetSettings(dosboxConfig, customPatches)),
    onSuccess: async () => {
      resetPreferences();
      setAsking(false);
      onReset();
      await queryClient.invalidateQueries();
    },
  });

  return (
    <Group title={t("settings.reset")}>
      <p className="max-w-prose text-sm text-muted">{t("settings.resetHint")}</p>
      <div className="flex items-center gap-3">
        <Button
          variant="secondary"
          onClick={() => {
            setDosboxConfig(false);
            setCustomPatches(false);
            reset.reset();
            setAsking(true);
          }}
        >
          <RotateCcw className="size-4" aria-hidden />
          {t("settings.resetOpen")}
        </Button>
        {reset.isSuccess && (
          <span role="status" className="text-sm text-muted">
            {t("settings.resetDone")}
          </span>
        )}
      </div>
      {asking && (
        <ConfirmDialog
          title={t("settings.resetTitle")}
          confirm={t("settings.resetConfirm")}
          busy={reset.isPending}
          onConfirm={() => reset.mutate()}
          onClose={() => setAsking(false)}
        >
          <p className="text-sm">{t("settings.resetText")}</p>
          <div className="grid gap-2">
            <Check
              label={t("settings.resetDosbox")}
              checked={dosboxConfig}
              onChange={(e) => setDosboxConfig(e.target.checked)}
            />
            <Check
              label={t("settings.resetPatches")}
              checked={customPatches}
              onChange={(e) => setCustomPatches(e.target.checked)}
            />
          </div>
          {reset.error && <Notice tone="error">{errorMessage(t, reset.error)}</Notice>}
        </ConfirmDialog>
      )}
    </Group>
  );
}

function GlobalConfigSection() {
  const { t, i18n } = useTranslation();
  const view = useQuery({
    queryKey: configKey(null),
    queryFn: () => unwrap(commands.configView(null, i18n.language)),
  });
  return (
    <Group title={t("config.globalTitle")}>
      <p className="text-sm text-muted">{t("config.globalHint")}</p>
      {view.data && (
        <ConfigEditor
          profileId={null}
          text={view.data.global}
          warnings={view.data.globalWarnings}
          label={t("config.globalTitle")}
        />
      )}
      {view.error && <Notice tone="error">{errorMessage(t, view.error)}</Notice>}
    </Group>
  );
}

/** A card of related settings, split into groups. */
function Section({ id, title, children }: { id: SectionId; title: string; children: ReactNode }) {
  return (
    <Card id={`settings-${id}`} className="scroll-mt-20 p-5 lg:scroll-mt-6">
      {/* Focused after a jump from the keyboard; the app's ring shows where. */}
      <h2
        tabIndex={-1}
        className="-mx-1 mb-4 w-fit rounded-sm px-1 font-semibold focus-visible:outline-3 focus-visible:outline-offset-2 focus-visible:outline-focus"
      >
        {title}
      </h2>
      <div className="grid gap-5">{children}</div>
    </Card>
  );
}
