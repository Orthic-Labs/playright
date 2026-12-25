// The providers, one button each, in the title bar: Stremio first, then the services in registry order. One click goes to
// that provider; clicking the one that is showing goes to its home page. Below 1100 px the names shorten to their marks.
import type { HubState, ServiceInfo, ServiceState } from "../lib/api";

export const STREMIO = "stremio";

export type Source = { id: string; name: string; short: string };

export function sourcesOf(list: ServiceInfo[]): Source[] {
  return [{ id: STREMIO, name: "Stremio", short: "St" }, ...list.map((s) => ({ id: s.id, name: s.name, short: s.short }))];
}

/** What a provider that is not showing is doing, in words; nothing when it is closed. */
function doing(state: ServiceState | undefined): string {
  return state?.status === "background" ? "playing" : "";
}

export function ProviderBar(props: { sources: Source[]; hub: HubState | null; currentId: string; mod: string; onPick: (id: string) => void }) {
  return (
    <nav className="pr-providers" aria-label="Providers" data-testid="providers">
      {props.sources.map((s, i) => {
        const on = s.id === props.currentId;
        const note = on ? "" : doing(props.hub?.services.find((x) => x.id === s.id));
        return (
          <button
            key={s.id}
            type="button"
            className={`pr-provider${on ? " pr-provider-on" : ""}`}
            aria-current={on ? "page" : undefined}
            aria-label={note ? `${s.name}, ${note}` : s.name}
            title={i < 9 ? `${s.name} (${props.mod}+${i + 1})` : s.name}
            onClick={() => props.onPick(s.id)}
            data-testid={`provider-${s.id}`}
          >
            <span className="pr-provider-name">{s.name}</span>
            <span className="pr-provider-short" aria-hidden="true">{s.short}</span>
            {note && <span className="pr-dot pr-dot-ok" aria-hidden="true" />}
          </button>
        );
      })}
    </nav>
  );
}
