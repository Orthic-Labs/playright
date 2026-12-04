import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import * as ipc from "./ipc";
import type { ServiceInfo, ServiceState, Status } from "./ipc";

const STATUS_TEXT: Record<Status, string> = {
  absent: "not loaded",
  active: "showing",
  warm: "paused, kept warm",
  background: "running in background",
};

export default function App() {
  const [services, setServices] = useState<ServiceInfo[]>([]);
  const [states, setStates] = useState<Record<string, ServiceState>>({});
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");

  // Rust only sends state on a transition. Countdowns tick locally from the
  // moment a snapshot arrived, and only while something is actually warm.
  const [receivedAt, setReceivedAt] = useState(() => Date.now());
  const [now, setNow] = useState(() => Date.now());

  const applyStates = useCallback((list: ServiceState[]) => {
    const t = Date.now();
    setReceivedAt(t);
    setNow(t);
    setStates(Object.fromEntries(list.map((s) => [s.id, s])));
  }, []);

  const anyWarm = useMemo(() => Object.values(states).some((s) => s.status === "warm"), [states]);
  useEffect(() => {
    if (!anyWarm) return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [anyWarm]);
  const elapsed = Math.max(0, Math.floor((now - receivedAt) / 1000));

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    ipc.listServices().then(setServices).catch((e) => setError(String(e)));
    ipc.serviceStates().then(applyStates).catch((e) => setError(String(e)));
    ipc.onServiceStates(applyStates).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [applyStates]);

  // Rust is the source of truth for what is showing.
  const activeId = useMemo(
    () => Object.values(states).find((s) => s.status === "active")?.id ?? null,
    [states],
  );
  const active = services.find((s) => s.id === activeId) ?? null;

  const run = useCallback(async (action: () => Promise<unknown>) => {
    setError(null);
    try {
      await action();
    } catch (e) {
      setError(String(e));
    }
  }, []);

  const open = useCallback((id: string) => run(() => ipc.openService(id)), [run]);
  const goHome = useCallback(() => run(() => ipc.showHome()), [run]);

  // Ctrl/Cmd+1..9 switch, Ctrl/Cmd+0 goes Home. These only fire while the
  // shell has keyboard focus; once a service page has focus, its web view
  // receives the keys. App-wide shortcuts are M1 work (global-shortcut plugin).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return;
      if (e.key === "0") {
        e.preventDefault();
        void goHome();
        return;
      }
      const n = Number.parseInt(e.key, 10);
      if (n >= 1 && n <= services.length) {
        e.preventDefault();
        void open(services[n - 1].id);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [services, open, goHome]);

  const onSearch = (e: FormEvent) => {
    e.preventDefault();
    if (active && query.trim()) void run(() => ipc.searchService(active.id, query));
  };

  const main = services.filter((s) => s.kind !== "test");
  const tests = services.filter((s) => s.kind === "test");

  return (
    <div className="shell">
      <nav className="rail" aria-label="Services">
        <button
          className="rail-btn"
          aria-current={activeId === null}
          aria-label="Home"
          title="Home (Ctrl/Cmd+0)"
          onClick={() => void goHome()}
        >
          Home
        </button>
        <div className="rail-sep" />
        {main.map((s) => (
          <RailButton key={s.id} svc={s} state={states[s.id]} active={s.id === activeId} onOpen={open} />
        ))}
        {tests.length > 0 && <div className="rail-sep" />}
        {tests.map((s) => (
          <RailButton key={s.id} svc={s} state={states[s.id]} active={s.id === activeId} onOpen={open} />
        ))}
      </nav>

      <header className="top">
        <h1>{active ? active.name : "Media Hub"}</h1>
        {active ? (
          <>
            <button className="btn" aria-label="Back" title="Back" onClick={() => void run(() => ipc.serviceAction(active.id, "back"))}>
              ←
            </button>
            <button className="btn" aria-label="Forward" title="Forward" onClick={() => void run(() => ipc.serviceAction(active.id, "forward"))}>
              →
            </button>
            <button className="btn" aria-label="Reload" title="Reload" onClick={() => void run(() => ipc.serviceAction(active.id, "reload"))}>
              ↻
            </button>
            <button className="btn" onClick={() => void run(() => ipc.serviceAction(active.id, "home"))}>
              Start page
            </button>
            {active.hasSearch && (
              <form className="search-form" onSubmit={onSearch}>
                <input
                  className="search"
                  type="search"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={`Search ${active.name}`}
                  aria-label={`Search ${active.name}`}
                  maxLength={200}
                />
              </form>
            )}
            <span className="spacer" />
            {error && <span className="badge warn" title={error}>error</span>}
            <button className="btn" title="Open this page in your default browser" onClick={() => void run(() => ipc.openExternally(active.id))}>
              Open in browser
            </button>
            <button className="btn" title="Destroy this web view. You stay signed in." onClick={() => void run(() => ipc.closeService(active.id))}>
              Close
            </button>
          </>
        ) : (
          <span className="spacer" />
        )}
      </header>

      {/* Covered by the service web view whenever a service is showing. */}
      <main className="content">
        <h2>Home</h2>
        <p className="lead">
          M0/M1 harness. Open each service, sign in, and play a real title. Record what you see in
          docs/04-VERIFICATION.md. Nothing below is a claim that a service works here.
        </p>
        {error && <p className="error" role="alert">{error}</p>}
        <div className="cards">
          {services.map((s) => (
            <ServiceCard
              key={s.id}
              svc={s}
              state={states[s.id]}
              elapsed={elapsed}
              onOpen={open}
              onClose={(id) => run(() => ipc.closeService(id))}
            />
          ))}
        </div>
      </main>
    </div>
  );
}

