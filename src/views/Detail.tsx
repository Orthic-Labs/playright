// A title's page: what it is, one button that plays the right thing, its quality, its episodes and more like it. The
// source is chosen for the person ("How was this picked?" shows how, and every source); the page never sees a stream's
// address. Torrent-backed sources need the peer-to-peer consent once.
import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorText, MPV_MISSING, P2P_CONSENT_REQUIRED, player, type LastUsed, type Meta, type MetaPreview, type ProgressItem, type ProviderOffer, type ServiceInfo, type StreamCandidate, type Video } from "../lib/api";
import { usePlayback, play as start, screenNow } from "../lib/playback";
import { setPref, usePref } from "../lib/prefs";
import { pictureName, rank, release, TIER_NAME, tiersOf, type Choice } from "../lib/quality";
import { listFor } from "../lib/shelf";
import { dateText, dueEpisode, episodeCode, facts, inOrder, isOut, kindName, lengthText, minutes, minutesLeft, percent, score, scoreText, seasonWords, unreleased } from "../lib/titles";
import { art, Modal, Notice, Segments } from "../components/ui";
import { BackIcon, PlayIcon, TickIcon } from "../components/icons";
import { Trailer, useTrailersOn } from "../components/Trailer";
import { shared, type Open } from "./Home";

const KIND_LABEL: Record<StreamCandidate["kind"], string> = { direct: "Direct", torrent: "Shared", external: "Browser", unsupported: "No" };
const TRAILER_AFTER_MS = 2000;
type View = "list" | "grid";

