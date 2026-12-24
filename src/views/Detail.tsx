// Detail: one title's metadata, episodes, and the stream candidates the add-ons offer. A candidate is
// played by id; the page never sees the stream URL. Torrent-backed streams need the peer-to-peer consent.
// The stream played last (stremio-core's StreamsBucket) is the primary pick and is marked in the list; opened with
// `autoplay` (Resume, Next episode) the page plays that pick at once when there is one.
import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorText, P2P_CONSENT_REQUIRED, MPV_MISSING, player, type LastUsed, type Meta, type StreamCandidate } from "../lib/api";
import { Button, Modal, Notice } from "../components/ui";
import { detectPlatform } from "../lib/platform";

const KIND_LABEL: Record<StreamCandidate["kind"], string> = { direct: "Direct", torrent: "P2P", external: "Browser", unsupported: "No" };
type Filter = "all" | "direct" | "torrent";

export default function Detail(props: {
  type: string;
  id: string;
  videoId?: string;
  autoplay?: boolean;
  onPlaying: () => void;
  onBack: () => void;
}) {
  const [meta, setMeta] = useState<Meta | null>(null);
  const [error, setError] = useState("");
  const [videoId, setVideoId] = useState<string | null>(null);
  const [season, setSeason] = useState<number | null>(null);
  const [streams, setStreams] = useState<StreamCandidate[] | null>(null);
  const [streamErrors, setStreamErrors] = useState<{ addonName: string; error: string }[]>([]);
  const [busy, setBusy] = useState("");
  const [consentFor, setConsentFor] = useState<StreamCandidate | null>(null);
  const [inWatchlist, setInWatchlist] = useState(false);
  const [filter, setFilter] = useState<Filter>("all");
  const [mpvMissing, setMpvMissing] = useState(false);
  const [lastUsed, setLastUsed] = useState<LastUsed | null>(null);
  const autoplayed = useRef(false);

  useEffect(() => {
    let live = true;
    setMeta(null);
    setError("");
    api
      .meta(props.type, props.id)
      .then((m) => {
        if (!live) return;
        setMeta(m);
        const seasons = [...new Set(m.videos.map((v) => v.season ?? 0))].sort((a, b) => a - b);
        const opened = props.videoId ? m.videos.find((v) => v.id === props.videoId) : undefined;
        autoplayed.current = false;
        setVideoId(opened?.id ?? null);
        setSeason(opened ? opened.season ?? 0 : seasons.find((s) => s > 0) ?? seasons[0] ?? null);
      })
      .catch((e) => live && setError(errorText(e)));
    api.watchlist().then((w) => live && setInWatchlist(w.some((x) => x.id === props.id))).catch(() => {});
    return () => {
      live = false;
    };
  }, [props.type, props.id, props.videoId]);

  const isSeries = (meta?.videos.length ?? 0) > 0;
  const target = isSeries ? videoId : props.id;

  useEffect(() => {
    if (!target) return;
    let live = true;
    setStreams(null);
    setStreamErrors([]);
    setLastUsed(null);
    api
      .streams(props.type, target, props.id)
      .then((r) => {
        if (!live) return;
        setStreams(r.streams);
        setLastUsed(r.lastUsed ?? null);
        setStreamErrors(r.errors ?? []);
      })
      .catch((e) => live && setStreamErrors([{ addonName: "", error: errorText(e) }]));
    return () => {
      live = false;
    };
  }, [props.type, target]);

  const seasons = useMemo(() => [...new Set((meta?.videos ?? []).map((v) => v.season ?? 0))].sort((a, b) => a - b), [meta]);
  const episodes = useMemo(() => (meta?.videos ?? []).filter((v) => (v.season ?? 0) === season), [meta, season]);

  const play = async (c: StreamCandidate) => {
    if (!meta) return;
    setBusy(c.candidateId);
    setError("");
    try {
      const resume = await api.resume(meta.id, isSeries ? videoId ?? undefined : undefined).catch(() => null);
      const video = meta.videos.find((v) => v.id === videoId);
      const name = video ? `${meta.name} · ${video.title || `S${video.season}E${video.episode}`}` : meta.name;
      const r = await player.play(
        c.candidateId,
        { mediaId: meta.id, type: meta.type, videoId: isSeries ? videoId ?? undefined : undefined, name, poster: meta.poster },
        resume,
      );
      if (r.opened === "native") props.onPlaying();
    } catch (e) {
      const text = errorText(e);
      if (text.includes(P2P_CONSENT_REQUIRED)) setConsentFor(c);
      else if (text.includes(MPV_MISSING)) setMpvMissing(true);
      else setError(text);
    } finally {
      setBusy("");
    }
  };

  // Resume and Next episode open the page with `autoplay`: the remembered stream plays at once, once per opening.
  useEffect(() => {
    if (!props.autoplay || autoplayed.current || !meta || !streams || !lastUsed) return;
    const pick = streams.find((s) => s.candidateId === lastUsed.candidateId && s.kind !== "unsupported");
    if (!pick) return;
    autoplayed.current = true;
    void play(pick);
  }, [props.autoplay, meta, streams, lastUsed]);

  const toggleWatch = async () => {
    if (!meta) return;
    if (inWatchlist) await api.watchRemove(meta.id);
    else await api.watchAdd({ id: meta.id, type: meta.type, name: meta.name, poster: meta.poster });
    setInWatchlist(!inWatchlist);
  };

  if (error && !meta)
    return (
      <div className="pr-page">
        <Notice kind="error">{error}</Notice>
        <div className="pr-actions">
          <Button onClick={props.onBack}>Back</Button>
        </div>
      </div>
    );
  if (!meta)
    return (
      <div className="pr-page" aria-busy="true">
        <span className="pr-skel pr-skel-title" />
        <span className="pr-skel pr-skel-text" />
      </div>
    );

  const playable = (streams ?? []).filter((s) => s.kind !== "unsupported");
  const remembered = lastUsed ? playable.find((s) => s.candidateId === lastUsed.candidateId) ?? null : null;
  const best = remembered ?? playable.find((s) => s.kind === "direct") ?? playable.find((s) => s.kind === "torrent") ?? null;
  const shown = (streams ?? []).filter((s) => filter === "all" || s.kind === filter);
  const groups = [...new Set(shown.map((s) => s.addonName))].map((name) => ({ name, items: shown.filter((s) => s.addonName === name) }));
  const video = meta.videos.find((v) => v.id === videoId);
  const playLabel = isSeries ? (video ? `Play S${video.season} E${video.episode}` : "Choose an episode") : "Play";
  const onMac = detectPlatform() === "macos";

  return (
    <div className="pr-detail" data-testid="detail">
      <div className="pr-backdrop" style={meta.background ? { backgroundImage: `url(${JSON.stringify(meta.background)})` } : undefined} aria-hidden="true" />
      <div className="pr-detail-grid">
        <div className="pr-detail-main">
          <button type="button" className="pr-link pr-back" onClick={props.onBack}>‹ Back</button>
          {meta.logo ? <img className="pr-hero-logo" src={meta.logo} alt={meta.name} referrerPolicy="no-referrer" /> : <h1 className="pr-detail-title">{meta.name}</h1>}
          <p className="pr-facts">
            {[meta.releaseInfo, meta.runtime, meta.imdbRating && `IMDb ${meta.imdbRating}`, meta.genres.slice(0, 3).join(", ")].filter(Boolean).join(" · ")}
          </p>
          {meta.description && <p className="pr-desc">{meta.description}</p>}
          <div className="pr-actions">
            <Button kind="primary" disabled={!best || busy !== ""} onClick={() => best && void play(best)} testId="play-best">
              ▶ {busy ? "Starting…" : playLabel}
            </Button>
            <Button onClick={toggleWatch} testId="watchlist-toggle">
              {inWatchlist ? "✓ In watchlist" : "+ Watchlist"}
            </Button>
          </div>
          {error && <Notice kind="error">{error}</Notice>}

          {isSeries && (
            <section className="pr-episodes" aria-label="Episodes">
              <div className="pr-seg" role="tablist" aria-label="Season">
                {seasons.map((s) => (
                  <button key={s} type="button" role="tab" aria-selected={s === season} className={s === season ? "pr-seg-on" : ""} onClick={() => setSeason(s)}>
                    {s === 0 ? "Specials" : `Season ${s}`}
                  </button>
                ))}
              </div>
              <ol className="pr-episode-list">
                {episodes.map((v) => (
                  <li key={v.id}>
                    <button
                      type="button"
                      className={v.id === videoId ? "pr-episode pr-episode-on" : "pr-episode"}
                      onClick={() => setVideoId(v.id)}
                      aria-pressed={v.id === videoId}
                    >
                      <span className="pr-ep-no">{v.episode ?? ""}</span>
                      {v.thumbnail ? <img className="pr-ep-thumb" src={v.thumbnail} alt="" loading="lazy" referrerPolicy="no-referrer" /> : <span className="pr-ep-thumb" />}
                      <span className="pr-ep-text">
                        <b>{v.title || `Episode ${v.episode}`}</b>
                        {v.released && <small>{v.released.slice(0, 10)}</small>}
                      </span>
                    </button>
                  </li>
                ))}
              </ol>
            </section>
          )}
        </div>

        <aside className="pr-streams" aria-label="Streams">
          <header className="pr-section-head">
            <h2>Streams</h2>
            <div className="pr-seg" role="tablist" aria-label="Stream kind">
              {(["all", "direct", "torrent"] as Filter[]).map((f) => (
                <button key={f} type="button" role="tab" aria-selected={filter === f} className={filter === f ? "pr-seg-on" : ""} onClick={() => setFilter(f)}>
                  {f === "all" ? "All" : f === "direct" ? "Direct" : "Peer-to-peer"}
                </button>
              ))}
            </div>
          </header>
          {mpvMissing && (
            <Notice kind="warn">
              PlayRight needs mpv to play this.{" "}
              {onMac ? "Install it with brew install mpv, or put mpv.app in Applications." : "The bundled player is missing; reinstall PlayRight."}{" "}
              <button type="button" className="pr-link" onClick={() => setMpvMissing(false)}>
                Check again
              </button>
            </Notice>
          )}
          {!target && <p className="pr-muted">Choose an episode to see its streams.</p>}
          {target && streams === null && (
            <div aria-busy="true">
              <p className="pr-muted">Asking add-ons…</p>
              {[0, 1, 2].map((i) => (
                <span key={i} className="pr-skel pr-skel-row" />
              ))}
            </div>
          )}
          {streams && streams.length === 0 && <Notice>No add-on has a stream for this. Stream add-ons are installed under Add-ons.</Notice>}
          {streamErrors.map((e, i) => (
            <Notice key={i} kind="warn">
              {e.addonName ? `${e.addonName}: ` : ""}
              {e.error}
            </Notice>
          ))}
          {groups.map((g) => (
            <section key={g.name} className="pr-stream-group">
              <h3>{g.name}</h3>
              <ul className="pr-stream-list">
                {g.items.map((s) => (
                  <li key={s.candidateId}>
                    <button type="button" className="pr-stream" disabled={s.kind === "unsupported" || busy !== ""} onClick={() => play(s)} data-testid="stream">
                      <span className={`pr-kind pr-kind-${s.kind}`}>{KIND_LABEL[s.kind]}</span>
                      <span className="pr-stream-text">
                        <strong>{s.name || s.addonName}</strong>
                        <span className="pr-muted">{s.kind === "unsupported" ? s.reason || "Not playable here" : s.title || s.addonName}</span>
                      </span>
                      {s.candidateId === remembered?.candidateId && (
                        <span className="pr-last" data-testid="stream-last-used">
                          {lastUsed?.exact ? "Last played" : "Same release"}
                        </span>
                      )}
                      {busy === s.candidateId && <span className="pr-muted">Starting…</span>}
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </aside>
      </div>

      {consentFor && (
        <Modal title="Peer-to-peer streaming" onClose={() => setConsentFor(null)}>
          <p>
            This stream comes from a torrent. Playing it downloads from other people and uploads to them at the same time, and your IP
            address is visible to them. What you stream is your responsibility under the law where you live.
          </p>
          <div className="pr-actions">
            <Button
              kind="primary"
              testId="p2p-allow"
              onClick={async () => {
                await player.consent(true);
                const c = consentFor;
                setConsentFor(null);
                if (c) await play(c);
              }}
            >
              Allow and play
            </Button>
            <Button onClick={() => setConsentFor(null)}>Not now</Button>
          </div>
        </Modal>
      )}
    </div>
  );
}
