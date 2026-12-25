// The source switcher: a button in the bar and a tray that drops below it. The tray is a row of the layout (the
// shell's plane bar), so it pushes the content down instead of covering it: HTML cannot draw over a native service
// view. Stremio is the first source; every service follows in registry order,
// the DRM check included: the playback matrix starts from it, and the registry drops it after that.
import type { HubState, ServiceInfo, ServiceState } from "../lib/api";

export const STREMIO = "stremio";

export type Source = { id: string; name: string; short: string; backend: ServiceInfo["backend"] };

export function sourcesOf(list: ServiceInfo[]): Source[] {
  return [
    { id: STREMIO, name: "Stremio", short: "S", backend: "embedded" },
    ...list.map((s) => ({ id: s.id, name: s.name, short: s.short, backend: s.backend })),
  ];
}

const clock = (sec: number) => `${Math.floor(sec / 60)}:${String(Math.max(0, Math.floor(sec % 60))).padStart(2, "0")}`;

function stateLine(source: Source, state: ServiceState | undefined, current: boolean): { text: string; dot?: "ok" | "warn" } {
  if (source.id === STREMIO) return current ? { text: "Showing now", dot: "ok" } : { text: "Home, library, add-ons" };
  if (source.backend === "external") return { text: "Opens in your browser ↗" };
  switch (state?.status) {
    case "active":
      return { text: "Showing now", dot: "ok" };
    case "warm":
      return { text: state.closesInSeconds != null ? `Kept ready for ${clock(state.closesInSeconds)}` : "Kept ready", dot: "warn" };
    case "background":
      return { text: "Playing", dot: "ok" };
    default:
      return { text: "Closed" };
  }
}

export function SwitcherButton(props: { source: Source; open: boolean; onToggle: () => void }) {
  return (
    <button
      type="button"
      className="pr-switcher"
      aria-expanded={props.open}
      aria-controls="pr-tray"
      aria-label={`Source: ${props.source.name}. Switch source`}
      onClick={props.onToggle}
      data-testid="source-switcher"
    >
      <span className={`pr-mono${props.source.id === STREMIO ? " pr-mono-accent" : ""}`}>{props.source.short}</span>
      <span className="pr-switcher-name">{props.source.name}</span>
      <span aria-hidden="true" className="pr-chevron">⌄</span>
    </button>
  );
}

export type TrayAction = { label: string; icon: string; danger?: boolean; hint?: string; run: () => void };

export function Tray(props: {
  sources: Source[];
  hub: HubState | null;
  currentId: string;
  mod: string;
  actions: TrayAction[];
  onPick: (id: string) => void;
}) {
  const current = props.sources.find((s) => s.id === props.currentId);
  return (
    <div id="pr-tray" className="pr-tray" role="region" aria-label="Sources" data-testid="tray">
      <div className="pr-tiles" role="list">
        {props.sources.map((s, i) => {
          const isCurrent = s.id === props.currentId;
          const line = stateLine(s, props.hub?.services.find((x) => x.id === s.id), isCurrent);
          return (
            <button
              key={s.id}
              type="button"
              role="listitem"
              className={`pr-tile${isCurrent ? " pr-tile-on" : ""}`}
              aria-current={isCurrent ? "true" : undefined}
              onClick={() => props.onPick(s.id)}
              data-testid={`tile-${s.id}`}
            >
              <span className={`pr-mono${s.id === STREMIO ? " pr-mono-accent" : ""}`}>{s.short}</span>
              {i < 9 && <kbd className="pr-kbd">{props.mod}+{i + 1}</kbd>}
              <span className="pr-tile-text">
                <b>{s.name}</b>
                <small>
                  {line.dot && <span className={`pr-dot pr-dot-${line.dot}`} aria-hidden="true" />}
                  {line.text}
                </small>
              </span>
            </button>
          );
        })}
      </div>
      {props.actions.length > 0 && current && (
        <div className="pr-tray-side">
          <h3>{current.name}</h3>
          {props.actions.map((a) => (
            <button key={a.label} type="button" className={`pr-tray-action${a.danger ? " pr-danger" : ""}`} onClick={a.run}>
              <span aria-hidden="true" className="pr-tray-icon">{a.icon}</span>
              <span>{a.label}</span>
              {a.hint && <kbd className="pr-kbd">{a.hint}</kbd>}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
