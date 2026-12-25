// Small presentational pieces shared by the views. No state of record lives here.
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type ReactNode, type RefObject } from "react";
import type { MetaPreview, Rect } from "../lib/api";
import { services } from "../lib/api";
import { Trailer, useTrailersOn } from "./Trailer";

export function Button(props: {
  onClick?: () => void;
  children: ReactNode;
  kind?: "primary" | "ghost" | "danger";
  disabled?: boolean;
  title?: string;
  testId?: string;
}) {
  const kind = props.kind ?? "ghost";
  return (
    <button
      type="button"
      title={props.title}
      data-testid={props.testId}
      disabled={props.disabled}
      onClick={props.onClick}
      className={`pr-btn pr-btn-${kind}`}
    >
      {props.children}
    </button>
  );
}

export interface CardFacts {
  /** Corner note: "Film", "New", "Soon". */
  badge?: string;
  lead?: string;
  /** The lead is what the list is ordered by. */
  strong?: boolean;
  sub?: string;
  /** Not out yet: dimmed. */
  soon?: boolean;
  /** Where it plays, when that is known. */
  where?: string;
}

/** A title: 2:3 art, its name when the art has none, and what is worth knowing under it. */
export function Poster({ item, onOpen, facts = {} }: { item: MetaPreview; onOpen: (m: MetaPreview) => void; facts?: CardFacts }) {
  const { badge, lead, strong, sub, soon } = facts;
  const where = soon ? "Not available yet" : facts.where;
  return (
    <button
      type="button"
      className="pr-poster"
      onClick={() => onOpen(item)}
      aria-label={[item.name, badge, lead, sub, where].filter(Boolean).join(", ")}
      data-testid="poster"
      data-meta-id={item.id}
    >
      <span className={`pr-art${soon ? " pr-art-soon" : ""}`}>
        {item.poster ? <img src={item.poster} alt="" loading="lazy" referrerPolicy="no-referrer" /> : <span className="pr-art-fallback">{item.name}</span>}
        {badge && <span className="pr-art-badge">{badge}</span>}
      </span>
      <b className="pr-poster-name">{item.name}</b>
      {lead && <span className={`pr-poster-sub${strong ? " pr-poster-lead" : ""}`}>{lead}</span>}
      {sub && <span className="pr-poster-sub">{sub}</span>}
      {where && <span className="pr-poster-sub">{where}</span>}
    </button>
  );
}

const HOVER_MS = 800;

/** A shelf's title that turns into its trailer after a moment under the pointer. One plays at a time: the one pointed at. */
export function TrailerPoster(props: { item: MetaPreview; onOpen: (m: MetaPreview) => void; onPlay: (m: MetaPreview) => void; facts?: CardFacts }) {
  const { item, onOpen, onPlay, facts } = props;
  const on = useTrailersOn();
  const [open, setOpen] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  const close = () => {
    window.clearTimeout(timer.current);
    setOpen(false);
  };
  useEffect(() => {
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("blur", close);
      window.clearTimeout(timer.current);
    };
  }, []);
  const wait = () => {
    if (!on || !item.trailer || facts?.soon) return;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setOpen(true), HOVER_MS);
  };
  return (
    <div className={open ? "pr-hover pr-hover-on" : "pr-hover"} onPointerEnter={wait} onPointerLeave={close}>
      {open && item.trailer ? (
        <div className="pr-preview">
          <div className="pr-preview-art" style={{ backgroundImage: art(item.background ?? item.poster) }}>
            <Trailer id={item.trailer} name={item.name} />
          </div>
          <div className="pr-preview-text">
            <b>{item.name}</b>
            <span>{[facts?.lead, (item.genres ?? []).slice(0, 2).join(", ")].filter(Boolean).join(" · ")}</span>
            <div className="pr-actions">
              <button type="button" className="pr-btn pr-btn-primary" onClick={() => onPlay(item)}>Play</button>
              <button type="button" className="pr-btn" onClick={() => onOpen(item)}>Details</button>
            </div>
          </div>
        </div>
      ) : (
        <Poster item={item} onOpen={onOpen} facts={facts} />
      )}
    </div>
  );
}

/** A picture address as a CSS background. */
export const art = (url: string | null | undefined) => (url ? `url(${JSON.stringify(url)})` : undefined);

/** One choice out of a few, side by side. */
export function Segments<T extends string>(props: { label: string; options: [T, string][]; value: T; onPick: (v: T) => void }) {
  return (
    <div className="pr-seg" role="group" aria-label={props.label}>
      {props.options.map(([id, text]) => (
        <button key={id} type="button" aria-pressed={id === props.value} className={id === props.value ? "pr-seg-on" : ""} onClick={() => props.onPick(id)}>
          {text}
        </button>
      ))}
    </div>
  );
}

/** A horizontal shelf of posters. Left and right arrows move focus along it. */
export function Shelf({ title, children, aside, skeleton }: { title: ReactNode; children: ReactNode; aside?: ReactNode; skeleton?: boolean }) {
  const onKey = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    const items = Array.from(e.currentTarget.querySelectorAll<HTMLElement>(".pr-poster"));
    const at = items.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    const next = items[at + (e.key === "ArrowRight" ? 1 : -1)];
    if (next) {
      e.preventDefault();
      next.focus();
      next.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
  };
  return (
    <section className="pr-section" aria-busy={skeleton || undefined}>
      <header className="pr-section-head">
        <h2>{title}</h2>
        {aside}
      </header>
      <div className="pr-shelf" onKeyDown={onKey}>{children}</div>
    </section>
  );
}

export function Notice({ kind = "info", children }: { kind?: "info" | "error" | "warn"; children: ReactNode }) {
  return (
    <div role={kind === "error" ? "alert" : "status"} className={`pr-notice pr-notice-${kind}`}>
      {children}
    </div>
  );
}

/** A modal over the content area. Native service views cannot be drawn over, so the shell hides
 *  the visible service while one is open. */
export function Modal({ title, children, onClose }: { title: string; children: ReactNode; onClose: () => void }) {
  useEffect(() => {
    void services.setOverlay(true).catch(() => {});
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("keydown", key);
      void services.setOverlay(false).catch(() => {});
    };
  }, [onClose]);
  return (
    <div className="pr-scrim" role="presentation" onClick={onClose}>
      <div className="pr-modal" role="dialog" aria-modal="true" aria-label={title} onClick={(e) => e.stopPropagation()}>
        <h2>{title}</h2>
        {children}
      </div>
    </div>
  );
}

/** Reports an element's rectangle (window logical pixels) whenever it moves or resizes. */
export function useRectReporter(ref: RefObject<HTMLElement | null>, report: (r: Rect) => void, active = true) {
  const last = useRef("");
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || !active) return;
    const send = () => {
      const b = el.getBoundingClientRect();
      const r = { x: Math.round(b.left), y: Math.round(b.top), width: Math.round(b.width), height: Math.round(b.height) };
      if (r.width < 1 || r.height < 1) return;
      const key = `${r.x},${r.y},${r.width},${r.height}`;
      if (key === last.current) return;
      last.current = key;
      report(r);
    };
    send();
    const ro = new ResizeObserver(send);
    ro.observe(el);
    window.addEventListener("resize", send);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", send);
    };
  }, [ref, report, active]);
}
