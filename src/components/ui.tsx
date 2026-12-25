// Small presentational pieces shared by the views. No state of record lives here.
import { useEffect, useLayoutEffect, useRef, type KeyboardEvent as ReactKeyboardEvent, type ReactNode, type RefObject } from "react";
import type { MetaPreview, Rect } from "../lib/api";
import { services } from "../lib/api";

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

/** A title's poster: fixed 2:3 art, the name under it (never in a tooltip), and an optional second line. */
export function Poster({ item, onOpen, sub }: { item: MetaPreview; onOpen: (m: MetaPreview) => void; sub?: ReactNode }) {
  return (
    <button type="button" className="pr-poster" onClick={() => onOpen(item)} data-testid="poster" data-meta-id={item.id}>
      <span className="pr-art">
        {item.poster ? <img src={item.poster} alt="" loading="lazy" referrerPolicy="no-referrer" /> : <span className="pr-art-fallback">{item.name}</span>}
      </span>
      <b className="pr-poster-name">{item.name}</b>
      {sub ? <small className="pr-poster-sub">{sub}</small> : null}
    </button>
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