export default function Detail(props: {
  type: string;
  id: string;
  videoId?: string;
  autoplay?: boolean;
  backLabel: string;
  services: ServiceInfo[];
  onPlaying: () => void;
  onBack: () => void;
  onOpen: (o: Open) => void;
  onServiceSearch: (id: string, query: string) => void;
  openExternal: (url: string) => void;
}) {
  const [now] = useState(() => Date.now());
  const [meta, setMeta] = useState<Meta | null>(null);
  const [error, setError] = useState("");
  const [watched, setWatched] = useState<Set<string>>(new Set());
  const [progress, setProgress] = useState<ProgressItem | null>(null);
  const [videoId, setVideoId] = useState<string | null>(null);
  const [season, setSeason] = useState<number | null>(null);
  const [streams, setStreams] = useState<StreamCandidate[] | null>(null);
  const [asked, setAsked] = useState(0);
  const [streamErrors, setStreamErrors] = useState<{ addonName: string; error: string }[]>([]);
  const [lastUsed, setLastUsed] = useState<LastUsed | null>(null);
  const [inWatchlist, setInWatchlist] = useState(false);
  const [open, setOpen] = useState(false);
  const [all, setAll] = useState(false);
  const [consentFor, setConsentFor] = useState<{ first?: StreamCandidate } | null>(null);
  const [view, setView] = useState<View>("list");
  const [more, setMore] = useState<MetaPreview[]>([]);
  const [offers, setOffers] = useState<ProviderOffer[]>([]);
  const [trailer, setTrailer] = useState(false);
  const [wantsPlay, setWantsPlay] = useState(!!props.autoplay);
  const choice = usePref("playback.quality");
  const showSpoilers = usePref("spoilers.show");
  const trailersOn = useTrailersOn();
  const { switching } = usePlayback();
  const reviews = useRef<HTMLElement>(null);
  const screen = screenNow();

  useEffect(() => {
    let live = true;
    Promise.all([api.meta(props.type, props.id), api.watched(props.id).catch(() => []), api.progress().catch(() => [])])
      .then(([m, seen, going]) => {
        if (!live) return;
        const done = new Set(seen.map((w) => w.videoId ?? w.mediaId));
        const saved = going.find((p) => p.mediaId === props.id) ?? null;
        const due = m.videos.find((v) => v.id === props.videoId) ?? dueEpisode(m.videos, done, saved?.videoId, now);
        setMeta(m);
        setWatched(done);
        setProgress(saved);
        setVideoId(due?.id ?? null);
        setSeason(due ? due.season ?? 0 : null);
      })
      .catch((e) => live && setError(errorText(e)));
    api.watchlist().then((w) => live && setInWatchlist(w.some((x) => x.id === props.id))).catch(() => {});
    const t = window.setTimeout(() => live && setTrailer(true), TRAILER_AFTER_MS);
    return () => {
      live = false;
      window.clearTimeout(t);
    };
  }, [props.type, props.id, props.videoId, now]);

  const isSeries = (meta?.videos.length ?? 0) > 0;
  const video = meta?.videos.find((v) => v.id === videoId);
  const target = !meta ? null : isSeries ? videoId : props.id;
  const soon = !!meta && (video ? !isOut(video, now) : !isSeries && unreleased(meta, now));

  useEffect(() => {
    if (!target || soon) return;
    let live = true;
    setStreams(null);
    setStreamErrors([]);
    setLastUsed(null);
    api.addons().then((a) => live && setAsked(a.filter((x) => x.streams && x.types.includes(props.type)).length)).catch(() => {});
    api
      .streams(props.type, target, props.id)
      .then((r) => {
        if (!live) return;
        setLastUsed(r.lastUsed ?? null);
        setStreamErrors(r.errors ?? []);
        setStreams(r.streams);
      })
      .catch((e) => {
        if (!live) return;
        setStreamErrors([{ addonName: "", error: errorText(e) }]);
        setStreams([]);
      });
    return () => {
      live = false;
    };
  }, [props.type, props.id, target, soon]);

  // More like this, and where else it plays when a TMDB key is set. Neither holds up the page.
  useEffect(() => {
    if (!meta) return;
    let live = true;
    void (async () => {
      const list = listFor(await api.addons(), meta.type, "pop");
      const genre = meta.genres.find((g) => list?.genres.includes(g));
      if (!list || !genre) return;
      const items = await api.catalogPage(list.transportUrl, list.type, list.id, 0, genre);
      if (live) setMore(items.filter((m) => m.id !== meta.id && !unreleased(m, now)).sort((a, b) => shared(b, meta) - shared(a, meta)).slice(0, 5));
    })().catch(() => {});
    void (async () => {
      if (!(await api.tmdbStatus()).configured) return;
      const found = await api.search(meta.name, `title-${meta.id}`, navigator.language.split("-")[1]);
      if (live) setOffers(found.providers[meta.id] ?? []);
    })().catch(() => {});
    return () => {
      live = false;
    };
  }, [meta, now]);

  const ranked = useMemo(() => rank(streams ?? [], choice, screen, lastUsed), [streams, choice, screen, lastUsed]);
  const tiers = useMemo(() => tiersOf(streams ?? [], screen), [streams, screen]);
  const best = ranked[0];

  const play = async (first?: StreamCandidate) => {
    if (!meta || !streams) return;
    setError("");
    setWantsPlay(false);
    try {
      const resume = await api.resume(meta.id, isSeries ? videoId ?? undefined : undefined).catch(() => null);
      const media = {
        mediaId: meta.id,
        type: meta.type,
        videoId: isSeries ? videoId ?? undefined : undefined,
        name: meta.name,
        episode: video ? [episodeCode(video), video.title].filter(Boolean).join(" · ") : undefined,
        poster: meta.poster,
      };
      if ((await start({ media, streams, last: lastUsed, choice, resume, first })) === "native") props.onPlaying();
    } catch (e) {
      const text = errorText(e);
      if (text.includes(P2P_CONSENT_REQUIRED)) setConsentFor({ first });
      else setError(text.includes(MPV_MISSING) ? "The player inside Stream is missing. Reinstall Stream." : text);
    }
  };

  // Resume, Next episode and a click on an episode ask to play before the sources are known.
  useEffect(() => {
    if (wantsPlay && streams && best) void play();
  }, [wantsPlay, streams, best]);

  const pickEpisode = (v: Video) => {
    if (!isOut(v, now)) return;
    setWantsPlay(true);
    setVideoId(v.id);
  };
  const mark = async (videos: Video[] | null, on: boolean) => {
    if (!meta) return;
    const ids = videos?.map((v) => v.id);
    await api.setWatched(meta, on, ids);
    const next = new Set(watched);
    for (const id of ids ?? [meta.id]) {
      if (on) next.add(id);
      else next.delete(id);
    }
    setWatched(next);
    if (progress && (!ids || ids.includes(progress.videoId ?? ""))) setProgress(null);
  };
  const toggleWatch = async () => {
    if (!meta) return;
    if (inWatchlist) await api.watchRemove(meta.id);
    else await api.watchAdd({ id: meta.id, type: meta.type, name: meta.name, poster: meta.poster });
    setInWatchlist(!inWatchlist);
  };

  const back = (
    <button type="button" className="pr-back" onClick={props.onBack}>
      <BackIcon size={14} /> {props.backLabel}
    </button>
  );
  if (!meta)
    return (
      <div className="pr-page" aria-busy={!error}>
        {back}
        {error ? <Notice kind="error">{error}</Notice> : <><span className="pr-skel pr-skel-title" /><span className="pr-skel pr-skel-text" /></>}
      </div>
    );

  const going = progress && (progress.videoId ?? null) === (isSeries ? videoId : null) ? progress : null;
  const code = video ? episodeCode(video) : "";
  const playLabel = [going ? "Resume" : "Play", code, choice === "auto" ? "" : `in ${TIER_NAME[choice]}`].filter(Boolean).join(" ");
  const finding = !soon && streams === null;
  const seasons = [...new Set(inOrder(meta.videos).map((v) => v.season ?? 0))];
  const episodes = inOrder(meta.videos.filter((v) => (v.season ?? 0) === season));
  const out = episodes.filter((v) => isOut(v, now));
  const seasonDone = out.length > 0 && out.every((v) => watched.has(v.id));
  const first = inOrder(meta.videos)[0];
  const length = minutes(meta.runtime);
  const groups = [...new Set((streams ?? []).map((s) => s.addonName))].map((name) => ({ name, items: (streams ?? []).filter((s) => s.addonName === name) }));
  const elsewhere = offers.flatMap((o) => props.services.filter((s) => s.tmdbProviderIds.includes(o.providerId)));
  const searchable = props.services.filter((s) => s.kind === "video" && s.hasSearch);

  const readyLine = () => {
    if (soon) return "Not out yet.";
    if (finding) return "Asking your add-ons…";
    if (!best) return asked === 0 ? "No add-on you have installed lists streams." : "No add-on has a source for this.";
    const r = release(best);
    const what = pictureName(best) || "a source that does not say its quality";
    if (r.ready) return `Ready in ${what}.`;
    return `Found in ${what}${r.seeders ? `, shared by ${r.seeders} ${r.seeders === 1 ? "person" : "people"}` : ""}.`;
  };
  const steps = best
    ? [
        `Asked your ${asked === 1 ? "stream add-on" : `${asked} stream add-ons`} at once and found ${streams?.length} ${streams?.length === 1 ? "source" : "sources"} for this ${isSeries ? "episode" : "title"}.`,
        "Put aside recordings from a cinema and torrents nobody shares.",
        lastUsed?.exact ? "Took the source you played last time, so it goes on where you were." : `Ranked the rest by ${choice === "auto" ? "what this screen can show" : `closeness to ${TIER_NAME[choice]}`}, then the release you played before, then how many people share it.`,
        "If it stops or stalls, the next one takes over from the same second.",
      ]
    : [];

  return (
    <div className="pr-detail" data-testid="detail">
      <section className="pr-banner">
        <div className="pr-banner-art" style={{ backgroundImage: art(meta.background ?? meta.poster) }}>
          {trailer && trailersOn && meta.trailer && !switching && !wantsPlay && <Trailer id={meta.trailer} name={meta.name} />}
        </div>
        <div className="pr-banner-text">
          {back}
          <h1 className="pr-display pr-display-xl">{meta.name}</h1>
          <div className="pr-facts">
            {score(meta) !== null && (
              <button type="button" className="pr-score" onClick={() => reviews.current?.scrollIntoView({ behavior: "smooth" })}>
                <b>{scoreText(meta)}</b> Reviews
              </button>
            )}
            <span>
              {[meta.releaseInfo, isSeries ? `${seasons.filter((s) => s > 0).length} ${seasons.filter((s) => s > 0).length === 1 ? "season" : "seasons"}` : length && lengthText(length), meta.genres.slice(0, 3).join(", ")].filter(Boolean).join(" · ")}
            </span>
          </div>
          {meta.description && <p className="pr-desc">{meta.description}</p>}
          <div className="pr-actions">
            <button type="button" className="pr-btn pr-btn-primary pr-btn-xl" disabled={!best || switching} onClick={() => void play()} data-testid="play-best">
              <PlayIcon size={18} /> {switching ? "Starting…" : soon ? "Not out yet" : playLabel}
            </button>
            <button type="button" className="pr-btn pr-btn-xl" aria-pressed={inWatchlist} onClick={() => void toggleWatch()} data-testid="watchlist-toggle">
              {inWatchlist ? "✓ In watchlist" : "+ Watchlist"}
            </button>
            {!isSeries && !soon && (
              <button type="button" className="pr-btn pr-btn-xl" aria-pressed={watched.has(meta.id)} onClick={() => void mark(null, !watched.has(meta.id))}>
                {watched.has(meta.id) ? "✓ Watched" : "Mark as watched"}
              </button>
            )}
          </div>
          {tiers.length > 0 && (
            <div className="pr-tiers" role="group" aria-label="Quality">
              {[{ tier: "auto" as Choice, facts: "Best for this screen" }, ...tiers].map((t) => (
                <button key={t.tier} type="button" className={`pr-tier${choice === t.tier ? " pr-tier-on" : ""}`} aria-pressed={choice === t.tier} onClick={() => void setPref("playback.quality", t.tier)} data-testid={`tier-${t.tier}`}>
                  <b>{TIER_NAME[t.tier]}</b>
                  <span>{t.facts}</span>
                </button>
              ))}
            </div>
          )}
          <div className="pr-ready" role="status">
            {best && <span className="pr-ok"><TickIcon size={16} /></span>}
            <span>{readyLine()}{going ? ` ${minutesLeft(going)} min left.` : ""}</span>
            {(streams?.length ?? 0) > 0 && (
              <button type="button" className="pr-link" aria-expanded={open} onClick={() => setOpen(!open)} data-testid="how-picked">{open ? "Hide details" : "How was this picked?"}</button>
            )}
          </div>
          {error && <Notice kind="error">{error}</Notice>}
          {streamErrors.map((e) => <Notice key={`${e.addonName}:${e.error}`} kind="warn">{e.addonName ? `${e.addonName}: ` : ""}{e.error}</Notice>)}
          {open && (
            <div className="pr-how">
              {steps.length > 0 && <span className="pr-label">HOW THIS WAS PICKED</span>}
              <ol>{steps.map((s) => <li key={s}>{s}</li>)}</ol>
              <button type="button" className="pr-link" aria-expanded={all} onClick={() => setAll(!all)} data-testid="all-sources">{all ? "Hide the sources" : `Show all ${streams?.length} sources`}</button>
              {all && groups.map((g) => (
                <section key={g.name} className="pr-stream-group">
                  <h3>{g.name}</h3>
                  <ul className="pr-stream-list">
                    {g.items.map((s) => (
                      <li key={s.candidateId}>
                        <button type="button" className="pr-stream" disabled={s.kind === "unsupported" || switching} onClick={() => void play(s)} data-testid="stream">
                          <span className={`pr-kind pr-kind-${s.kind}`}>{KIND_LABEL[s.kind]}</span>
                          <span className="pr-stream-text">
                            <strong>{s.name || s.addonName}</strong>
                            <span className="pr-muted">{s.kind === "unsupported" ? s.reason || "Not playable here" : s.title || s.addonName}</span>
                          </span>
                          {s === best && <span className="pr-tag">Picked</span>}
                          {s.candidateId === lastUsed?.candidateId && <span className="pr-tag" data-testid="stream-last-used">{lastUsed.exact ? "Last played" : "Same release"}</span>}
                        </button>
                      </li>
                    ))}
                  </ul>
                </section>
              ))}
            </div>
          )}
        </div>
      </section>

      <div className="pr-columns">
        {isSeries && (
          <section className="pr-episodes" aria-label="Episodes">
            <div className="pr-season-bar">
              {seasons.map((s) => {
                const list = meta.videos.filter((v) => (v.season ?? 0) === s);
                const seen = list.filter((v) => watched.has(v.id)).length;
                return (
                  <button key={s} type="button" aria-pressed={s === season} className={`pr-season${s === season ? " pr-season-on" : ""}`} onClick={() => setSeason(s)}>
                    <b>{s === 0 ? "Specials" : `Season ${s}`}</b>
                    <span>{seasonWords(list, watched, now)}</span>
                    <span className="pr-track" aria-hidden="true"><span style={{ width: `${(seen / list.length) * 100}%` }} /></span>
                  </button>
                );
              })}
              <span className="pr-grow" />
              <button type="button" className="pr-switch" role="switch" aria-checked={!showSpoilers} onClick={() => void setPref("spoilers.show", !showSpoilers)}><span aria-hidden="true" /> Hide spoilers</button>
              <Segments label="View" value={view} onPick={setView} options={[["list", "List"], ["grid", "Grid"]]} />
            </div>
            <ol className={view === "list" ? "pr-episode-list" : "pr-episode-grid"}>
              {episodes.map((v) => {
                const done = watched.has(v.id);
                const isUp = v.id === videoId;
                const ready = isOut(v, now);
                const part = progress?.videoId === v.id ? progress : null;
                const tag = !ready ? "UPCOMING" : isUp ? (part ? `UP NEXT · ${minutesLeft(part)} MIN LEFT` : "UP NEXT") : done ? "WATCHED" : v.released && Date.parse(v.released) > now - 14 * 86_400_000 ? "NEW" : "";
                const hide = !showSpoilers && !done && !part;
                const title = v.title || `Episode ${v.episode}`;
                const width = part ? percent(part) : done ? 100 : 0;
                const upTo = () => void mark(inOrder(meta.videos).slice(0, inOrder(meta.videos).findIndex((x) => x.id === v.id) + 1).filter((x) => isOut(x, now) && !watched.has(x.id)), true);
                if (view === "grid")
                  return (
                    <li key={v.id}>
                      <button type="button" className={`pr-ep-tile${isUp ? " pr-ep-up" : ""}`} disabled={!ready} onClick={() => pickEpisode(v)}>
                        <span><b>{v.episode}</b><small>{tag.split(" · ")[0]}</small></span>
                        <span>{title}</span>
                        <span className="pr-track" aria-hidden="true"><span style={{ width: `${width}%` }} /></span>
                      </button>
                    </li>
                  );
                return (
                  <li key={v.id} className={`pr-ep${isUp ? " pr-ep-up" : ""}`} onContextMenu={(e) => { e.preventDefault(); upTo(); }} title={ready ? "Right-click marks everything up to here as watched" : undefined}>
                    <button type="button" className="pr-ep-play" disabled={!ready} onClick={() => pickEpisode(v)} aria-label={`Play episode ${v.episode}, ${title}`} data-testid="episode">
                      <span className="pr-ep-no">{v.episode}</span>
                      <span className={`pr-ep-thumb${ready ? "" : " pr-art-soon"}${hide ? " pr-ep-hidden" : ""}`} style={{ backgroundImage: art(v.thumbnail) }}>
                        <span className="pr-track" aria-hidden="true"><span style={{ width: `${width}%` }} /></span>
                      </span>
                      <span className="pr-ep-text">
                        <span className="pr-ep-head"><b>{title}</b>{tag && <small className={isUp ? "pr-tag pr-tag-on" : "pr-tag"}>{tag}</small>}</span>
                        <span className="pr-muted">{[v.released ? `${ready ? "Aired" : "Arrives"} ${dateText(Date.parse(v.released))}` : "", length ? lengthText(length) : ""].filter(Boolean).join(" · ")}</span>
                        <span className={hide || !ready ? "pr-ep-words pr-ep-quiet" : "pr-ep-words"}>{!ready ? "Not out yet." : hide ? "Synopsis hidden until you watch it." : v.overview}</span>
                      </span>
                    </button>
                    <button type="button" className={`pr-round pr-tick${done ? " pr-tick-on" : ""}`} disabled={!ready} aria-pressed={done} aria-label={`Mark episode ${v.episode} as ${done ? "not watched" : "watched"}`} onClick={() => void mark([v], !done)}>
                      <TickIcon />
                    </button>
                  </li>
                );
              })}
            </ol>
            <div className="pr-actions">
              {out.length > 0 && (
                <button type="button" className="pr-btn pr-btn-line" onClick={() => void mark(out, !seasonDone)}>
                  Mark {season === 0 ? "the specials" : `season ${season}`} as {seasonDone ? "not watched" : "watched"}
                </button>
              )}
              {first && isOut(first, now) && <button type="button" className="pr-btn pr-btn-line" onClick={() => { setSeason(first.season ?? 0); pickEpisode(first); }}>Start from episode 1</button>}
            </div>
          </section>
        )}
        <aside className="pr-asides">
          <section className="pr-aside">
            <h2 className="pr-label">HOW YOU WATCH</h2>
            <p><span>Quality</span><span>{TIER_NAME[choice]}</span></p>
            {isSeries && <p><span>Next episode</span><span>Starts after 10 s</span></p>}
            <p><span>Intros</span><span>{"Skip button when the file marks them"}</span></p>
            <p><span>If a source stops</span><span>The next one takes over</span></p>
          </section>
          {searchable.length > 0 && (
            <section className="pr-aside">
              <h2 className="pr-label">{elsewhere.length > 0 ? "ALSO ON YOUR SERVICES" : "LOOK ON YOUR SERVICES"}</h2>
              <div className="pr-actions">
                {(elsewhere.length > 0 ? elsewhere : searchable).map((s) => (
                  <button key={s.id} type="button" className="pr-link" onClick={() => props.onServiceSearch(s.id, meta.name)}>{elsewhere.length > 0 ? "Open in" : "Search"} {s.name} ↗</button>
                ))}
              </div>
            </section>
          )}
        </aside>
      </div>

      {score(meta) !== null && (
        <section className="pr-reviews" ref={reviews} aria-label="Ratings and reviews">
          <h2>Ratings and reviews</h2>
          <span className="pr-score-big">{score(meta)?.toFixed(1)}</span>
          <span className="pr-muted">out of 10 on IMDb</span>
          {/^tt\d+$/.test(meta.id) && <button type="button" className="pr-btn pr-btn-line" onClick={() => props.openExternal(`https://www.imdb.com/title/${meta.id}/reviews/`)}>Read reviews on IMDb ↗</button>}
        </section>
      )}

      {more.length > 0 && (
        <section className="pr-more" aria-label="More like this">
          <h2>More like this</h2>
          <div>
            {more.map((m) => (
              <button key={m.id} type="button" className="pr-more-card" onClick={() => props.onOpen({ type: m.type, id: m.id })}>
                <span style={{ backgroundImage: art(m.background ?? m.poster) }} aria-hidden="true" />
                <b>{m.name}</b>
                <small>{kindName(m.type)} · {facts(m)}</small>
              </button>
            ))}
          </div>
        </section>
      )}

      {consentFor && (
        <Modal title="Peer-to-peer streaming" onClose={() => setConsentFor(null)}>
          <p>
            This stream comes from a torrent. Playing it downloads from other people and uploads to them at the same time, and your IP
            address is visible to them. What you stream is your responsibility under the law where you live.
          </p>
          <div className="pr-actions">
            <button
              type="button"
              className="pr-btn pr-btn-primary"
              data-testid="p2p-allow"
              onClick={async () => {
                await player.consent(true);
                const { first: chosen } = consentFor;
                setConsentFor(null);
                await play(chosen);
              }}
            >
              Allow and play
            </button>
            <button type="button" className="pr-btn" onClick={() => setConsentFor(null)}>Not now</button>
          </div>
        </Modal>
      )}
    </div>
  );
}
