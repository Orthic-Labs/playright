// Discover: every title the add-ons list, by type, order and genre. The order comes from the add-on when it has one;
// otherwise what has loaded is sorted here, and the summary says so. Back returns to the same place in the list.
import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorText, type Addon, type MetaPreview } from "../lib/api";
import { alternate, cardLines, kindName, mergeById, releasedAt, sorted, unreleased, type Sort } from "../lib/titles";
import { listFor, otherLists } from "../lib/shelf";
import { Notice, Poster, Segments } from "../components/ui";

export type Kind = "all" | "movie" | "series";
const SORTS: [Sort, string][] = [["pop", "Popular"], ["new", "New releases"], ["top", "Top rated"], ["az", "A to Z"]];
const WORDS: Record<Sort, string> = { pop: "most popular first", new: "newest first", top: "highest IMDb score first", az: "A to Z" };
/** Pages of each list asked for before the first look at a sorted order. */
const FIRST_PAGES: Record<Sort, number> = { pop: 1, new: 2, top: 2, az: 2 };
const YEARS_BACK = 3;

/** Where one list has got to. */
interface Cursor {
  type: string;
  skip: number;
  year: number;
  items: MetaPreview[];
  done: boolean;
}
interface Loaded {
  cursors: Cursor[];
  others: MetaPreview[];
}
interface Kept {
  kind: Kind;
  sort: Sort;
  genre: string;
  loaded: Map<string, Loaded>;
  scroll: number;
}

const SORT_KEY = "stream.discover.sort";
const sortFor = (kind: Kind): Sort => {
  const known = localStorage.getItem(`${SORT_KEY}.${kind}`);
  return SORTS.some(([s]) => s === known) ? (known as Sort) : "pop";
};

/** Kept while the app runs, so Back finds the list as it was. */
let kept: Kept | null = null;
export function discover(kind: Kind) {
  kept = { kind, sort: sortFor(kind), genre: "", loaded: new Map(), scroll: 0 };
}

async function more(addons: Addon[], c: Cursor, sort: Sort, genre: string): Promise<Cursor> {
  const list = listFor(addons, c.type, sort);
  if (!list) return { ...c, done: true };
  // The list of new titles is by year, so its genre is picked out here.
  const byYear = sort === "new" && list.id === "year";
  const filter = byYear ? String(c.year) : genre && list.genres.includes(genre) ? genre : undefined;
  if (c.skip > 0 && !list.pages) return { ...c, done: true };
  const page = await api.catalogPage(list.transportUrl, list.type, list.id, c.skip, filter);
  if (page.length > 0) return { ...c, skip: c.skip + page.length, items: [...c.items, ...page] };
  const older = c.year - 1;
  return byYear && older > new Date().getUTCFullYear() - YEARS_BACK ? more(addons, { ...c, skip: 0, year: older }, sort, genre) : { ...c, done: true };
}

