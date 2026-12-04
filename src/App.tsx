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

import { errorText, on, player, services as hub, type HubState, type MediaRef, type MetaPreview, type NextVideo, type PlayerView, type ProgressItem, type ServiceInfo } from "./lib/api";
import { Button, Modal } from "./components/ui";
import { STREMIO, SwitcherButton, Tray, sourcesOf, type TrayAction } from "./components/SourceSwitcher";
import SearchField from "./components/SearchField";
import Home from "./views/Home";
import Search from "./views/Search";
import Library from "./views/Library";
import Addons from "./views/Addons";
import Detail from "./views/Detail";
import ServiceView from "./views/ServiceView";
import Player from "./views/Player";
import AppSettings from "./views/AppSettings";

// Routes: Stremio's pages, a service (its native page fills the plane), a title's detail page, the player and settings.
type Route =
  | { kind: "home" | "search" | "library" | "addons" | "player" | "settings" }
  | { kind: "detail"; type: string; id: string; videoId?: string; autoplay?: boolean }
  | { kind: "service"; id: string };

type Phase = { kind: "loading" } | { kind: "setup" | "app"; licensing: boolean } | { kind: "error"; message: string };

export default function App() {
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });
  const [route, setRoute] = useState<Route>({ kind: "home" });
  const [list, setList] = useState<ServiceInfo[]>([]);
  const [hubState, setHubState] = useState<HubState | null>(null);
  const [playerView, setPlayerView] = useState<PlayerView | null>(null);
  const [serviceError, setServiceError] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const [trayOpen, setTrayOpen] = useState(false);
  const [confirmSignOut, setConfirmSignOut] = useState<string | null>(null);
  const platform = detectPlatform();
  const mod = platform === "macos" ? "⌘" : "Ctrl";

  useEffect(() => {
    let live = true;
    void (async () => {
      try {
        const licensing = await licensingEnabled();
        const state = (await settings.load()).values["onboarding.state"] as PersistedOnboardingState | undefined;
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
    const offHub = on<HubState>("service-states", setHubState);
    const offPlayer = on<PlayerView>("player-state", setPlayerView);
    return () => { offHub(); offPlayer(); };
  }, [phase.kind]);

  const byId = useMemo(() => new Map(list.map((s) => [s.id, s])), [list]);
  const sources = useMemo(() => sourcesOf(list), [list]);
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
      setTrayOpen(false);
      if (id === STREMIO) go(route.kind === "service" ? { kind: "home" } : route);
      else void openService(id);
    },
    [go, openService, route],
  );

  // Ctrl/⌘ J toggles the tray, Ctrl/⌘ 1-9 switch source directly, Escape closes the tray.
  useEffect(() => {
    if (phase.kind !== "app") return;
    const key = (e: KeyboardEvent) => {
      const modDown = platform === "macos" ? e.metaKey : e.ctrlKey;
      if (modDown && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "j") {
        e.preventDefault();
        setTrayOpen((o) => !o);
      } else if (modDown && !e.altKey && /^[1-9]$/.test(e.key)) {
        const s = sources[Number(e.key) - 1];
        if (s) {
          e.preventDefault();
          pick(s.id);
        }
      } else if (e.key === "Escape" && trayOpen) {
        setTrayOpen(false);
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [phase.kind, platform, sources, pick, trayOpen]);

  if (phase.kind === "loading") return <p className="p-4" data-testid="loading">Loading…</p>;
  if (phase.kind === "error") return <p className="p-4" role="alert" data-testid="startup-error">{phase.message}</p>;
  if (phase.kind === "setup") return <Setup licensing={phase.licensing} onDone={() => setPhase({ kind: "app", licensing: phase.licensing })} />;

  const playing = !!playerView?.active;
  const svc = route.kind === "service" ? byId.get(route.id) : undefined;
  const current = sources.find((s) => s.id === (svc?.id ?? STREMIO)) ?? sources[0];

  const openMeta = (m: { type: string; id: string }) => go({ kind: "detail", type: m.type, id: m.id });
  // Resume plays the stream played last for that video, at the saved position; the page stays for picking when none is known.
  const resume = (p: ProgressItem) => go({ kind: "detail", type: p.type, id: p.mediaId, videoId: p.videoId ?? undefined, autoplay: true });
  const playNext = (m: MediaRef, next: NextVideo) =>
    m.mediaId && go({ kind: "detail", type: m.type ?? "series", id: m.mediaId, videoId: next.id, autoplay: true });
  const toPlayer = () => go({ kind: "player" });

  const onQuery = (q: string) => {
    setSearchQuery(q);
    if (!svc && q.trim().length >= 2 && route.kind !== "search") go({ kind: "search" });
  };
  const onSubmitSearch = (everywhere: boolean) => {
    const q = searchQuery.trim();
    if (!q) return;
    if (svc && svc.hasSearch && !everywhere) void openService(svc.id, q);
    else go({ kind: "search" });
  };

  const trayActions: TrayAction[] = svc
    ? [
        { label: `${svc.name} home page`, icon: "⌂", run: () => { setTrayOpen(false); void hub.action(svc.id, "home"); } },
        { label: "Open in browser", icon: "↗", run: () => { setTrayOpen(false); void hub.openExternally(svc.id); } },
        { label: `Sign out of ${svc.name}`, icon: "⎋", run: () => { setTrayOpen(false); setConfirmSignOut(svc.id); } },
        {
          label: `Close ${svc.name}`,
          icon: "✕",
          danger: true,
          run: () => {
            setTrayOpen(false);
            void hub.close(svc.id).then(() => go({ kind: "home" }));
          },
        },
      ]
    : [];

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

  const titlebarStart = (
    <div className="pr-bar-start">
      <SwitcherButton source={current} open={trayOpen} onToggle={() => setTrayOpen((o) => !o)} />
      <span className="pr-bar-sep" aria-hidden="true" />
      {svc ? (
        <>
          {iconButton("Back", "‹", () => void hub.action(svc.id, "back"))}
          {iconButton("Forward", "›", () => void hub.action(svc.id, "forward"))}
          {iconButton("Reload", "↻", () => void hub.action(svc.id, "reload"))}
        </>
      ) : (
        <nav className="pr-bar-nav" aria-label="Stremio">
          {navItem("home", "Home")}
          {navItem("library", "Library")}
          {navItem("addons", "Add-ons")}
        </nav>
      )}
    </div>
  );

  const titlebarEnd = (
    <div className="pr-bar-end">
      {playing && route.kind !== "player" && (
        <button type="button" className="pr-pill" onClick={toPlayer} data-testid="now-playing">
          <span aria-hidden="true">▶</span> {playerView?.media?.name ?? "Now playing"}
        </button>
      )}
      {iconButton("Settings", "⚙", () => go({ kind: "settings" }))}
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
      label: `Switch to ${s.name}`,
      group: "Sources",
      chord: i < 9 ? `${mod}+${i + 1}` : undefined,
      run: () => pick(s.id),
    })),
    ...(playing ? [{ id: "player.toggle", label: "Play or pause", group: "Player", run: () => void player.control({ action: "toggle-pause" }) }] : []),
  ];

  const signOutSvc = confirmSignOut ? byId.get(confirmSignOut) : undefined;
  const openExternal = (url: string) => shell?.openExternal(url);
  return (
    <AppShell
      groups={[]}
      activeId={route.kind}
      onNavigate={() => {}}
      sidebar={false}
      sidebarToggle={false}
      titlebarStart={titlebarStart}
      title={
        <SearchField
          value={searchQuery}
          placeholder={svc ? `Search ${svc.name}` : "Search films and series"}
          onChange={onQuery}
          onSubmit={onSubmitSearch}
        />
      }
      titleFill
      titlebarEnd={titlebarEnd}
      planeBar={
        trayOpen ? <Tray sources={sources} hub={hubState} currentId={current.id} mod={mod} actions={trayActions} onPick={pick} /> : undefined
      }
      commands={commands}
      bridge={shellBridge}
      platform={platform}
    >
      {route.kind === "home" && <Home servicesById={byId} onOpenMeta={openMeta} onOpenService={(id) => void openService(id)} onResume={resume} onAddons={() => go({ kind: "addons" })} />}
      {route.kind === "search" && (
        <Search
          services={list}
          query={searchQuery}
          onOpenMeta={(m: MetaPreview) => openMeta(m)}
          onServiceSearch={(id, q) => void openService(id, q)}
        />
      )}
      {route.kind === "library" && <Library onOpenMeta={openMeta} onPlaying={toPlayer} />}
      {route.kind === "addons" && <Addons />}
      {route.kind === "detail" && <Detail key={`${route.type}:${route.id}:${route.videoId ?? ""}`} type={route.type} id={route.id} videoId={route.videoId} autoplay={route.autoplay} onPlaying={toPlayer} onBack={() => go({ kind: "home" })} />}
      {route.kind === "service" && svc && <ServiceView key={svc.id} info={svc} state={stateOf(svc.id)} error={serviceError} />}
      {route.kind === "player" && playerView && <Player view={playerView} onClose={() => go({ kind: "home" })} onNext={playNext} />}
      {route.kind === "settings" && (
        <div className="pr-settings-wrap">
          <AppSettings services={list} />
          <SettingsPanel
            backend={settings}
            sections={standardSections({
              appearance: false,
              about: { appName: "PlayRight", version, platform, openExternal },
              license: phase.licensing ? { client: license, openExternal } : false,
              legal: { documents: legalDocuments, openExternal },
            })}
          />
        </div>
      )}
      {signOutSvc && (
        <Modal title={`Sign out of ${signOutSvc.name}?`} onClose={() => setConfirmSignOut(null)}>
          <p>This clears {signOutSvc.name}'s cookies and storage in PlayRight. Other services stay signed in.</p>
          <div className="pr-actions">
            <Button
              kind="danger"
              onClick={() => {
                const id = signOutSvc.id;
                setConfirmSignOut(null);
                void hub.close(id).then(() => hub.resetProfile(id)).then(() => go({ kind: "home" }));
              }}
            >
              Sign out
            </Button>
            <Button onClick={() => setConfirmSignOut(null)}>Cancel</Button>
          </div>
        </Modal>
      )}
    </AppShell>
  );
}
