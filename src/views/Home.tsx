// Home: a resume deck (newest progress first; Enter resumes the first), the service pages you opened (not watch
// history), the watchlist, then one shelf per add-on catalogue. Rows load independently; one failing add-on shows its
// error in its own row and blanks nothing else.
import { useEffect, useRef, useState } from "react";
import { api, errorText, type CatalogRow, type HistoryItem, type MetaPreview, type ProgressItem, type ServiceInfo, type WatchItem } from "../lib/api";
import { Notice, Poster, Shelf } from "../components/ui";

const minutesLeft = (p: ProgressItem) => Math.max(0, Math.round((p.durationSec - p.positionSec) / 60));
const leftText = (p: ProgressItem) => {
  const m = minutesLeft(p);
  return m >= 60 ? `${Math.floor(m / 60)} h ${m % 60} min left` : `${m} min left`;
};
// A series video id is "<imdb id>:<season>:<episode>".
const episodeLabel = (p: ProgressItem) => {
  const [, season, episode] = (p.videoId ?? "").split(":");
  if (p.type !== "series") return "Film";
  return season && episode ? `Series · Season ${season}, episode ${episode}` : "Series";
};
const when = (ms: number) => {
  const days = Math.floor((Date.now() - ms) / 86_400_000);
  if (days <= 0) return "today";
  if (days === 1) return "yesterday";
  if (days < 7) return new Date(ms).toLocaleDateString(undefined, { weekday: "long" });
  return days < 14 ? "last week" : new Date(ms).toLocaleDateString();
};

function DeckCard(props: { item: ProgressItem; big?: boolean; onOpen: () => void }) {
  const { item, big } = props;
  const pct = item.durationSec > 0 ? Math.min(100, (item.positionSec / item.durationSec) * 100) : 0;
  return (
    <button
      type="button"
      className={`pr-deck-card${big ? " pr-deck-big" : ""}`}
      style={item.poster ? { backgroundImage: `url(${JSON.stringify(item.poster)})` } : undefined}
      onClick={props.onOpen}
      autoFocus={big}
      data-testid={big ? "resume-primary" : "resume-card"}
    >
      <span className="pr-deck-shade">
        <span className="pr-deck-kicker">{episodeLabel(item)}</span>
        <span className="pr-deck-title">{item.name}</span>
        {big ? (
          <span className="pr-deck-cta">
            <span className="pr-resume">▶ Resume</span>
            <span className="pr-deck-meta">{leftText(item)} · press Enter</span>
          </span>
        ) : (
          <span className="pr-deck-meta">{leftText(item)}</span>
        )}
        <span className="pr-track" aria-hidden="true"><span style={{ width: `${pct}%` }} /></span>
      </span>
    </button>
  );
}

export default function Home(props: {
  servicesById: Map<string, ServiceInfo>;
  onOpenMeta: (m: { type: string; id: string; name?: string }) => void;
  onOpenService: (id: string) => void;
  onResume: (p: ProgressItem) => void;
  onAddons: () => void;
}) {
  const [rows, setRows] = useState<CatalogRow[] | null>(null);
  const [rowsError, setRowsError] = useState("");
  const [progress, setProgress] = useState<ProgressItem[]>([]);
  const [history, setHistory] = useState<HistoryItem[]>([]);
  const [watch, setWatch] = useState<WatchItem[]>([]);
  const [slow, setSlow] = useState(false);
  const seq = useRef(0);

  const load = () => {
    const mine = ++seq.current;
    setRows(null);
    setRowsError("");
    api.home().then((r) => mine === seq.current && setRows(r)).catch((e) => mine === seq.current && setRowsError(errorText(e)));
  };

  useEffect(() => {
    let live = true;
    load();
    api.progress().then((r) => live && setProgress(r)).catch(() => {});
    api.history(12).then((r) => live && setHistory(r)).catch(() => {});
    api.watchlist().then((r) => live && setWatch(r)).catch(() => {});
    const t = window.setTimeout(() => live && setSlow(true), 150);
    return () => {
      live = false;
      window.clearTimeout(t);
    };
  }, []);

  const open = (m: MetaPreview) => props.onOpenMeta(m);
  const deck = progress.slice(0, 5);
  const opened = history.filter((h) => props.servicesById.has(h.serviceId));
  const noCatalogues = rows !== null && rows.length === 0;

  return (
    <div className="pr-page" data-testid="home">
      {deck.length > 0 && (
        <section className={`pr-deck pr-deck-${Math.min(deck.length, 5)}`} aria-label="Continue watching">
          <DeckCard item={deck[0]} big onOpen={() => props.onResume(deck[0])} />
          {deck.length > 1 && (
            <div className="pr-deck-side">
              {deck.slice(1).map((p) => (
                <DeckCard key={`${p.mediaId}:${p.videoId ?? ""}`} item={p} onOpen={() => props.onResume(p)} />
              ))}
            </div>
          )}
        </section>
      )}

      {opened.length > 0 && (
        <section className="pr-section" aria-label="Opened in your services">
          <header className="pr-section-head">
            <h2>Opened in your services</h2>
            <span className="pr-muted">pages you opened, not watch history</span>
          </header>
          <div className="pr-svc-cards">
            {opened.slice(0, 6).map((h) => {
              const svc = props.servicesById.get(h.serviceId);
              let title = h.title;
              if (!title) {
                try {
                  title = new URL(h.url).pathname;
                } catch {
                  title = h.url;
                }
              }
              return (
                <button key={`${h.serviceId}:${h.url}`} type="button" className="pr-svc-card" onClick={() => props.onOpenService(h.serviceId)}>
                  <span className="pr-mono">{svc?.short ?? h.serviceId.slice(0, 2).toUpperCase()}</span>
                  <span className="pr-svc-card-text">
                    <b>{title}</b>
                    <small>{svc?.name ?? h.serviceId} · {when(h.openedAt)}</small>
                  </span>
                </button>
              );
            })}
          </div>
        </section>
      )}

      {watch.length > 0 && (
        <Shelf title="Watchlist">
          {watch.map((w) => (
            <Poster key={w.id} item={{ id: w.id, type: w.type, name: w.name, poster: w.poster }} onOpen={open} />
          ))}
        </Shelf>
      )}

      {rowsError && (
        <Notice kind="error">
          Catalogues could not load: {rowsError}{" "}
          <button type="button" className="pr-link" onClick={load}>Retry</button>
        </Notice>
      )}
      {rows === null && !rowsError && slow && (
        <Shelf title={<span className="pr-skel pr-skel-text" />} skeleton>
          {Array.from({ length: 8 }, (_, i) => <span key={i} className="pr-poster pr-poster-skel" aria-hidden="true"><span className="pr-art pr-skel" /></span>)}
        </Shelf>
      )}
      {noCatalogues && (
        <div className="pr-empty">
          <p>Add an add-on to fill this page.</p>
          <button type="button" className="pr-btn pr-btn-primary" onClick={props.onAddons}>Go to Add-ons</button>
        </div>
      )}
      {rows?.map((row) => (
        <Shelf key={`${row.transportUrl}:${row.type}:${row.id}`} title={row.name} aside={<span className="pr-muted">{row.addonName}</span>}>
          {row.error ? (
            <Notice kind="warn">{row.addonName}: {row.error}</Notice>
          ) : (
            row.items.map((m) => <Poster key={m.id} item={m} onOpen={open} sub={m.releaseInfo} />)
          )}
        </Shelf>
      ))}
    </div>
  );
}
