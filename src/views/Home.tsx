// Home: Continue Watching (native and Stremio only), Recently Opened (service pages, "opened" never
// "watched"), Watchlist, then every add-on catalogue row. Rows load independently; one failing
// add-on shows its error in its own row and blanks nothing else.
import { useEffect, useState } from "react";
import { api, errorText, type CatalogRow, type HistoryItem, type MetaPreview, type ProgressItem, type ServiceInfo, type WatchItem } from "../lib/api";
import { Notice, Poster, Row } from "../components/ui";

export default function Home(props: {
  servicesById: Map<string, ServiceInfo>;
  onOpenMeta: (m: { type: string; id: string; name?: string }) => void;
  onOpenService: (id: string) => void;
  onResume: (p: ProgressItem) => void;
}) {
  const [rows, setRows] = useState<CatalogRow[] | null>(null);
  const [rowsError, setRowsError] = useState("");
  const [progress, setProgress] = useState<ProgressItem[]>([]);
  const [history, setHistory] = useState<HistoryItem[]>([]);
  const [watch, setWatch] = useState<WatchItem[]>([]);

  useEffect(() => {
    let live = true;
    api.home().then((r) => live && setRows(r)).catch((e) => live && setRowsError(errorText(e)));
    api.progress().then((r) => live && setProgress(r)).catch(() => {});
    api.history(20).then((r) => live && setHistory(r)).catch(() => {});
    api.watchlist().then((r) => live && setWatch(r)).catch(() => {});
    return () => {
      live = false;
    };
  }, []);

  const open = (m: MetaPreview) => props.onOpenMeta(m);

  return (
    <div className="pr-page" data-testid="home">
      {progress.length > 0 && (
        <Row title="Continue watching">
          {progress.map((p) => (
            <Poster
              key={`${p.mediaId}:${p.videoId ?? ""}`}
              item={{ id: p.mediaId, type: p.type, name: p.name, poster: p.poster }}
              onOpen={() => props.onResume(p)}
              sub={<progress max={p.durationSec || 1} value={p.positionSec} />}
            />
          ))}
        </Row>
      )}
      {history.length > 0 && (
        <Row title="Recently opened">
          {history.map((h) => {
            const svc = props.servicesById.get(h.serviceId);
            return (
              <button
                key={`${h.serviceId}:${h.url}`}
                type="button"
                className="pr-chip-card"
                onClick={() => props.onOpenService(h.serviceId)}
                title={h.url}
              >
                <span className="pr-chip-svc">{svc?.name ?? h.serviceId}</span>
                <span>{h.title || new URL(h.url).pathname}</span>
              </button>
            );
          })}
        </Row>
      )}
      {watch.length > 0 && (
        <Row title="Watchlist">
          {watch.map((w) => (
            <Poster key={w.id} item={{ id: w.id, type: w.type, name: w.name, poster: w.poster }} onOpen={open} />
          ))}
        </Row>
      )}
      {rowsError && <Notice kind="error">Catalogues could not load: {rowsError}</Notice>}
      {rows === null && !rowsError && <p className="pr-muted">Loading catalogues…</p>}
      {rows?.map((row) => (
        <Row key={`${row.transportUrl}:${row.type}:${row.id}`} title={`${row.name}`} aside={<span className="pr-muted">{row.addonName} · {row.type}</span>}>
          {row.error ? (
            <Notice kind="warn">{row.addonName}: {row.error}</Notice>
          ) : (
            row.items.map((m) => <Poster key={m.id} item={m} onOpen={open} />)
          )}
        </Row>
      ))}
    </div>
  );
}
