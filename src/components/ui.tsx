// Small presentational pieces shared by the views. No state of record lives here.
import { useEffect, useLayoutEffect, useRef, type ReactNode, type RefObject } from "react";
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

export function Poster({ item, onOpen, sub }: { item: MetaPreview; onOpen: (m: MetaPreview) => void; sub?: ReactNode }) {
  return (
    <button type="button" className="pr-poster" onClick={() => onOpen(item)} title={item.name} data-testid="poster">
      {item.poster ? (
        <img src={item.poster} alt="" loading="lazy" referrerPolicy="no-referrer" />
      ) : (
        <span className="pr-poster-fallback">{item.name}</span>
      )}
      <span className="pr-poster-name">{item.name}</span>
      {sub ? <span className="pr-poster-sub">{sub}</span> : null}
    </button>
  );
}

export function Row({ title, children, aside }: { title: ReactNode; children: ReactNode; aside?: ReactNode }) {
  return (
    <section className="pr-row">
      <header>
        <h2>{title}</h2>
        {aside}
      </header>
      <div className="pr-row-items">{children}</div>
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
