import { useQuery } from "@tanstack/react-query";
import { Link, Outlet, useRouter, useRouterState } from "@tanstack/react-router";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Compass, Info, LibraryBig, Settings, type LucideIcon } from "lucide-react";
import icon from "../assets/icon.svg";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";
import { useIndexEvents } from "../discover/queries";
import { unwrap } from "../ipc";
import { JobsPanel } from "../jobs/JobsPanel";
import { DropImport } from "../library/DropImport";
import { EarlierBackupPrompt } from "../profile/EarlierBackup";
import { controllerLayoutKey } from "../profile/controller";
import { ExitMessage } from "./ExitMessage";
import { FullscreenButton } from "./FullscreenButton";
import { navItemClass } from "./navItemClass";
import { QuitButton } from "./QuitButton";
import { LaunchOverlay } from "./LaunchOverlay";
import { useJobEvents } from "../jobs/queries";
import { useContentsEvents } from "../library/queries";
import { PadKeyboard } from "../gamepad/keyboard/PadKeyboard";
import { LateController } from "../gamepad/LateController";
import { PadHint } from "../gamepad/PadHint";
import { usePad } from "../gamepad/usePad";
import { hideSplash } from "../splash";
import { useAppUpdate } from "../updates/queries";
import { UpdateCard } from "../updates/UpdateCard";
import { WhatsNew } from "../updates/WhatsNew";
import { PageFooterContext } from "./pageFooterContext";
import { ArchiveWarning } from "./ArchiveWarning";
import { QuitGuard } from "./QuitGuard";
import { shortcut, type ShortcutPage, useShortcuts } from "./shortcuts";
import { scroller } from "../library/scroll";
import { Snow } from "./Snow";
import { buttonClass } from "../ui/buttonClass";
import { useLastSection, usePageHistory } from "./navSection";
import { Wordmark } from "../ui/Wordmark";

/**
 * App frame (PLAN.md §8.2): full sidebar from 1200px, icon rail below. The
 * setup wizard gets the whole window.
 */