export default function Discover(props: { onOpen: (m: MetaPreview) => void }) {
  if (!kept) discover("all");
  const state = kept as Kept;
  const [kind, setKind] = useState(state.kind);
  const [sort, setSort] = useState(state.sort);
  const [genre, setGenre] = useState(state.genre);
  const [addons, setAddons] = useState<Addon[] | null>(null);
  const [, redraw] = useState(0);
  const [error, setError] = useState("");
  const [now] = useState(() => Date.now());
  const busy = useRef("");
  const root = useRef<HTMLDivElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const types = useMemo(() => (kind === "all" ? ["movie", "series"] : [kind]), [kind]);
  const keyOf = (g: string) => `${kind}|${sort}|${g}`;
  const loaded = state.loaded.get(keyOf(genre));

  useEffect(() => {
    let live = true;
    api.addons().then((a) => live && setAddons(a)).catch((e) => live && setError(errorText(e)));
    return () => {
      live = false;
    };
  }, []);

  // The page that scrolls belongs to the shell; its place is noted as it moves.
  useEffect(() => {
    const scroller = scrollerOf(root.current);
    if (!scroller) return;
    scroller.scrollTop = state.scroll;
    const note = () => {
      state.scroll = scroller.scrollTop;
    };
    scroller.addEventListener("scroll", note, { passive: true });
    return () => scroller.removeEventListener("scroll", note);
  }, [state]);

  const load = async (g: string, pages: number) => {
    if (!addons) return;
    const key = keyOf(g);
    if (busy.current === key) return;
    busy.current = key;
    setError("");
    try {
      const year = new Date().getUTCFullYear();
      let at = state.loaded.get(key) ?? {
        cursors: types.map((type) => ({ type, skip: 0, year, items: [], done: false })),
        others: (await Promise.all(types.flatMap((t) => otherLists(addons, t)).map((l) => api.catalogPage(l.transportUrl, l.type, l.id).catch(() => [])))).flat(),
      };
      for (let i = 0; i < pages; i++) {
        at = { ...at, cursors: await Promise.all(at.cursors.map((c) => (c.done ? c : more(addons, c, sort, g)))) };
      }
      state.loaded.set(key, at);
      redraw((n) => n + 1);
    } catch (e) {
      setError(errorText(e));
    } finally {
      if (busy.current === key) busy.current = "";
    }
  };

  useEffect(() => {
    Object.assign(state, { kind, sort, genre });
    if (addons && !state.loaded.has(keyOf(genre))) void load(genre, FIRST_PAGES[sort]);
  }, [addons, kind, sort, genre]);

  const itemsOf = (l: Loaded | undefined, g: string) => {
    if (!l) return [];
    const [a, b] = l.cursors.map((c) => c.items);
    const all = mergeById([alternate(a ?? [], b ?? []), l.others]).filter((m) => (!g || m.genres?.includes(g)) && (sort !== "new" || (releasedAt(m) !== null && !unreleased(m, now))));
    return sorted(all, sort);
  };
  const items = itemsOf(loaded, genre);
  const base = genre ? itemsOf(state.loaded.get(keyOf("")), "") : items;
  const done = !!loaded && loaded.cursors.every((c) => c.done);
  const genres = useMemo(() => [...new Set(types.flatMap((t) => (addons && listFor(addons, t, "pop")?.genres) || []))], [addons, types]);

  // The next page is asked for before the end comes into view.
  useEffect(() => {
    const mark = end.current;
    if (!mark || !loaded || done || error) return;
    const seen = new IntersectionObserver((e) => e[0].isIntersecting && void load(genre, 1), { rootMargin: "600px" });
    seen.observe(mark);
    return () => seen.disconnect();
  }, [loaded, done, error, genre]);

  const chooseKind = (k: Kind) => {
    setKind(k);
    setSort(sortFor(k));
    setGenre("");
  };
  const chooseSort = (s: Sort) => {
    localStorage.setItem(`${SORT_KEY}.${kind}`, s);
    setSort(s);
  };
  const word = kind === "movie" ? (items.length === 1 ? "film" : "films") : kind === "series" ? "series" : items.length === 1 ? "title" : "titles";
  const sortedHere = addons && sort !== "pop" && (sort === "az" || types.some((t) => !["year", "imdbRating"].includes(listFor(addons, t, sort)?.id ?? "")));
  const chip = (g: string, label: string, n: number | null) => (
    <button key={g} type="button" className={`pr-chip${g === genre ? " pr-chip-on" : ""}`} aria-pressed={g === genre} onClick={() => setGenre(g)}>
      {label} {n !== null && <small>{n}</small>}
    </button>
  );

  return (
    <div className="pr-page pr-discover" data-testid="discover" ref={root}>
      <header className="pr-discover-head">
        <h1 className="pr-title">Discover</h1>
        <Segments label="Type" value={kind} onPick={chooseKind} options={[["all", "All"], ["movie", "Films"], ["series", "Series"]]} />
        <span className="pr-grow" />
        <span className="pr-muted">Sort by</span>
        <Segments label="Sort by" value={sort} onPick={chooseSort} options={SORTS} />
      </header>
      <div className="pr-chips" role="group" aria-label="Genre">
        {chip("", "All", base.length || null)}
        {genres.map((g) => chip(g, g, g === genre ? items.length : (base.filter((m) => m.genres?.includes(g)).length || null)))}
      </div>
      <div className="pr-summary" role="status">
        <b>{loaded ? `${items.length}${done ? "" : "+"} ${word}${genre ? ` in ${genre}` : ""}, ${WORDS[sort]}` : "Loading…"}</b>
        {sortedHere && loaded && !done && <span className="pr-muted">Sorted from what has loaded so far; scroll for more.</span>}
        {(genre || kind !== "all") && <button type="button" className="pr-link" onClick={() => chooseKind("all")}>Clear filters</button>}
      </div>
      {error && (
        <Notice kind="error">
          {error} <button type="button" className="pr-link" onClick={() => void load(genre, 1)}>Retry</button>
        </Notice>
      )}
      {loaded && done && items.length === 0 && (
        <div className="pr-dashed pr-empty">
          <b>Nothing matches yet</b>
          None of your add-ons list a title for this mix. Try another genre, or clear the filters.
        </div>
      )}
      <div className="pr-grid">
        {items.map((m) => (
          <Poster key={`${m.type}:${m.id}`} item={m} onOpen={props.onOpen} facts={{ badge: kindName(m.type), soon: unreleased(m, now), ...cardLines(m, sort) }} />
        ))}
        {!loaded && !error && Array.from({ length: 12 }, (_, i) => <span key={i} className="pr-poster" aria-hidden="true"><span className="pr-art pr-skel" /></span>)}
      </div>
      <div ref={end} />
    </div>
  );
}

function scrollerOf(from: HTMLElement | null): HTMLElement | null {
  for (let el = from; el; el = el.parentElement) {
    if (/(auto|scroll)/.test(getComputedStyle(el).overflowY)) return el;
  }
  return null;
}
