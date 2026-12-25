// Home: the title to go on with, what is next, a few moods that really filter, then shelves. Everything it says comes from
// the add-ons or from what was watched here; a part that has nothing to show is left out, and one failing add-on shows its
// error in its own row only.
import { useEffect, useMemo, useState } from "react";
import { api, errorText, type Addon, type CatalogRow, type HistoryItem, type Meta, type MetaPreview, type ProgressItem, type ServiceInfo, type Video } from "../lib/api";
import { codeOfId, DAY, dayText, dueEpisode, episodeCode, facts, isOut, kindName, lengthText, mergeById, minutes, minutesLeft, mostWatched, percent, releasedAt, scoreText, score, unreleased } from "../lib/titles";
import { cardFacts, followed, listFor, mine, type Mine } from "../lib/shelf";
import { art, Notice, Poster, Shelf, TrailerPoster, type CardFacts } from "../components/ui";
import { PlayIcon } from "../components/icons";

export interface Open {
  type: string;
  id: string;
  videoId?: string;
  play?: boolean;
}

/** Something to go on with: a saved place, or the next episode of a series. */
interface Going {
  type: string;
  id: string;
  name: string;
  poster?: string;
  videoId?: string;
  left?: number;
  pct: number;
}

const fromProgress = (p: ProgressItem): Going => ({ type: p.type, id: p.mediaId, name: p.name, poster: p.poster, videoId: p.videoId ?? undefined, left: minutesLeft(p), pct: percent(p) });
const span = (min: number) => (min >= 60 ? lengthText(min) : `${min} min`);

type Mood = "short" | "fresh" | "rewatch" | "more" | "any";
const MOODS: [Mood, string, string][] = [
  ["short", "Under 90 minutes", "shortest first"],
  ["fresh", "Something new", "newest first"],
  ["rewatch", "A comfort rewatch", "most rewatched first"],
  ["more", "One more episode", "least time left first"],
  ["any", "Surprise me", ""],
];

interface Pick {
  item: MetaPreview;
  facts: string;
  videoId?: string;
}

function Hero({ going, onOpen }: { going: Going; onOpen: (o: Open) => void }) {
  const [meta, setMeta] = useState<Meta | null>(null);
  useEffect(() => {
    let live = true;
    setMeta(null);
    api.meta(going.type, going.id).then((m) => live && setMeta(m)).catch(() => {});
    return () => {
      live = false;
    };
  }, [going.type, going.id]);
  const video = meta?.videos.find((v) => v.id === going.videoId);
  const place = video && video.season != null ? `SEASON ${video.season}, EPISODE ${video.episode}` : codeOfId(going.videoId) || kindName(going.type).toUpperCase();
  const words = video ? [video.title, video.overview].filter(Boolean).join(". ") : meta?.description;
  const go = () => onOpen({ type: going.type, id: going.id, videoId: going.videoId, play: true });
  return (
    <section className="pr-hero" style={{ backgroundImage: art(meta?.background ?? going.poster) }} aria-label="Continue watching">
      <div className="pr-hero-shade">
        <span className="pr-kicker">{going.left === undefined ? "UP NEXT" : "CONTINUE"} · {place}</span>
        <h1 className="pr-display">{meta?.name ?? going.name}</h1>
        {words && <p className="pr-hero-words">{words}</p>}
        {meta && (
          <div className="pr-facts">
            {score(meta) !== null && <span className="pr-tag">{scoreText(meta)}</span>}
            {meta.releaseInfo && <span className="pr-tag">{meta.releaseInfo}</span>}
            <span>{meta.genres.slice(0, 3).join(", ")}</span>
          </div>
        )}
        {going.left !== undefined && <span className="pr-track" aria-hidden="true"><span style={{ width: `${going.pct}%` }} /></span>}
        <div className="pr-actions">
          <button type="button" className="pr-btn pr-btn-primary pr-btn-lg" onClick={go} autoFocus data-testid="resume-primary">
            <PlayIcon /> {going.left === undefined ? `Play ${codeOfId(going.videoId)}` : `Resume · ${span(going.left)} left`}
          </button>
          <button type="button" className="pr-btn pr-btn-lg" onClick={() => onOpen({ type: going.type, id: going.id })}>
            {going.type === "series" ? "Episodes" : "Details"}
          </button>
          <span className="pr-hint">Enter {going.left === undefined ? "plays" : "resumes"}</span>
        </div>
      </div>
    </section>
  );
}

