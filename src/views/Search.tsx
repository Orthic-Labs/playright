// Unified search: Stremio metadata (merged by id only), plus TMDB watch providers when a key is set. The query comes
// from the bar's field. A result opens its detail page (native playback); a service chip opens that service's own
// search. Superseded searches are dropped by request id, so an older answer never overwrites a newer one.
import { useEffect, useRef, useState } from "react";
import { api, errorText, type MetaPreview, type ProviderOffer, type ServiceInfo } from "../lib/api";
import { facts, kindName, unreleased } from "../lib/titles";
import { Notice, Poster } from "../components/ui";

type Kind = "all" | "movie" | "series";

export default function Search(props: {
  services: ServiceInfo[];
  query: string;
  onOpenMeta: (m: MetaPreview) => void;
  onServiceSearch: (serviceId: string, query: string) => void;
}) {
  const [results, setResults] = useState<MetaPreview[] | null>(null);
  const [providers, setProviders] = useState<Record<string, ProviderOffer[]>>({});
  const [error, setError] = useState("");
  const [kind, setKind] = useState<Kind>("all");
  const [retry, setRetry] = useState(0);
  const latest = useRef("");
  const q = props.query.trim();

  useEffect(() => {
    if (q.length < 2) {
      setResults(null);
      setProviders({});
      setError("");
      return;
    }
    const requestId = `${Date.now()}-${Math.random().toString(36).slice(2)}`;
    latest.current = requestId;
    const t = window.setTimeout(() => {
      setResults(null);
      api
        .search(q, requestId)
        .then((r) => {
          if (r.requestId !== latest.current) return;
          setResults(r.results);
          setProviders(r.providers ?? {});
          setError("");
        })
        .catch((e) => latest.current === requestId && setError(errorText(e)));
    }, 300);
    return () => window.clearTimeout(t);
  }, [q, retry]);

  const searchable = props.services.filter((s) => s.hasSearch && s.kind !== "test");
  const serviceFor = (providerId: number) => props.services.find((s) => s.tmdbProviderIds.includes(providerId));
  const shown = (results ?? []).filter((m) => kind === "all" || m.type === kind);
  const [top, ...rest] = shown;

  const offers = (m: MetaPreview) =>
    (providers[m.id] ?? []).map((o) => {
      const svc = serviceFor(o.providerId);
      return svc ? (
        <button key={o.providerId} type="button" className="pr-chip" onClick={() => props.onServiceSearch(svc.id, m.name)}>
          {o.providerName}
        </button>
      ) : (
        <span key={o.providerId} className="pr-chip pr-chip-off">Other service</span>
      );
    });

  if (q.length < 2)
    return (
      <div className="pr-page pr-empty" data-testid="search">
        <p>Type at least two letters in the search field above.</p>
      </div>
    );

  return (
    <div className="pr-page" data-testid="search">
      <div className="pr-search-head">
        <span className="pr-muted">{results === null ? "Searching…" : `${shown.length} ${shown.length === 1 ? "result" : "results"}`}</span>
        <div className="pr-seg" role="tablist" aria-label="Type">
          {(["all", "movie", "series"] as Kind[]).map((k) => (
            <button key={k} type="button" role="tab" aria-selected={kind === k} className={kind === k ? "pr-seg-on" : ""} onClick={() => setKind(k)}>
              {k === "all" ? "All" : k === "movie" ? "Films" : "Series"}
            </button>
          ))}
        </div>
        {searchable.length > 0 && (
          <div className="pr-chips">
            <span className="pr-muted">Search “{q}” in</span>
            {searchable.map((s) => (
              <button key={s.id} type="button" className="pr-chip" onClick={() => props.onServiceSearch(s.id, q)}>
                {s.name}
              </button>
            ))}
          </div>
        )}
      </div>

      {error && (
        <Notice kind="error">
          {error}{" "}
          <button type="button" className="pr-link" onClick={() => setRetry((n) => n + 1)}>Retry</button>
        </Notice>
      )}
      {results === null && !error && (
        <div className="pr-grid" aria-busy="true">
          {Array.from({ length: 12 }, (_, i) => (
            <span key={i} className="pr-poster pr-poster-skel" aria-hidden="true"><span className="pr-art pr-skel" /></span>
          ))}
        </div>
      )}
      {results !== null && shown.length === 0 && !error && <p className="pr-empty">Nothing matched “{q}”. Try one of the services above.</p>}

      {top && (
        <article className="pr-best" aria-label="Best match">
          {top.poster ? <img src={top.poster} alt="" referrerPolicy="no-referrer" /> : <span className="pr-art" />}
          <div className="pr-best-text">
            <span className="pr-muted">Best match · {top.type === "series" ? "Series" : "Film"}{top.releaseInfo ? ` · ${top.releaseInfo}` : ""}</span>
            <h2>{top.name}</h2>
            {top.description && <p className="pr-desc">{top.description}</p>}
            <div className="pr-actions">
              <button type="button" className="pr-btn pr-btn-primary" onClick={() => props.onOpenMeta(top)}>Details</button>
            </div>
            {(providers[top.id] ?? []).length > 0 && <div className="pr-offers"><span className="pr-muted">Also on</span>{offers(top)}</div>}
          </div>
        </article>
      )}

      {rest.length > 0 && (
        <div className="pr-grid">
          {rest.map((m) => (
            <div key={`${m.type}:${m.id}`} className="pr-grid-cell">
              <Poster item={m} onOpen={props.onOpenMeta} facts={{ badge: kindName(m.type), lead: facts(m), soon: unreleased(m, Date.now()) }} />
              {(providers[m.id] ?? []).length > 0 && <div className="pr-offers">{offers(m)}</div>}
            </div>
          ))}
        </div>
      )}
      {Object.keys(providers).length > 0 && (
        <p className="pr-muted pr-small">Where-to-watch data comes from TMDB. It is a guide, not proof you can watch a title.</p>
      )}
    </div>
  );
}
