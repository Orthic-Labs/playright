import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { getPlatform } from "@rightkit/platform-ui";
import { AppShell, Toggle } from "@rightkit/react-shell/react";
import type { PersistedOnboardingState } from "@rightkit/onboarding";
import { SettingRow, SettingsPanel, standardSections } from "@rightkit/settings-ui";
import "@rightkit/settings-ui/settings.css";
import { legalDocuments } from "./lib/legal";
import { license, licensingEnabled, loadPreferences, preferences, setPref, usePref } from "./lib/services";
import { shell, shellBridge } from "./lib/shell";
import { backgroundChecks, restart, updates, useUpdateWaiting } from "./lib/updates";
import Setup, { setupComplete } from "./Setup";
import { version } from "../package.json";

import { errorText, on, player, setMini, miniHasShortcut, type Blocked, services as hub, type HubState, type MediaRef, type NextVideo, type PlayerView, type ServiceInfo, type Addon } from "./lib/api";
import { clearPlaybackError, follow, playNext, stop, usePlayback } from "./lib/playback";
import { inPersonOrder, ProviderBar, STREMIO, sourcesOf } from "./components/ProviderBar";
import { BackIcon, ForwardIcon, MiniIcon, OutIcon, ReloadIcon, SettingsIcon } from "./components/icons";
import { Notice } from "./components/ui";
import SearchField from "./components/SearchField";
import Home, { type Open } from "./views/Home";
import Discover, { discover, type Kind } from "./views/Discover";
import Calendar from "./views/Calendar";
import Search from "./views/Search";
import Library from "./views/Library";
import Addons from "./views/Addons";
import AddonConfig from "./views/AddonConfig";
import TorrentioSettings from "./views/TorrentioSettings";
import { isTorrentio } from "./lib/torrentio";
import Detail from "./views/Detail";
import ServiceView from "./views/ServiceView";
import Player from "./views/Player";
import AppSettings from "./views/AppSettings";

// Routes: Stremio's pages, a service (its native page fills the plane), a title's detail page, the player and settings.
type Route =
  | { kind: "home" | "discover" | "calendar" | "search" | "library" | "addons" | "player" | "settings" }
  | { kind: "detail"; type: string; id: string; videoId?: string; autoplay?: boolean }
  | { kind: "service"; id: string }
  | { kind: "addon-config"; address: string; installed?: Addon };

const PAGE_NAME: Partial<Record<Route["kind"], string>> = { home: "Home", discover: "Discover", calendar: "Calendar", search: "Search", library: "Library" };
/** Titles gone through that Back returns to. */
const TRAIL = 20;

type Phase = { kind: "loading" } | { kind: "setup" | "app"; licensing: boolean } | { kind: "error"; message: string };