function RailButton(props: {
  svc: ServiceInfo;
  state: ServiceState | undefined;
  active: boolean;
  onOpen: (id: string) => void;
}) {
  const { svc, state, active, onOpen } = props;
  const status = state?.status ?? "absent";
  return (
    <button
      className="rail-btn"
      aria-current={active}
      aria-label={`${svc.name}, ${STATUS_TEXT[status]}`}
      title={`${svc.name} (${STATUS_TEXT[status]})${svc.backend === "external" ? ", opens in browser" : ""}`}
      onClick={() => onOpen(svc.id)}
    >
      {svc.short}
      {status !== "absent" && <span className={`dot ${status}`} />}
    </button>
  );
}

function ServiceCard(props: {
  svc: ServiceInfo;
  state: ServiceState | undefined;
  elapsed: number;
  onOpen: (id: string) => void;
  onClose: (id: string) => void;
}) {
  const { svc, state, elapsed, onOpen, onClose } = props;
  const status = state?.status ?? "absent";
  const hosts = state?.offListHosts ?? [];
  const closesIn = state?.closesInSeconds != null ? Math.max(0, state.closesInSeconds - elapsed) : null;
  return (
    <section className="card">
      <header>
        <h3>{svc.name}</h3>
        {svc.backend === "external" && <span className="badge warn">external browser</span>}
        <span className="badge">
          {STATUS_TEXT[status]}
          {closesIn != null ? `, closes in ${closesIn}s` : ""}
        </span>
      </header>
      {state?.error && (
        <p className="error" role="alert">
          {state.error}
        </p>
      )}
      {svc.notes && <p>{svc.notes}</p>}
      <p>
        On switch away:{" "}
        {svc.background === "keep-playing"
          ? "keeps playing on Home; paused when another service opens"
          : svc.background === "close"
            ? "closed immediately"
            : "paused, then closed"}
        .
      </p>
      {hosts.length > 0 && (
        <p>
          Reached hosts that are not on its allow-list (add the ones that belong to sign-in):{" "}
          <code>{hosts.join(", ")}</code>
        </p>
      )}
      <div className="row">
        <button className="btn" onClick={() => onOpen(svc.id)}>
          Open
        </button>
        <button className="btn" disabled={status === "absent"} onClick={() => onClose(svc.id)}>
          Close
        </button>
      </div>
    </section>
  );
}
