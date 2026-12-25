import { useCallback, useEffect, useMemo, useState } from "react";
import { AppShell } from "@rightkit/react-shell/react";
import type { PersistedOnboardingState } from "@rightkit/onboarding";
import { SettingsPanel, standardSections } from "@rightkit/settings-ui";
import "@rightkit/settings-ui/settings.css";
import { legalDocuments } from "./lib/legal";
import { detectPlatform } from "./lib/platform";
import { license, licensingEnabled, settings } from "./lib/services";
import { shell, shellBridge } from "./lib/shell";
import Setup, { setupComplete } from "./Setup";
import { version } from "../package.json";

import { errorText, on, player, setMini, miniHasShortcut, type Blocked, services as hub, type HubState, type MediaRef, type MetaPreview, type NextVideo, type PlayerView, type ProgressItem, type ServiceInfo, type Addon } from "./lib/api";
import { ProviderBar, STREMIO, sourcesOf } from "./components/ProviderBar";
import SearchField from "./components/SearchField";
import Home from "./views/Home";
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
  | { kind: "home" | "search" | "library" | "addons" | "player" | "settings" }
  | { kind: "detail"; type: string; id: string; videoId?: string; autoplay?: boolean }
  | { kind: "service"; id: string }
  | { kind: "addon-config"; address: string; installed?: Addon };

type Phase = { kind: "loading" } | { kind: "setup" | "app"; licensing: boolean } | { kind: "error"; message: string };