export function Shell() {
  const { t } = useTranslation();
  const inSetup = useRouterState({ select: (s) => s.location.pathname === "/setup" });
  // A series' page belongs where it was opened from.
  const section = useLastSection();
  // A page's Back says where it leads.
  usePageHistory();
  useJobEvents();
  useIndexEvents();
  useContentsEvents();
  const router = useRouter();
  // B and Backspace go a page back, but not from the library (the home page)
  // or the setup, which has steps of its own. False with nowhere to go.
  const goBack = useCallback(() => {
    const path = router.state.location.pathname;
    if (path === "/" || path === "/setup" || !router.history.canGoBack()) return false;
    router.history.back();
    return true;
  }, [router]);
  usePad(goBack);
  const shortcuts = useMemo(
    () => ({
      goBack,
      // Not out of the setup, which has steps of its own.
      open: (to: ShortcutPage) => {
        if (router.state.location.pathname !== "/setup") void router.navigate({ to });
      },
    }),
    [goBack, router],
  );
  useShortcuts(shortcuts);
  // Release builds look for a new version once per start, unless a package
  // manager brings the updates.
  const info = useQuery({ queryKey: ["appInfo"], queryFn: () => unwrap(commands.appInfo()) });
  const update = useAppUpdate({
    enabled: import.meta.env.PROD && info.data?.updatesByPackageManager === false,
  });
  // The controller layout chosen in the settings, for the keyboard's hints.
  const chosenLayout = useQuery({
    queryKey: controllerLayoutKey,
    queryFn: () => unwrap(commands.controllerLayout()),
  }).data;
  const [updateLater, setUpdateLater] = useState(false);
  const [footer, setFooter] = useState<HTMLElement | null>(null);
  const main = useRef<HTMLElement>(null);
  useEffect(hideSplash, []);

  if (inSetup) {
    // The page itself scrolls here. A scroll container that grows with its
    // content never scrolls, and with `overscroll-none` it wouldn't hand a
    // touchpad's scroll on to the page either.
    return (
      <main className="bb-starfield relative min-h-screen">
        <QuitGuard />
        <Snow />
        <EarlierBackupPrompt />
        <ArchiveWarning />
        <PadHint />
        <PadKeyboard chosen={chosenLayout} />
        <Outlet />
      </main>
    );
  }
  return (
    <div className="flex h-screen">
      <QuitGuard />
      <Snow />
      <DropImport />
      {/* After DropImport, so it's above the drop's summary. */}
      <EarlierBackupPrompt />
      <ArchiveWarning />
      <PadHint />
      <PadKeyboard chosen={chosenLayout} />
      <LaunchOverlay />
      <LateController />
      <ExitMessage />
      <WhatsNew />
      {/* First stop for keyboards: past the navigation to the page. */}
      {/* Not for the controller: it moves by position, and this hides off-screen. */}
      <button
        type="button"
        data-pad-ignore
        className={buttonClass(
          "secondary",
          "sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50",
        )}
        onClick={() => main.current?.focus()}
      >
        {t("nav.skip")}
      </button>
      <nav
        aria-label={t("nav.label")}
        className="flex w-16 shrink-0 flex-col gap-1 border-r border-border bg-sidebar p-2 xl:w-60 xl:p-3"
      >
        {/* The same page as About below: one stop for keyboards. */}
        <Link
          to="/about"
          title={t("nav.about")}
          tabIndex={-1}
          className="mb-4 flex h-12 items-center justify-center gap-3 rounded-lg xl:justify-start xl:px-1"
        >
          <img src={icon} alt="" className="size-10 shrink-0" />
          <Wordmark className="hidden h-5 w-auto translate-y-1 xl:block" />
          <span className="sr-only">BloogBase</span>
        </Link>
        <NavItem
          to="/"
          also={section === "/" ? "/series/" : undefined}
          icon={LibraryBig}
          label={t("nav.library")}
          shortcutKey="1"
        />
        <NavItem
          to="/discover"
          also={section === "/discover" ? "/series/" : undefined}
          icon={Compass}
          label={t("nav.discover")}
          shortcutKey="2"
        />
        <div className="mt-auto grid gap-1">
          <JobsPanel />
          <FullscreenButton />
          <NavItem to="/settings" icon={Settings} label={t("nav.settings")} shortcutKey="," />
          <NavItem to="/about" icon={Info} label={t("nav.about")} />
          <QuitButton />
        </div>
      </nav>
      {/* No `overscroll-none` here: at fractional scaling (150 %) WebView2
          then draws the page half a pixel off now and then, and it jumps by a
          pixel whenever a menu or dialog opens. The page doesn't bounce
          without it: the overscroll goes on to html, which doesn't. */}
      <main
        ref={main}
        tabIndex={-1}
        className="relative flex min-w-0 flex-1 flex-col overflow-y-auto outline-none [scrollbar-gutter:stable]"
      >
        <div className="mx-auto w-full max-w-7xl flex-1 p-6 xl:p-8">
          {update.data && !updateLater && (
            <div className="mb-6">
              <UpdateCard update={update.data} onLater={() => setUpdateLater(true)} />
            </div>
          )}
          <PageFooterContext.Provider value={footer}>
            <ScrollToTop />
            <Outlet />
          </PageFooterContext.Provider>
        </div>
        {/* Pages put full-width bars here (PageFooter). */}
        <div ref={setFooter} className="sticky bottom-0 empty:hidden" />
      </main>
    </div>
  );
}

const activeNavItem = { className: "bg-surface-raised text-ink", "aria-current": "page" } as const;

function NavItem({
  to,
  also,
  icon: Icon,
  label,
  shortcutKey,
}: {
  to: "/" | "/discover" | "/settings" | "/about";
  /** Pages below this path count as this one's too. */
  also?: string;
  icon: LucideIcon;
  label: string;
  /** With Ctrl, opens it (`PAGES` in shortcuts.ts). */
  shortcutKey?: string;
}) {
  const { t } = useTranslation();
  const keys = shortcutKey === undefined ? undefined : shortcut(t, shortcutKey);
  const path = useRouterState({ select: (s) => s.location.pathname });
  const below = also !== undefined && path.startsWith(also);
  return (
    <Link
      to={to}
      title={keys ? `${label} (${keys.label})` : label}
      aria-keyshortcuts={keys?.aria}
      className={below ? `${navItemClass} ${activeNavItem.className}` : navItemClass}
      aria-current={below ? "page" : undefined}
      activeProps={activeNavItem}
      activeOptions={{ exact: true }}
    >
      <Icon className="size-5 shrink-0" aria-hidden />
      <span className="sr-only xl:not-sr-only xl:text-sm xl:font-medium">{label}</span>
    </Link>
  );
}

/**
 * A new page starts at the top. Pages scroll inside `<main>`, which stays,
 * so it kept the last page's position. Rendered before the page, so its
 * effect runs first and the library can still put back where it was left.
 */
function ScrollToTop() {
  const path = useRouterState({ select: (s) => s.location.pathname });
  useLayoutEffect(() => {
    const main = scroller();
    if (main) main.scrollTop = 0;
  }, [path]);
  return null;
}
