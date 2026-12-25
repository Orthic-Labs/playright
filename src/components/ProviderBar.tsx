// The sources, one icon each, in the title bar: Stremio first, then the services in the person's order. One click goes to
// that source; clicking the one that is showing goes to its home page. Dragging an icon, or Alt and an arrow key, moves it.
import { useRef, useState } from "react";
import type { ServiceInfo } from "../lib/api";

export const STREMIO = "stremio";
const STREMIO_ICON = "https://web.stremio.com/images/icon.png";
/** Pointer travel before a press becomes a drag. */
const DRAG_PX = 8;

export type Source = { id: string; name: string; short: string; icon?: string | null };

/** Every service, those the person ordered first and new ones after them. */
export function inPersonOrder(list: ServiceInfo[], order: string[]): ServiceInfo[] {
  const at = (id: string) => {
    const i = order.indexOf(id);
    return i < 0 ? order.length : i;
  };
  return [...list].sort((a, b) => at(a.id) - at(b.id));
}

export function sourcesOf(list: ServiceInfo[]): Source[] {
  return [{ id: STREMIO, name: "Stremio", short: "St", icon: STREMIO_ICON }, ...list.map(({ id, name, short, icon }) => ({ id, name, short, icon }))];
}

/** The service's own site icon; its letters until that loads, and for good when it cannot. */
function SourceIcon({ source }: { source: Source }) {
  const [state, setState] = useState<"wait" | "small" | "full" | "none">(source.icon ? "wait" : "none");
  return (
    <span className="pr-mark" data-source={source.id} data-icon={state} aria-hidden="true">
      {(state === "wait" || state === "none") && source.short}
      {source.icon && state !== "none" && (
        <img
          src={source.icon}
          alt=""
          draggable={false}
          referrerPolicy="no-referrer"
          onLoad={(e) => setState(e.currentTarget.naturalWidth < 32 ? "small" : "full")}
          onError={() => setState("none")}
        />
      )}
    </span>
  );
}

export function ProviderBar(props: { sources: Source[]; currentId: string; mod: string; onPick: (id: string) => void; onOrder: (ids: string[]) => void }) {
  const [moving, setMoving] = useState<{ id: string; order: string[] } | null>(null);
  const press = useRef<{ id: string; x: number } | null>(null);
  const dragged = useRef(false);
  const ids = props.sources.map((s) => s.id);
  const order = moving?.order ?? ids;
  const shown = order.flatMap((id) => props.sources.find((s) => s.id === id) ?? []);

  /** Stremio stays first; the rest keep their order around the one that moves. */
  const placed = (list: string[], id: string, to: number) => {
    const rest = list.filter((x) => x !== id);
    rest.splice(Math.max(1, Math.min(rest.length, to)), 0, id);
    return rest;
  };
  const save = (list: string[]) => props.onOrder(list.filter((id) => id !== STREMIO));

  return (
    <nav
      className="pr-providers"
      aria-label="Sources"
      data-testid="providers"
      onPointerMove={(e) => {
        const p = press.current;
        if (!p || p.id === STREMIO) return;
        if (!moving && Math.abs(e.clientX - p.x) < DRAG_PX) return;
        dragged.current = true;
        const buttons = Array.from(e.currentTarget.querySelectorAll<HTMLElement>("[data-source]"));
        const to = buttons.filter((b) => b.dataset.source !== p.id && b.getBoundingClientRect().left + b.offsetWidth / 2 < e.clientX).length;
        setMoving({ id: p.id, order: placed(order, p.id, to) });
      }}
      onPointerUp={() => {
        press.current = null;
        if (moving) save(moving.order);
        setMoving(null);
      }}
      onPointerCancel={() => {
        press.current = null;
        setMoving(null);
      }}
    >
      {shown.map((s, i) => {
        const on = s.id === props.currentId;
        return (
          <button
            key={s.id}
            type="button"
            className={`pr-provider${on ? " pr-provider-on" : ""}${moving?.id === s.id ? " pr-provider-moving" : ""}`}
            aria-current={on ? "page" : undefined}
            aria-label={s.name}
            title={i < 9 ? `${s.name} (${props.mod}+${i + 1})` : s.name}
            data-source={s.id}
            data-testid={`provider-${s.id}`}
            onPointerDown={(e) => {
              dragged.current = false;
              if (e.button === 0) press.current = { id: s.id, x: e.clientX };
            }}
            onPointerLeave={(e) => {
              // Keep following the pointer once it is dragging.
              if (press.current?.id === s.id && !e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.setPointerCapture(e.pointerId);
            }}
            onClick={() => {
              if (!dragged.current) props.onPick(s.id);
              dragged.current = false;
            }}
            onKeyDown={(e) => {
              if (!e.altKey || s.id === STREMIO || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
              e.preventDefault();
              save(placed(ids, s.id, i + (e.key === "ArrowRight" ? 1 : -1)));
            }}
          >
            <SourceIcon source={s} />
            <span className="pr-provider-name" aria-hidden="true"><span>{s.name}</span></span>
          </button>
        );
      })}
    </nav>
  );
}