export default function App() {
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });
  const [route, setRoute] = useState<Route>({ kind: "home" });
  const [list, setList] = useState<ServiceInfo[]>([]);
  const [hidden, setHidden] = useState<string[]>([]);
  const [hubState, setHubState] = useState<HubState | null>(null);
  const [playerView, setPlayerView] = useState<PlayerView | null>(null);
  const [serviceError, setServiceError] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const [blocked, setBlocked] = useState<Blocked | null>(null);
  const [mini, setMiniOn] = useState(false);
  const [miniKeys, setMiniKeys] = useState(false);
  const platform = detectPlatform();
  const mod = platform === "macos" ? "⌘" : "Ctrl";

  useEffect(() => {
    let live = true;
    void (async () => {
      try {
        const licensing = await licensingEnabled();
        const { values } = await settings.load();
        const state = values["onboarding.state"] as PersistedOnboardingState | undefined;
        const off = values["providers.hidden"];
        if (live && Array.isArray(off)) setHidden(off.filter((id): id is string => typeof id === "string"));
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
    miniHasShortcut().then(setMiniKeys).catch(() => {});
    const offHub = on<HubState>("service-states", setHubState);
    const offPlayer = on<PlayerView>("player-state", setPlayerView);
    const offBlocked = on<Blocked>("service-blocked", setBlocked);
    const offMini = on<boolean>("mini-mode", setMiniOn);
    return () => { offHub(); offPlayer(); offBlocked(); offMini(); };
  }, [phase.kind]);

  const shown = useMemo(() => list.filter((s) => !hidden.includes(s.id)), [list, hidden]);
  const byId = useMemo(() => new Map(shown.map((s) => [s.id, s])), [shown]);
  const sources = useMemo(() => sourcesOf(shown), [shown]);
  const stateOf = (id: string) => hubState?.services.find((s) => s.id === id);

  // Leaving a service shows the app's own page again; the service stays warm per its lifecycle.
  const go = useCallback(
    (next: Route) => {
      if (route.kind === "service" && next.kind !== "service") void hub.home().catch(() => {});
      setRoute(next);
    },
    [route.kind],
  );

  const openService = useCallback(async (id: string, query?: string) => {
    setServiceError("");
    try {
      if (query) {
        await hub.search(id, query);
        setRoute({ kind: "service", id });
        return;
      }
      const opened = await hub.open(id);
      if (opened === "embedded") setRoute({ kind: "service", id });
    } catch (e) {
      setServiceError(errorText(e));
      setRoute({ kind: "service", id });
    }
  }, []);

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
    await settings.patch({ "providers.hidden": next });
    setHidden(next);
    if (!show) await hub.close(id);
  };

  const openMeta = (m: { type: string; id: string }) => go({ kind: "detail", type: m.type, id: m.id });
  // Resume plays the stream played last for that video, at the saved position; the page stays for picking when none is known.
  const resume = (p: ProgressItem) => go({ kind: "detail", type: p.type, id: p.mediaId, videoId: p.videoId ?? undefined, autoplay: true });
  const playNext = (m: MediaRef, next: NextVideo) =>
    m.mediaId && go({ kind: "detail", type: m.type ?? "series", id: m.mediaId, videoId: next.id, autoplay: true });
  const toPlayer = () => go({ kind: "player" });

  const onQuery = (q: string) => {
    setSearchQuery(q);
    if (q.trim().length >= 2 && route.kind !== "search") go({ kind: "search" });
  };

  const navItem = (kind: "home" | "library" | "addons", label: string) => (
    <button
      key={kind}
      type="button"
      className={`pr-nav${route.kind === kind ? " pr-nav-on" : ""}`}
      aria-current={route.kind === kind ? "page" : undefined}
      onClick={() => go({ kind })}
    >
      {label}
    </button>
  );
  const iconButton = (label: string, glyph: string, run: () => void) => (
    <button type="button" className="pr-icon" aria-label={label} title={label} onClick={run}>
      {glyph}
    </button>
  );

  const toggleMini = () => void setMini(!mini).catch(() => {});

  const titlebarStart = mini ? undefined : <ProviderBar sources={sources} hub={hubState} currentId={currentId} mod={mod} onPick={pick} />;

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
          {iconButton("Back", "‹", () => void hub.action(svc.id, "back"))}
          {iconButton("Forward", "›", () => void hub.action(svc.id, "forward"))}
          {iconButton("Reload", "↻", () => void hub.action(svc.id, "reload"))}
          {iconButton(`Open ${svc.name} in your browser`, "↗", () => void hub.openExternally(svc.id).then(() => go({ kind: "home" })))}
          <span className="pr-bar-sep" aria-hidden="true" />
        </>
      )}
      {playing && route.kind !== "player" && !mini && (
        <button type="button" className="pr-pill" onClick={toPlayer} data-testid="now-playing" title={playerView?.media?.name} aria-label={`Now playing: ${playerView?.media?.name ?? "open the player"}`}>
          <span aria-hidden="true">▶</span> <span className="pr-pill-name">{playerView?.media?.name ?? "Now playing"}</span>
        </button>
      )}
      {(mini || svc || route.kind === "player") && (
        <button type="button" className="pr-icon" aria-label={mini ? "Leave mini mode" : "Mini mode"} title={mini ? "Back to the full window" : `Small window that stays on top${miniKeys ? " (Ctrl+Alt+S from anywhere)" : ""}`} aria-pressed={mini} onClick={toggleMini} data-testid="mini">
          {mini ? "◳" : "◱"}
        </button>
      )}
      {!mini && iconButton("Settings", "⚙", () => go({ kind: "settings" }))}
    </div>
  );

  // Stremio is Stream's own page, so its sections and its search sit in a row of that page. A service brings its own.
  const stremioRow =
    mini || svc || route.kind === "service" || route.kind === "player" || route.kind === "settings" ? undefined : (
      <div className="pr-stremio-row">
        <nav className="pr-bar-nav" aria-label="Stremio">
          {navItem("home", "Home")}
          {navItem("library", "Library")}
          {navItem("addons", "Add-ons")}
        </nav>
        <SearchField value={searchQuery} onChange={onQuery} onSubmit={() => searchQuery.trim() && go({ kind: "search" })} />
      </div>
    );

  const commands = [
    { id: "go.home", label: "Go to Home", group: "Go to", run: () => go({ kind: "home" }) },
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
      {route.kind === "home" && <Home servicesById={byId} onOpenMeta={openMeta} onOpenService={(id) => void openService(id)} onResume={resume} onAddons={() => go({ kind: "addons" })} />}
      {route.kind === "search" && (
        <Search
          services={shown}
          query={searchQuery}
          onOpenMeta={(m: MetaPreview) => openMeta(m)}
          onServiceSearch={(id, q) => void openService(id, q)}
        />
      )}
      {route.kind === "library" && <Library onOpenMeta={openMeta} onPlaying={toPlayer} />}
      {route.kind === "addons" && <Addons onConfigure={(address, installed) => go({ kind: "addon-config", address, installed })} />}
      {route.kind === "addon-config" && isTorrentio(route.address) && <TorrentioSettings key={route.address} address={route.address} openExternal={openExternal} onDone={toAddons} />}
      {route.kind === "addon-config" && !isTorrentio(route.address) && <AddonConfig key={route.address} address={route.address} installed={route.installed} onDone={toAddons} />}
      {route.kind === "detail" && <Detail key={`${route.type}:${route.id}:${route.videoId ?? ""}`} type={route.type} id={route.id} videoId={route.videoId} autoplay={route.autoplay} onPlaying={toPlayer} onBack={() => go({ kind: "home" })} />}
      {route.kind === "service" && svc && <ServiceView key={svc.id} info={svc} state={stateOf(svc.id)} error={serviceError} />}
      {route.kind === "player" && playerView && <Player view={playerView} onClose={() => go({ kind: "home" })} onNext={playNext} />}
      {route.kind === "settings" && (
        <div className="pr-settings-wrap">
          <AppSettings services={list} hidden={hidden} onShow={setProviderShown} />
          <SettingsPanel
            backend={settings}
            sections={standardSections({
              appearance: false,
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
