import { useCallback, useEffect, useMemo, useState } from "react";
import type { NavGroup } from "@rightkit/react-shell";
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

import { errorText, on, player, services as hub, type HubState, type MetaPreview, type PlayerView, type ProgressItem, type ServiceInfo } from "./lib/api";
import { Button } from "./components/ui";
import Home from "./views/Home";
import Search from "./views/Search";
import Library from "./views/Library";
import Addons from "./views/Addons";
import Detail from "./views/Detail";
import ServiceView from "./views/ServiceView";
import Player from "./views/Player";
import AppSettings from "./views/AppSettings";

// Routes: the Watch destinations, a service (`svc:<id>`), a title's detail page, the player and settings.
type Route =
  | { kind: "home" | "search" | "library" | "addons" | "player" | "settings" }
  | { kind: "detail"; type: string; id: string }
  | { kind: "service"; id: string };

const routeId = (r: Route) => (r.kind === "service" ? `svc:${r.id}` : r.kind === "detail" ? "home" : r.kind);
const STATUS_DOT: Record<string, string> = { active: "●", warm: "◐", background: "♪" };

type Phase = { kind: "loading" } | { kind: "setup" | "app"; licensing: boolean } | { kind: "error"; message: string };

export default function App() {
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });
  const [route, setRoute] = useState<Route>({ kind: "home" });
  const [list, setList] = useState<ServiceInfo[]>([]);
  const [hubState, setHubState] = useState<HubState | null>(null);
  const [playerView, setPlayerView] = useState<PlayerView | null>(null);
  const [serviceError, setServiceError] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const platform = detectPlatform();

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
  const stateOf = (id: string) => hubState?.services.find((s) => s.id === id);

  // Leaving a service shows the app's own page again; the service stays warm per its lifecycle.
  const go = useCallback(
    (next: Route) => {
      if (route.kind === "service" && next.kind !== "service") void hub.home().catch(() => {});
      setRoute(next);
    },
    [route.kind],
  );

  const openService = useCallback(
    async (id: string, query?: string) => {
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
    },
    [],
  );

  if (phase.kind === "loading") return <p className="p-4" data-testid="loading">Loading…</p>;
  if (phase.kind === "error") return <p className="p-4" role="alert" data-testid="startup-error">{phase.message}</p>;
  if (phase.kind === "setup") return <Setup licensing={phase.licensing} onDone={() => setPhase({ kind: "app", licensing: phase.licensing })} />;

  const playing = !!playerView?.active;
  const groups: NavGroup[] = [
    {
      title: "Watch",
      items: [
        { id: "home", label: "Home" },
        { id: "search", label: "Search", keywords: ["find"] },
        { id: "library", label: "Library", keywords: ["files", "local"] },
        { id: "addons", label: "Add-ons" },
        { id: "player", label: "Now playing", hidden: !playing, badge: playing ? "▶" : undefined },
      ],
    },
    {
      title: "Services",
      items: list
        .filter((s) => s.kind !== "test")
        .map((s) => {
          const st = stateOf(s.id)?.status;
          return {
            id: `svc:${s.id}`,
            label: s.name,
            badge: s.backend === "external" ? "↗" : st && st !== "absent" ? STATUS_DOT[st] : undefined,
            ariaLabel: st && st !== "absent" ? `${s.name}, ${st}` : s.name,
          };
        }),
    },
  ];

  const navigate = (id: string) => {
    if (id.startsWith("svc:")) void openService(id.slice(4));
    else go({ kind: id as "home" });
  };

  const openMeta = (m: { type: string; id: string }) => go({ kind: "detail", type: m.type, id: m.id });
  const resume = (p: ProgressItem) => go({ kind: "detail", type: p.type, id: p.mediaId });
  const toPlayer = () => go({ kind: "player" });

  const svc = route.kind === "service" ? byId.get(route.id) : undefined;
  const titlebarEnd = svc ? (
    <div className="pr-svc-controls">
      <Button title="Back" onClick={() => hub.action(svc.id, "back")}>‹</Button>
      <Button title="Forward" onClick={() => hub.action(svc.id, "forward")}>›</Button>
      <Button title="Reload" onClick={() => hub.action(svc.id, "reload")}>↻</Button>
      <Button title="Service home" onClick={() => hub.action(svc.id, "home")}>⌂</Button>
      <Button title="Open in browser" onClick={() => hub.openExternally(svc.id)}>↗</Button>
      <Button title="Close service" kind="danger" onClick={async () => { await hub.close(svc.id); go({ kind: "home" }); }}>✕</Button>
    </div>
  ) : playing && route.kind !== "player" ? (
    <Button onClick={toPlayer} testId="now-playing">▶ {playerView?.media?.name}</Button>
  ) : undefined;

  const title =
    svc?.name ??
    ({ home: "Home", search: "Search", library: "Library", addons: "Add-ons", player: "Now playing", settings: "Settings", detail: "" } as Record<string, string>)[route.kind];

  const openExternal = (url: string) => shell?.openExternal(url);
  return (
    <AppShell
      title={title}
      groups={groups}
      activeId={routeId(route)}
      onNavigate={navigate}
      onOpenSettings={() => go({ kind: "settings" })}
      settingsActive={route.kind === "settings"}
      titlebarEnd={titlebarEnd}
      searchMode="palette"
      bridge={shellBridge}
      platform={platform}
    >
      {route.kind === "home" && <Home servicesById={byId} onOpenMeta={openMeta} onOpenService={(id) => void openService(id)} onResume={resume} />}
      {route.kind === "search" && (
        <Search
          services={list}
          initial={searchQuery}
          onOpenMeta={(m: MetaPreview) => openMeta(m)}
          onServiceSearch={(id, q) => { setSearchQuery(q); void openService(id, q); }}
        />
      )}
      {route.kind === "library" && <Library onOpenMeta={openMeta} onPlaying={toPlayer} />}
      {route.kind === "addons" && <Addons />}
      {route.kind === "detail" && <Detail key={`${route.type}:${route.id}`} type={route.type} id={route.id} onPlaying={toPlayer} />}
      {route.kind === "service" && svc && <ServiceView key={svc.id} info={svc} state={stateOf(svc.id)} error={serviceError} />}
      {route.kind === "player" && playerView && <Player view={playerView} onClose={() => go({ kind: "home" })} />}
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
    </AppShell>
  );
}
