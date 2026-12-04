// Unified search: Stremio metadata (merged by id only), plus TMDB watch providers when a key is set.
// A result opens its detail page (native playback); a service chip opens that service's own search.
// Superseded searches are dropped by request id, so an older answer never overwrites a newer one.
import { useEffect, useRef, useState } from "react";
import { api, errorText, type MetaPreview, type ProviderOffer, type ServiceInfo } from "../lib/api";
import { Notice, Poster } from "../components/ui";

export default function Search(props: {
  services: ServiceInfo[];
  initial?: string;
  onOpenMeta: (m: MetaPreview) => void;
  onServiceSearch: (serviceId: string, query: string) => void;
}) {
  const [query, setQuery] = useState(props.initial ?? "");
  const [results, setResults] = useState<MetaPreview[]>([]);
  const [providers, setProviders] = useState<Record<string, ProviderOffer[]>>({});
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const latest = useRef("");

  useEffect(() => {
    const q = query.trim();
    if (q.length < 2) {
      setResults([]);
      setProviders({});
      return;
    }
    const requestId = `${Date.now()}-${Math.random().toString(36).slice(2)}`;
    latest.current = requestId;
    const t = window.setTimeout(() => {
      setLoading(true);
      api
        .search(q, requestId)
        .then((r) => {
          if (r.requestId !== latest.current) return;
          setResults(r.results);
          setProviders(r.providers ?? {});
          setError("");
        })
        .catch((e) => latest.current === requestId && setError(errorText(e)))
        .finally(() => latest.current === requestId && setLoading(false));
    }, 300);
    return () => window.clearTimeout(t);
  }, [query]);

  const searchable = props.services.filter((s) => s.hasSearch && s.kind !== "test");
  const serviceFor = (providerId: number) => props.services.find((s) => s.tmdbProviderIds.includes(providerId));

  return (
    <div className="pr-page" data-testid="search">
      <input
        className="pr-search"
        autoFocus
        placeholder="Search films and series"
        value={query}
        maxLength={200}
        onChange={(e) => setQuery(e.target.value)}
        data-testid="search-input"
      />
      {query.trim().length >= 2 && (
        <div className="pr-chips">
          <span className="pr-muted">Search in:</span>
          {searchable.map((s) => (
            <button key={s.id} type="button" className="pr-chip" onClick={() => props.onServiceSearch(s.id, query.trim())}>
              {s.name}
            </button>
          ))}
        </div>
      )}
      {error && <Notice kind="error">{error}</Notice>}
      {loading && <p className="pr-muted">Searching…</p>}
      <div className="pr-grid">
        {results.map((m) => {
          const offers = providers[m.id] ?? [];
          return (
            <div key={`${m.type}:${m.id}`} className="pr-grid-cell">
              <Poster item={m} onOpen={props.onOpenMeta} />
              {offers.length > 0 && (
                <div className="pr-offers">
                  {offers.map((o) => {
                    const svc = serviceFor(o.providerId);
                    return svc ? (
                      <button key={o.providerId} type="button" className="pr-chip" onClick={() => props.onServiceSearch(svc.id, m.name)}>
                        {o.providerName}
                      </button>
                    ) : (
                      <span key={o.providerId} className="pr-chip pr-chip-off">
                        {o.providerName}
                      </span>
                    );
                  })}
                </div>
              )}
            </div>
          );
        })}
      </div>
      {Object.keys(providers).length > 0 && (
        <p className="pr-muted pr-small">Availability from TMDB (JustWatch data). It is indicative, not proof you can watch a title.</p>
      )}
    </div>
  );
}