export default function App() {
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });
  const [route, setRoute] = useState<Route>({ kind: "home" });
  const [trail, setTrail] = useState<Route[]>([]);
  const [list, setList] = useState<ServiceInfo[]>([]);
  const hidden = usePref("providers.hidden");
  const [hubState, setHubState] = useState<HubState | null>(null);
  const [playerView, setPlayerView] = useState<PlayerView | null>(null);
  const [serviceError, setServiceError] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const [blocked, setBlocked] = useState<Blocked | null>(null);
  const [serviceLoading, setServiceLoading] = useState<string | null>(null);
  const [serviceFull, setServiceFull] = useState(false);
  const [mini, setMiniOn] = useState(false);
  const [miniKeys, setMiniKeys] = useState(false);
  const platform = getPlatform();
  const mod = platform === "macos" ? "⌘" : "Ctrl";

  useEffect(() => {
    let live = true;
    void (async () => {
      try {
        const licensing = await licensingEnabled();
        const values = await loadPreferences();
        const state = values["onboarding.state"] as PersistedOnboardingState | undefined;
        if (live) setPhase({ kind: setupComplete(state, licensing) ? "app" : "setup", licensing });
      } catch (e) {
        if (live) setPhase({ kind: "error", message: e instanceof Error ? e.message : String(e) });
      }
    })();
    return () => { live = false; };
  }, []);

  useEffect(() => {
    if (phase.kind !== "app") return;
    hub.list().then(setList).catch(() => {});
    hub.states().then(setHubState).catch(() => {});
    player.state().then(setPlayerView).catch(() => {});
    const heard = (view: PlayerView) => {
      setPlayerView(view);
      follow(view);
    };
    miniHasShortcut().then(setMiniKeys).catch(() => {});
    const offHub = on<HubState>("service-states", setHubState);
    const offPlayer = on<PlayerView>("player-state", heard);
    const offBlocked = on<Blocked>("service-blocked", setBlocked);
    const offLoading = on<{ id: string; loading: boolean }>("service-loading", ({ id, loading }) => {
      setServiceLoading((cur) => (loading ? id : cur === id ? null : cur));
    });
    const offServiceFull = on<boolean>("service-fullscreen", setServiceFull);
    const offMini = on<boolean>("mini-mode", setMiniOn);
    return () => { offHub(); offPlayer(); offBlocked(); offLoading(); offServiceFull(); offMini(); };
  }, [phase.kind]);

  const order = usePref("providers.order");
  const quality = usePref("playback.quality");
  const checkUpdates = usePref("updates.check");
  const updateWaiting = useUpdateWaiting();
  useEffect(() => {
    if (phase.kind === "app") void backgroundChecks(checkUpdates).catch(() => {});
  }, [phase.kind, checkUpdates]);
  const playback = usePlayback();
  const shown = useMemo(() => inPersonOrder(list.filter((s) => !hidden.includes(s.id)), order), [list, hidden, order]);
  const byId = useMemo(() => new Map(shown.map((s) => [s.id, s])), [shown]);
  const sources = useMemo(() => sourcesOf(shown), [shown]);
  const stateOf = (id: string) => hubState?.services.find((s) => s.id === id);

  // Service HTML5 fullscreen hides the 52 px title bar so video fills 100% of the display edge to edge.
  useEffect(() => {
    if (!serviceFull || route.kind !== "service") return;
    document.documentElement.classList.add("pr-full");
    return () => {
      document.documentElement.classList.remove("pr-full");
    };
  }, [serviceFull, route.kind]);

  // One thing plays at a time: leaving a service or the player stops it. Leaving a service also shows the app's own page
  // again. A title page remembers where it was opened from.
  const go = useCallback(
    (next: Route) => {
      if (route.kind === "service" && next.kind !== "service") {
        setServiceLoading(null);
        setServiceFull(false);
        void hub.home().catch(() => {});
      }
      // The place is saved as it stops, so the title offers to resume.
      if (route.kind === "player" && next.kind !== "player") void stop().catch(() => {});
      if (next.kind === "detail" && route.kind in PAGE_NAME) setTrail([route]);
      else if (next.kind === "detail" && route.kind === "detail" && route.id !== next.id) setTrail((t) => [...t, { ...route, autoplay: false }].slice(-TRAIL));
      setRoute(next);
    },
    [route],
  );

  const openService = useCallback(
    async (id: string, query?: string) => {
      setServiceError("");
      const info = byId.get(id);
      const isEmbedded = info?.backend !== "external";
      const cold = (hubState?.services.find((s) => s.id === id)?.status ?? "absent") === "absent";
      // Switch the route and show the unoccluded title-bar progress bar immediately on click, before the native
      // WebView spawns, so the content rectangle is reported on frame 1 and there is never a dead blank gap.
      if (isEmbedded) {
        setRoute({ kind: "service", id });
        if (cold || query) setServiceLoading(id);
      }
      try {
        if (query) {
          await hub.search(id, query);
          setRoute({ kind: "service", id });
          return;
        }
        const opened = await hub.open(id);
        if (opened === "embedded") setRoute({ kind: "service", id });
        else {
          setServiceLoading((cur) => (cur === id ? null : cur));
          if (isEmbedded) setRoute({ kind: "home" });
        }
      } catch (e) {
        setServiceLoading((cur) => (cur === id ? null : cur));
        setServiceError(errorText(e));
        setRoute({ kind: "service", id });
      }
    },
    [byId, hubState],
  );

  const pick = useCallback(
    (id: string) => {
      if (id === STREMIO) go({ kind: "home" });
      else if (route.kind === "service" && route.id === id && !serviceError) void hub.action(id, "home").catch((e) => setServiceError(errorText(e)));
      else void openService(id);
    },
    [go, openService, route, serviceError],
  );

  // The notice about a refused page goes away by itself.
  useEffect(() => {
    if (!blocked) return;
    const t = window.setTimeout(() => setBlocked(null), 12_000);
    return () => window.clearTimeout(t);
  }, [blocked]);

  const toAddons = useCallback(() => go({ kind: "addons" }), [go]);

  // Ctrl/⌘ 1-9 goes to a provider directly.
  useEffect(() => {
    if (phase.kind !== "app") return;
    const key = (e: KeyboardEvent) => {
      const modDown = platform === "macos" ? e.metaKey : e.ctrlKey;
      const s = modDown && !e.altKey && /^[1-9]$/.test(e.key) ? sources[Number(e.key) - 1] : undefined;
      if (!s) return;
      e.preventDefault();
      pick(s.id);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [phase.kind, platform, sources, pick]);

  if (phase.kind === "loading") return <p className="p-4" data-testid="loading">Loading…</p>;
  if (phase.kind === "error") return <p className="p-4" role="alert" data-testid="startup-error">{phase.message}</p>;
  if (phase.kind === "setup") return <Setup licensing={phase.licensing} onDone={() => setPhase({ kind: "app", licensing: phase.licensing })} />;

  const playing = !!playerView?.active;
  const svc = route.kind === "service" ? byId.get(route.id) : undefined;
  const currentId = route.kind === "service" ? route.id : route.kind === "settings" ? "" : STREMIO;

  // A platform that is turned off stops; its sign-in stays for when it comes back.
  const setProviderShown = async (id: string, show: boolean) => {
    const next = show ? hidden.filter((x) => x !== id) : [...hidden, id];
    await setPref("providers.hidden", next);
    if (!show) await hub.close(id);
  };

  // A title opened to play starts its best source at the saved position; its page is what Back returns to.
  const openTitle = (o: Open) => {
    clearPlaybackError();
    go({ kind: "detail", type: o.type, id: o.id, videoId: o.videoId, autoplay: o.play });
  };
  const openMeta = (m: { type: string; id: string }) => openTitle({ type: m.type, id: m.id });
  const goBack = () => {
    const last = trail.at(-1) ?? { kind: "home" };
    setTrail((t) => t.slice(0, -1));
    setRoute(last);
  };
  /** From the player: to the title that plays, or Home for a local file. */
  const leavePlayer = () => {
    const m = playerView?.media;
    if (m?.mediaId && m.type && m.type !== "local") go({ kind: "detail", type: m.type, id: m.mediaId, videoId: m.videoId });
    else go({ kind: "home" });
  };
  const toDiscover = (kind: string) => {
    discover(kind as Kind);
    go({ kind: "discover" });
  };
  // When the next episode cannot start by itself, its page says why and offers the sources.
  const toNext = (m: MediaRef, next: NextVideo) =>
    void playNext(m, next, quality).catch(() => m.mediaId && go({ kind: "detail", type: m.type ?? "series", id: m.mediaId, videoId: next.id, autoplay: true }));
  const toPlayer = () => go({ kind: "player" });

  const onQuery = (q: string) => {
    setSearchQuery(q);
    if (q.trim().length >= 2 && route.kind !== "search") go({ kind: "search" });
  };

  const navItem = (kind: "home" | "discover" | "library" | "calendar" | "addons", label: string) => (
    <button
      key={kind}
      type="button"
      className={`pr-nav${route.kind === kind ? " pr-nav-on" : ""}`}
      aria-current={route.kind === kind ? "page" : undefined}
      onClick={() => go({ kind })}
      data-testid={`nav-${kind}`}
    >
      {label}
    </button>
  );
  const iconButton = (label: string, glyph: ReactNode, run: () => void, news = false) => (
    <button type="button" className={news ? "pr-icon pr-icon-news" : "pr-icon"} aria-label={label} title={label} onClick={run}>
      {glyph}
    </button>
  );

  const toggleMini = () => void setMini(!mini).catch(() => {});

  const titlebarStart = mini ? undefined : (
    <>
      <ProviderBar sources={sources} currentId={currentId} mod={mod} onPick={pick} onOrder={(ids) => void setPref("providers.order", ids).catch(() => {})} />
      {route.kind === "service" && serviceLoading === route.id && !serviceError && <span className="pr-bar-progress" aria-hidden="true" />}
    </>
  );

  const titlebarEnd = (
    <div className="pr-bar-end">
      {svc && blocked?.id === svc.id && (
        <span className="pr-blocked" role="status" data-testid="blocked">
          <span>{blocked.host} is outside {svc.name}</span>
          {blocked.canOpen && (
            <button type="button" className="pr-pill" onClick={() => { setBlocked(null); void hub.openBlocked().catch(() => {}); }}>
              Open in browser
            </button>
          )}
        </span>
      )}
      {svc && !mini && (
        <>
          {iconButton("Back", <BackIcon size={18} />, () => void hub.action(svc.id, "back"))}
          {iconButton("Forward", <ForwardIcon />, () => void hub.action(svc.id, "forward"))}
          {iconButton("Reload", <ReloadIcon />, () => void hub.action(svc.id, "reload"))}
          {iconButton(`Open ${svc.name} in your browser`, <OutIcon />, () => void hub.openExternally(svc.id).then(() => go({ kind: "home" })))}
          <span className="pr-bar-sep" aria-hidden="true" />
        </>
      )}
      {(mini || svc) && (
        <button type="button" className="pr-icon" aria-label={mini ? "Leave mini mode" : "Mini mode"} title={mini ? "Back to the full window" : `Small window that stays on top${miniKeys ? " (Ctrl+Alt+S from anywhere)" : ""}`} aria-pressed={mini} onClick={toggleMini} data-testid="mini">
          <MiniIcon />
        </button>
      )}
      {!mini && iconButton(updateWaiting ? "Settings, an update is available" : "Settings", <SettingsIcon />, () => go({ kind: "settings" }), updateWaiting)}
    </div>
  );

  // Stremio is Stream's own page, so its sections and its search sit in a row of that page. A service brings its own.
  const stremioRow =
    mini || svc || route.kind === "service" || route.kind === "player" || route.kind === "settings" ? undefined : (
      <div className="pr-stremio-row">
        <nav className="pr-bar-nav" aria-label="Stremio">
          {navItem("home", "Home")}
          {navItem("discover", "Discover")}
          {navItem("library", "Library")}
          {navItem("calendar", "Calendar")}
          {navItem("addons", "Add-ons")}
        </nav>
        <SearchField value={searchQuery} onChange={onQuery} onSubmit={() => searchQuery.trim() && go({ kind: "search" })} mod={mod} />
      </div>
    );

  const commands = [
    { id: "go.home", label: "Go to Home", group: "Go to", run: () => go({ kind: "home" }) },
    { id: "go.discover", label: "Go to Discover", group: "Go to", run: () => go({ kind: "discover" }) },
    { id: "go.calendar", label: "Go to Calendar", group: "Go to", run: () => go({ kind: "calendar" }) },
    { id: "go.search", label: "Go to Search", group: "Go to", run: () => go({ kind: "search" }) },
    { id: "go.library", label: "Go to Library", group: "Go to", run: () => go({ kind: "library" }) },
    { id: "go.addons", label: "Go to Add-ons", group: "Go to", run: () => go({ kind: "addons" }) },
    { id: "go.settings", label: "Open settings", group: "Go to", run: () => go({ kind: "settings" }) },
    ...sources.map((s, i) => ({
      id: `source.${s.id}`,
      label: `Go to ${s.name}`,
      group: "Providers",
      chord: i < 9 ? `${mod}+${i + 1}` : undefined,
      run: () => pick(s.id),
    })),
    ...(playing ? [{ id: "player.toggle", label: "Play or pause", group: "Player", run: () => void player.control({ action: "toggle-pause" }) }] : []),
  ];

  const openExternal = (url: string) => shell?.openExternal(url);
  return (
    <AppShell
      groups={[]}
      activeId={route.kind}
      onNavigate={() => {}}
      sidebar={false}
      sidebarToggle={false}
      titlebarStart={titlebarStart}
      title=""
      titlebarEnd={titlebarEnd}
      planeBar={stremioRow}
      commands={commands}
      bridge={shellBridge}
      platform={platform}
    >
      {playback.error && route.kind !== "player" && !svc && (
        <div className="pr-toast">
          <Notice kind="error">{playback.error} <button type="button" className="pr-link" onClick={clearPlaybackError}>Close</button></Notice>
        </div>
      )}
      {route.kind === "home" && <Home servicesById={byId} onOpen={openTitle} onOpenService={(id) => void openService(id)} onDiscover={toDiscover} onCalendar={() => go({ kind: "calendar" })} onAddons={toAddons} />}
      {route.kind === "discover" && <Discover onOpen={openMeta} />}
      {route.kind === "calendar" && <Calendar onOpen={openTitle} onDiscover={() => toDiscover("series")} />}
      {route.kind === "search" && (
        <Search
          services={shown}
          query={searchQuery}
          onOpenMeta={openMeta}
          onServiceSearch={(id, q) => void openService(id, q)}
        />
      )}
      {route.kind === "library" && <Library onOpenMeta={openMeta} onPlaying={toPlayer} />}
      {route.kind === "addons" && <Addons onConfigure={(address, installed) => go({ kind: "addon-config", address, installed })} />}
      {route.kind === "addon-config" && isTorrentio(route.address) && <TorrentioSettings key={route.address} address={route.address} openExternal={openExternal} onDone={toAddons} />}
      {route.kind === "addon-config" && !isTorrentio(route.address) && <AddonConfig key={route.address} address={route.address} installed={route.installed} onDone={toAddons} />}
      {route.kind === "detail" && (
        <Detail
          key={`${route.type}:${route.id}:${route.videoId ?? ""}`}
          type={route.type}
          id={route.id}
          videoId={route.videoId}
          autoplay={route.autoplay}
          backLabel={trail.at(-1)?.kind === "detail" ? "Back" : PAGE_NAME[trail.at(-1)?.kind ?? "home"] ?? "Home"}
          services={shown}
          onPlaying={toPlayer}
          onBack={goBack}
          onOpen={openTitle}
          onServiceSearch={(id, q) => void openService(id, q)}
          openExternal={(url) => void openExternal(url)}
        />
      )}
      {route.kind === "service" && svc && <ServiceView key={svc.id} info={svc} state={stateOf(svc.id)} error={serviceError} />}
      {route.kind === "player" && playerView && <Player view={playerView} mini={mini} onMini={toggleMini} onBack={leavePlayer} onNext={toNext} />}
      {route.kind === "settings" && (
        <div className="pr-settings-wrap">
          <AppSettings services={list} hidden={hidden} onShow={setProviderShown} />
          <SettingsPanel
            backend={preferences.panelBackend}
            sections={standardSections({
              appearance: false,
              updates: { client: updates, currentVersion: version, onRestart: restart, render: ({ card }) => <>{card}<UpdateSwitch /></> },
              about: { appName: "Stream", version, platform, openExternal },
              license: phase.licensing ? { client: license, openExternal } : false,
              legal: { documents: legalDocuments, openExternal },
            })}
          />
        </div>
      )}
    </AppShell>
  );
}

function UpdateSwitch() {
  const on = usePref("updates.check");
  const label = "Check for updates automatically";
  return (
    <SettingRow id="updates.check" label={label} description="Asks for the newest version after start and every six hours. It never downloads or installs by itself.">
      <Toggle label={label} checked={on} onChange={(v) => void setPref("updates.check", v).catch(() => {})} />
    </SettingRow>
  );
}
