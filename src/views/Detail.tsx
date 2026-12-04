// Detail: one title's metadata, episodes, and the stream candidates the add-ons offer. A candidate is
// played by id; the page never sees the stream URL. Torrent-backed streams need the peer-to-peer consent.
import { useEffect, useMemo, useState } from "react";
import { api, errorText, P2P_CONSENT_REQUIRED, MPV_MISSING, player, type Meta, type StreamCandidate } from "../lib/api";
import { Button, Modal, Notice } from "../components/ui";

export default function Detail(props: { type: string; id: string; onPlaying: () => void }) {
  const [meta, setMeta] = useState<Meta | null>(null);
  const [error, setError] = useState("");
  const [videoId, setVideoId] = useState<string | null>(null);
  const [season, setSeason] = useState<number | null>(null);
  const [streams, setStreams] = useState<StreamCandidate[] | null>(null);
  const [streamErrors, setStreamErrors] = useState<{ addonName: string; error: string }[]>([]);
  const [busy, setBusy] = useState("");
  const [consentFor, setConsentFor] = useState<StreamCandidate | null>(null);
  const [inWatchlist, setInWatchlist] = useState(false);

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
        setSeason(seasons.find((s) => s > 0) ?? seasons[0] ?? null);
      })
      .catch((e) => live && setError(errorText(e)));
    api.watchlist().then((w) => live && setInWatchlist(w.some((x) => x.id === props.id))).catch(() => {});
    return () => {
      live = false;
    };
  }, [props.type, props.id]);

  const isSeries = (meta?.videos.length ?? 0) > 0;
  const target = isSeries ? videoId : props.id;

  useEffect(() => {
    if (!target) return;
    let live = true;
    setStreams(null);
    setStreamErrors([]);
    api
      .streams(props.type, target)
      .then((r) => {
        if (!live) return;
        setStreams(r.streams);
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
      else if (text.includes(MPV_MISSING))
        setError("The native player (mpv) was not found. On macOS install it with Homebrew (brew install mpv) or put mpv.app in Applications.");
      else setError(text);
    } finally {
      setBusy("");
    }
  };

  const toggleWatch = async () => {
    if (!meta) return;
    if (inWatchlist) await api.watchRemove(meta.id);
    else await api.watchAdd({ id: meta.id, type: meta.type, name: meta.name, poster: meta.poster });
    setInWatchlist(!inWatchlist);
  };

  if (error && !meta) return <Notice kind="error">{error}</Notice>;
  if (!meta) return <p className="pr-muted pr-page">Loading…</p>;

  return (
    <div className="pr-page pr-detail" data-testid="detail">
      <div className="pr-hero" style={meta.background ? { backgroundImage: `url("${meta.background}")` } : undefined}>
        <div className="pr-hero-shade">
          {meta.logo ? <img className="pr-hero-logo" src={meta.logo} alt={meta.name} referrerPolicy="no-referrer" /> : <h1>{meta.name}</h1>}
          <p className="pr-muted">
            {[meta.releaseInfo, meta.runtime, meta.imdbRating && `IMDb ${meta.imdbRating}`, meta.genres.slice(0, 3).join(", ")]
              .filter(Boolean)
              .join(" · ")}
          </p>
          {meta.description && <p className="pr-desc">{meta.description}</p>}
          <div className="pr-actions">
            <Button onClick={toggleWatch} testId="watchlist-toggle">
              {inWatchlist ? "Remove from watchlist" : "Add to watchlist"}
            </Button>
          </div>
        </div>
      </div>

      {error && <Notice kind="error">{error}</Notice>}

      {isSeries && (
        <section className="pr-episodes">
          <div className="pr-seasons">
            {seasons.map((s) => (
              <button key={s} type="button" className={s === season ? "pr-tab pr-tab-on" : "pr-tab"} onClick={() => setSeason(s)}>
                {s === 0 ? "Specials" : `Season ${s}`}
              </button>
            ))}
          </div>
          <ol className="pr-episode-list">
            {episodes.map((v) => (
              <li key={v.id}>
                <button type="button" className={v.id === videoId ? "pr-episode pr-episode-on" : "pr-episode"} onClick={() => setVideoId(v.id)}>
                  <span className="pr-ep-no">{v.episode ?? ""}</span>
                  <span>{v.title || `Episode ${v.episode}`}</span>
                  {v.released && <span className="pr-muted">{v.released.slice(0, 10)}</span>}
                </button>
              </li>
            ))}
          </ol>
        </section>
      )}

      {target && (
        <section className="pr-streams">
          <h2>Streams</h2>
          {streams === null && <p className="pr-muted">Asking add-ons…</p>}
          {streams && streams.length === 0 && (
            <Notice>No installed add-on offers a stream for this title. Add-ons that provide streams can be installed under Add-ons.</Notice>
          )}
          {streamErrors.map((e, i) => (
            <Notice key={i} kind="warn">
              {e.addonName ? `${e.addonName}: ` : ""}
              {e.error}
            </Notice>
          ))}
          <ul className="pr-stream-list">
            {streams?.map((s) => (
              <li key={s.candidateId}>
                <button
                  type="button"
                  className="pr-stream"
                  disabled={s.kind === "unsupported" || busy !== ""}
                  onClick={() => play(s)}
                  title={s.reason ?? undefined}
                  data-testid="stream"
                >
                  <span className={`pr-kind pr-kind-${s.kind}`}>{s.kind === "torrent" ? "P2P" : s.kind === "external" ? "Browser" : s.kind === "direct" ? "Play" : "—"}</span>
                  <span className="pr-stream-text">
                    <strong>{s.name || s.addonName}</strong>
                    <span className="pr-muted">{s.title || s.reason || s.addonName}</span>
                  </span>
                  {busy === s.candidateId && <span className="pr-muted">Starting…</span>}
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}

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