function Welcome({ item, onOpen }: { item: MetaPreview; onOpen: (o: Open) => void }) {
  return (
    <section className="pr-hero" style={{ backgroundImage: art(item.background ?? item.poster) }} aria-label="Popular now">
      <div className="pr-hero-shade">
        <span className="pr-kicker">POPULAR NOW · {kindName(item.type).toUpperCase()}</span>
        <h1 className="pr-display">{item.name}</h1>
        {item.description && <p className="pr-hero-words">{item.description}</p>}
        <div className="pr-facts">
          <span className="pr-tag">{scoreText(item)}</span>
          <span>{[item.releaseInfo, (item.genres ?? []).slice(0, 3).join(", ")].filter(Boolean).join(" · ")}</span>
        </div>
        <div className="pr-actions">
          <button type="button" className="pr-btn pr-btn-primary pr-btn-lg" onClick={() => onOpen({ type: item.type, id: item.id, play: true })} data-testid="welcome-play">
            <PlayIcon /> Play
          </button>
          <button type="button" className="pr-btn pr-btn-lg" onClick={() => onOpen({ type: item.type, id: item.id })}>Details</button>
        </div>
      </div>
    </section>
  );
}

export default function Home(props: {
  servicesById: Map<string, ServiceInfo>;
  onOpen: (o: Open) => void;
  onOpenService: (id: string) => void;
  onDiscover: (type: string) => void;
  onCalendar: () => void;
  onAddons: () => void;
}) {
  const [now] = useState(() => Date.now());
  const [rows, setRows] = useState<CatalogRow[] | null>(null);
  const [rowsError, setRowsError] = useState("");
  const [me, setMe] = useState<Mine | null>(null);
  const [addons, setAddons] = useState<Addon[]>([]);
  const [nextUps, setNextUps] = useState<(Going & { meta: Meta })[] | null>(null);
  const [fresh, setFresh] = useState<{ meta: Meta; video: Video }[]>([]);
  const [because, setBecause] = useState<{ title: string; sub: string; type: string; items: MetaPreview[] } | null>(null);
  const [history, setHistory] = useState<HistoryItem[]>([]);
  const [mood, setMood] = useState<Mood | null>(null);
  const [dice, setDice] = useState(0);

  const load = () => {
    setRows(null);
    setRowsError("");
    api.home().then(setRows).catch((e) => setRowsError(errorText(e)));
  };

  useEffect(() => {
    let live = true;
    load();
    api.history(12).then((r) => live && setHistory(r)).catch(() => {});
    void (async () => {
      const [all, everything] = await Promise.all([api.addons().catch(() => [] as Addon[]), mine()]);
      // A local file is named by the open dialog only, so it cannot be gone back to from here.
      const m = { ...everything, progress: everything.progress.filter((p) => p.type !== "local") };
      if (!live) return;
      setAddons(all);
      setMe(m);

      const going = new Set(m.progress.map((p) => p.mediaId));
      const seen = [...new Set(m.watched.filter((w) => w.type === "series" && !going.has(w.mediaId)).map((w) => w.mediaId))].slice(0, 4);
      const metas = await Promise.all(seen.map((id) => api.meta("series", id).catch(() => null)));
      if (!live) return;
      const watchedIds = new Set(m.watched.map((w) => w.videoId ?? w.mediaId));
      setNextUps(
        metas.flatMap((meta) => {
          const due = meta && dueEpisode(meta.videos, watchedIds, undefined, now);
          if (!meta || !due || watchedIds.has(due.id) || !isOut(due, now)) return [];
          return [{ type: "series", id: meta.id, name: meta.name, poster: meta.poster, videoId: due.id, pct: 0, meta }];
        }),
      );

      const episodes = await api.episodes(followed(m)).catch(() => [] as Meta[]);
      if (!live) return;
      setFresh(
        episodes
          .flatMap((meta) => {
            const out = meta.videos.filter((v) => v.released && isOut(v, now) && Date.parse(v.released) > now - 7 * DAY && !watchedIds.has(v.id));
            const video = out.sort((a, b) => Date.parse(b.released ?? "") - Date.parse(a.released ?? ""))[0];
            return video ? [{ meta, video }] : [];
          })
          .sort((a, b) => Date.parse(b.video.released ?? "") - Date.parse(a.video.released ?? "")),
      );

      const lastSeen = m.watched[0];
      const about = lastSeen && (await api.meta(lastSeen.type, lastSeen.mediaId).catch(() => null));
      const list = about && listFor(all, about.type, "pop");
      const genre = about?.genres.find((g) => list?.genres.includes(g));
      if (!live || !about || !list || !genre) return;
      const items = await api.catalogPage(list.transportUrl, list.type, list.id, 0, genre).catch(() => []);
      const seenTitles = new Set(m.watched.map((w) => w.mediaId));
      const close = items.filter((i) => !seenTitles.has(i.id)).sort((a, b) => shared(b, about) - shared(a, about));
      if (live && close.length > 0)
        setBecause({ title: `Because you ${about.type === "movie" ? "finished" : "watched"} ${about.name}`, sub: `Popular in ${about.genres.slice(0, 2).join(" and ")}`, type: about.type, items: close.slice(0, 20) });
    })();
    return () => {
      live = false;
    };
  }, [now]);

  const going: Going[] = [...(me?.progress ?? []).map(fromProgress), ...(nextUps ?? [])];
  const loaded = useMemo(() => mergeById((rows ?? []).map((r) => r.items)), [rows]);
  const welcome = me && nextUps && going.length === 0 ? loaded.find((m) => m.background && !unreleased(m, now)) : undefined;
  const tonight = fresh.find((f) => Date.parse(f.video.released ?? "") > now - DAY);
  const openTitle = (m: MetaPreview) => props.onOpen({ type: m.type, id: m.id });
  const playTitle = (m: MetaPreview) => props.onOpen({ type: m.type, id: m.id, play: true });

  const picks = useMemo((): Pick[] => {
    if (!mood || !me) return [];
    const seen = new Set(me.watched.map((w) => w.mediaId));
    const pool = loaded.filter((m) => !unreleased(m, now));
    const plain = (m: MetaPreview): Pick => ({ item: m, facts: `${kindName(m.type)} · ${facts(m)}` });
    if (mood === "short")
      return pool
        .filter((m) => m.type === "movie" && !seen.has(m.id) && (minutes(m.runtime) ?? 999) < 90)
        .sort((a, b) => (minutes(a.runtime) ?? 0) - (minutes(b.runtime) ?? 0))
        .slice(0, 4)
        .map(plain);
    if (mood === "fresh")
      return pool
        .filter((m) => !seen.has(m.id) && (releasedAt(m) ?? 0) > now - 120 * DAY)
        .sort((a, b) => (releasedAt(b) ?? 0) - (releasedAt(a) ?? 0))
        .slice(0, 4)
        .map(plain);
    if (mood === "rewatch")
      return mostWatched(me.watched)
        .slice(0, 4)
        .map((w) => ({ item: { id: w.mediaId, type: w.type, name: w.name, poster: w.poster, ...loaded.find((m) => m.id === w.mediaId) }, facts: `${kindName(w.type)} · ${w.plays > 1 ? `seen ${w.plays} times` : "seen once"}` }));
    if (mood === "more")
      return [
        ...me.progress.filter((p) => p.type === "series").sort((a, b) => minutesLeft(a) - minutesLeft(b)).map((p) => ({ item: { id: p.mediaId, type: p.type, name: p.name, poster: p.poster }, facts: `${codeOfId(p.videoId)} · ${span(minutesLeft(p))} left`, videoId: p.videoId })),
        ...(nextUps ?? []).map((n) => ({ item: n.meta as MetaPreview, facts: `${codeOfId(n.videoId)} · starts fresh`, videoId: n.videoId })),
      ].slice(0, 4);
    const unseen = pool.filter((m) => !seen.has(m.id) && m.background);
    return unseen.length > 0 ? [plain(unseen[Math.floor(dice * unseen.length)])] : [];
  }, [mood, me, loaded, nextUps, dice, now]);

  const moodOf = MOODS.find(([id]) => id === mood);
  const rowTitle = (row: CatalogRow) => `${row.name} ${row.type === "movie" ? "films" : row.type === "series" ? "series" : ""}`.trim();
  const opened = history.filter((h) => props.servicesById.has(h.serviceId));

  return (
    <div className="pr-page pr-home" data-testid="home">
      {(going.length > 0 || welcome) && (
        <div className="pr-hero-row">
          {going.length > 0 ? <Hero going={going[0]} onOpen={props.onOpen} /> : welcome && <Welcome item={welcome} onOpen={props.onOpen} />}
          {(going.length > 1 || tonight) && (
            <aside className="pr-next-list" aria-label="Up next for you">
              {going.length > 1 && <h2 className="pr-label">UP NEXT FOR YOU</h2>}
              {going.slice(1, 4).map((g) => (
                <button key={`${g.id}:${g.videoId ?? ""}`} type="button" className="pr-next-card" onClick={() => props.onOpen({ type: g.type, id: g.id, videoId: g.videoId, play: true })} data-testid="resume-card">
                  <span className="pr-next-art" style={{ backgroundImage: art(g.poster) }} aria-hidden="true" />
                  <span className="pr-next-text">
                    <b>{g.name}</b>
                    <span>{[codeOfId(g.videoId) || kindName(g.type), g.left === undefined ? "starts fresh" : `${span(g.left)} left`].join(" · ")}</span>
                    <span className="pr-track" aria-hidden="true"><span style={{ width: `${g.pct}%` }} /></span>
                  </span>
                </button>
              ))}
              {tonight && (
                <p className="pr-dashed">
                  New {dayText(Date.parse(tonight.video.released ?? ""), now)}: <b>{tonight.meta.name}</b> {episodeCode(tonight.video)}.{" "}
                  <button type="button" className="pr-link" onClick={() => props.onOpen({ type: "series", id: tonight.meta.id, videoId: tonight.video.id, play: true })}>Play now</button>
                </p>
              )}
            </aside>
          )}
        </div>
      )}

      {loaded.length > 0 && (
        <section className="pr-section" aria-label="Tonight">
          <div className="pr-chips">
            <span className="pr-serif">Tonight I want</span>
            {MOODS.map(([id, label]) => (
              <button
                key={id}
                type="button"
                className={`pr-chip${id === mood ? " pr-chip-on" : ""}`}
                aria-pressed={id === mood}
                onClick={() => {
                  setDice(Math.random());
                  setMood(id === mood ? null : id);
                }}
                data-testid={`mood-${id}`}
              >
                {label}
              </button>
            ))}
          </div>
          {moodOf && (
            <div className="pr-mood" data-testid="mood-picks">
              <header className="pr-section-head">
                <h2>{moodOf[1]}</h2>
                <span className="pr-muted">{picks.length === 0 ? "nothing fits yet" : picks.length === 1 ? "1 pick for you" : `${picks.length} picks, ${moodOf[2]}`}</span>
                {mood === "any" && <button type="button" className="pr-link" onClick={() => setDice(Math.random())}>Another one</button>}
                <button type="button" className="pr-link" onClick={() => setMood(null)}>Clear</button>
              </header>
              {picks.length === 0 && <p className="pr-muted">{mood === "rewatch" ? "Titles you finish in Stream show up here." : mood === "more" ? "Start a series and its next episode shows up here." : "None of the titles on this page fit. Discover has more."}</p>}
              <div className="pr-picks">
                {picks.map((p) => (
                  <article key={p.item.id} className="pr-pick">
                    <button type="button" className="pr-pick-art" style={{ backgroundImage: art(p.item.background ?? p.item.poster) }} aria-label={`About ${p.item.name}`} onClick={() => openTitle(p.item)} />
                    <b>{p.item.name}</b>
                    <span className="pr-muted">{p.facts}</span>
                    <button type="button" className="pr-btn pr-btn-primary" onClick={() => props.onOpen({ type: p.item.type, id: p.item.id, videoId: p.videoId, play: true })}>Play</button>
                  </article>
                ))}
              </div>
            </div>
          )}
        </section>
      )}

      {because && (
        <Shelf title={because.title} aside={<><span className="pr-muted">{because.sub}</span><SeeAll onClick={() => props.onDiscover(because.type)} /></>}>
          {because.items.map((m) => <TrailerPoster key={m.id} item={m} onOpen={openTitle} onPlay={playTitle} facts={cardFacts(m, addons, now)} />)}
        </Shelf>
      )}

      {fresh.length > 0 && (
        <Shelf title="New episodes this week" aside={<><span className="pr-muted">From series you follow</span><SeeAll onClick={props.onCalendar} /></>}>
          {fresh.map(({ meta, video }) => {
            const facts: CardFacts = { badge: video.episode === 1 && (video.season ?? 1) > 1 ? "Returns" : "New", lead: [episodeCode(video), dayText(Date.parse(video.released ?? ""), now), score(meta) === null ? "" : scoreText(meta)].filter(Boolean).join(" · ") };
            const open = (play: boolean) => () => props.onOpen({ type: "series", id: meta.id, videoId: video.id, play });
            return <TrailerPoster key={video.id} item={meta} onOpen={open(false)} onPlay={open(true)} facts={facts} />;
          })}
        </Shelf>
      )}

      {me && me.watchlist.length > 0 && (
        <Shelf title="Watchlist">
          {me.watchlist.map((w) => <Poster key={w.id} item={{ ...loaded.find((m) => m.id === w.id), id: w.id, type: w.type, name: w.name, poster: w.poster }} onOpen={openTitle} facts={{ badge: kindName(w.type) }} />)}
        </Shelf>
      )}

      {rowsError && (
        <Notice kind="error">
          Catalogues could not load: {rowsError} <button type="button" className="pr-link" onClick={load}>Retry</button>
        </Notice>
      )}
      {rows === null && !rowsError && (
        <Shelf title={<span className="pr-skel pr-skel-text" />} skeleton>
          {Array.from({ length: 8 }, (_, i) => <span key={i} className="pr-poster" aria-hidden="true"><span className="pr-art pr-skel" /></span>)}
        </Shelf>
      )}
      {rows?.length === 0 && (
        <div className="pr-dashed pr-empty">
          <b>Nothing here yet</b>
          Add an add-on to fill this page.
          <button type="button" className="pr-btn pr-btn-primary" onClick={props.onAddons}>Go to Add-ons</button>
        </div>
      )}
      {rows?.map((row) => (
        <Shelf key={`${row.transportUrl}:${row.type}:${row.id}`} title={rowTitle(row)} aside={<><span className="pr-muted">{row.addonName}</span>{(row.type === "movie" || row.type === "series") && <SeeAll onClick={() => props.onDiscover(row.type)} />}</>}>
          {row.error ? <Notice kind="warn">{row.addonName}: {row.error}</Notice> : row.items.map((m) => <TrailerPoster key={m.id} item={m} onOpen={openTitle} onPlay={playTitle} facts={cardFacts(m, addons, now)} />)}
        </Shelf>
      ))}

      {opened.length > 0 && (
        <section className="pr-section" aria-label="Opened in your services">
          <header className="pr-section-head">
            <h2>Opened in your services</h2>
            <span className="pr-muted">pages you opened, not watch history</span>
          </header>
          <div className="pr-svc-cards">
            {opened.slice(0, 6).map((h) => {
              const svc = props.servicesById.get(h.serviceId);
              return (
                <button key={`${h.serviceId}:${h.url}`} type="button" className="pr-svc-card" onClick={() => props.onOpenService(h.serviceId)}>
                  <b>{h.title || h.url.replace(/^https:\/\/(www\.)?/, "")}</b>
                  <small>{svc?.name ?? h.serviceId} · {dayText(h.openedAt, now)}</small>
                </button>
              );
            })}
          </div>
        </section>
      )}
    </div>
  );
}

const SeeAll = ({ onClick }: { onClick: () => void }) => (
  <button type="button" className="pr-link pr-see-all" onClick={onClick}>See all</button>
);

/** Genres two titles share. */
export const shared = (a: MetaPreview, b: MetaPreview) => (a.genres ?? []).filter((g) => b.genres?.includes(g)).length;
