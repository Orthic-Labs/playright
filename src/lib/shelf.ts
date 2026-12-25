// What Home, Discover and Calendar ask for together: the lists an add-on collection offers, and the series a person follows.
import { api, type Addon, type LibraryItem, type MetaPreview, type ProgressItem, type WatchedItem, type WatchItem } from "./api";
import { facts, kindName, unreleased, type Sort } from "./titles";
import type { CardFacts } from "../components/ui";

export interface List {
  transportUrl: string;
  type: string;
  id: string;
  genres: string[];
  pages: boolean;
}

const lists = (addons: Addon[], type: string): (List & { free: boolean })[] =>
  addons.flatMap((a) => a.catalogs.filter((c) => c.type === type).map((c) => ({ transportUrl: a.transportUrl, type, id: c.id, genres: c.genres, pages: c.pages, free: c.extraRequired.length === 0 })));

/** The catalogue ids that come in this order already. */
const ORDERED: Partial<Record<Sort, string>> = { pop: "top", new: "year", top: "imdbRating" };

/** The list that comes in this order, or the first open one, to be sorted here. */
export function listFor(addons: Addon[], type: string, sort: Sort): List | undefined {
  const all = lists(addons, type);
  return all.find((l) => l.id === (ORDERED[sort] ?? "top")) ?? all.find((l) => l.free);
}

/** Every other open list of this type: one page of each joins Discover. */
export function otherLists(addons: Addon[], type: string): List[] {
  const known = new Set(Object.values(ORDERED));
  const main = listFor(addons, type, "pop");
  return lists(addons, type).filter((l) => l.free && !known.has(l.id) && !(l.id === main?.id && l.transportUrl === main.transportUrl));
}

/** What a card says when its list has no order of its own. */
export function cardFacts(m: MetaPreview, addons: Addon[], now: number): CardFacts {
  const soon = unreleased(m, now);
  return {
    badge: soon ? "Soon" : kindName(m.type),
    lead: facts(m),
    soon,
    where: addons.some((a) => a.streams && a.types.includes(m.type)) ? "Plays here" : undefined,
  };
}

export interface Mine {
  progress: ProgressItem[];
  watched: WatchedItem[];
  watchlist: WatchItem[];
  library: LibraryItem[];
}

/** Everything the person has touched. A part that fails is empty; the rest still shows. */
export async function mine(): Promise<Mine> {
  const or = <T,>(p: Promise<T[]>) => p.catch(() => [] as T[]);
  const [progress, watched, watchlist, library] = await Promise.all([or(api.progress()), or(api.watched()), or(api.watchlist()), or(api.library())]);
  return { progress, watched, watchlist, library };
}

/** The series among it, the ones touched last first. */
export function followed(m: Mine): string[] {
  const series = <T extends { type: string }>(l: T[], id: (x: T) => string) => l.filter((x) => x.type === "series").map(id);
  return [...new Set([...series(m.progress, (x) => x.mediaId), ...series(m.watched, (x) => x.mediaId), ...series(m.watchlist, (x) => x.id), ...series(m.library, (x) => x.id)])].slice(0, 100);
}
