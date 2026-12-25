// What the screens say about titles: lengths, dates, order and which episode is due. Pure, so it is tested on its own.
import type { MetaPreview, ProgressItem, Video, WatchedItem } from "./api";

export const DAY = 86_400_000;

/** "1 h 48 min", "49 min" or "2h 5min" in minutes. */
export function minutes(runtime: string | undefined): number | null {
  if (!runtime) return null;
  const h = /(\d+)\s*h/i.exec(runtime);
  const m = /(\d+)\s*m/i.exec(runtime);
  if (h || m) return Number(h?.[1] ?? 0) * 60 + Number(m?.[1] ?? 0);
  const plain = /^\s*(\d+)\s*$/.exec(runtime);
  return plain ? Number(plain[1]) : null;
}

export function lengthText(total: number): string {
  const h = Math.floor(total / 60);
  const m = Math.round(total % 60);
  return h > 0 ? (m > 0 ? `${h} h ${String(m).padStart(2, "0")}` : `${h} h`) : `${m} min`;
}

export const kindName = (type: string) => (type === "series" ? "Series" : type === "movie" ? "Film" : "Video");
export const score = (m: { imdbRating?: string }) => {
  const n = Number(m.imdbRating);
  return Number.isFinite(n) && n > 0 ? n : null;
};
export const scoreText = (m: { imdbRating?: string }) => {
  const n = score(m);
  return n === null ? "No score yet" : `IMDb ${n.toFixed(1)}`;
};
export const releasedAt = (m: { released?: string }) => {
  const t = m.released ? Date.parse(m.released) : Number.NaN;
  return Number.isFinite(t) ? t : null;
};
const year = (m: MetaPreview) => m.releaseInfo?.replace(/[–-]\s*$/u, "").trim() || (m.released ?? "").slice(0, 4);
export const dateText = (t: number) => new Date(t).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" });

/** Not out yet: a release date ahead, or no date and a year ahead. */
export function unreleased(m: MetaPreview, now: number): boolean {
  const at = releasedAt(m);
  if (at !== null) return at > now;
  return Number(year(m).slice(0, 4)) > new Date(now).getUTCFullYear();
}

/** "2025 · 1 h 48 · IMDb 7.9" */
export function facts(m: MetaPreview): string {
  const length = minutes(m.runtime);
  return [year(m), length ? (m.type === "series" ? `${lengthText(length)} episodes` : lengthText(length)) : "", score(m) === null ? "" : scoreText(m)].filter(Boolean).join(" · ");
}

export type Sort = "pop" | "new" | "top" | "az";

export function sorted(items: MetaPreview[], sort: Sort): MetaPreview[] {
  if (sort === "pop") return items;
  const by: Record<Exclude<Sort, "pop">, (a: MetaPreview, b: MetaPreview) => number> = {
    new: (a, b) => (releasedAt(b) ?? -Infinity) - (releasedAt(a) ?? -Infinity) || 0,
    top: (a, b) => (score(b) ?? 0) - (score(a) ?? 0),
    az: (a, b) => a.name.localeCompare(b.name),
  };
  return [...items].sort(by[sort]);
}

/** The two lines under a Discover card: what the list is ordered by comes first. */
export function cardLines(m: MetaPreview, sort: Sort): { lead: string; sub: string; strong: boolean } {
  const length = minutes(m.runtime);
  const long = length ? lengthText(length) : kindName(m.type);
  const at = releasedAt(m);
  const plain = [year(m), long].filter(Boolean).join(" · ");
  if (sort === "new") return { lead: at === null ? year(m) || "No date yet" : dateText(at), sub: `${long} · ${scoreText(m)}`, strong: true };
  if (sort === "top") return { lead: scoreText(m), sub: plain, strong: true };
  return { lead: `${plain} · ${scoreText(m)}`, sub: (m.genres ?? []).slice(0, 3).join(", "), strong: false };
}

export const mergeById = (lists: MetaPreview[][]): MetaPreview[] => [...new Map(lists.flat().map((m) => [`${m.type}:${m.id}`, m] as const).reverse()).values()].reverse();

/** Two lists taken in turn, so films and series share the page. */
export function alternate<T>(a: T[], b: T[]): T[] {
  return Array.from({ length: Math.max(a.length, b.length) }, (_, i) => [a[i], b[i]]).flat().filter((x): x is T => x !== undefined);
}

/** Episodes in order, specials last. */
export function inOrder(videos: Video[]): Video[] {
  const key = (v: Video) => ((v.season || 1e6) as number) * 1e5 + (v.episode ?? 0);
  return [...videos].sort((a, b) => key(a) - key(b));
}
export const isOut = (v: Video, now: number) => !v.released || Date.parse(v.released) <= now;

/** The episode to play next: the one in progress, else the first unwatched one after the last one watched, else the
 *  first. When everything out is watched it is the last one watched. */
export function dueEpisode(videos: Video[], watched: Set<string>, inProgress: string | undefined, now: number): Video | undefined {
  const list = inOrder(videos);
  const going = inProgress && list.find((v) => v.id === inProgress);
  if (going) return going;
  const last = list.reduce((at, v, i) => (watched.has(v.id) ? i : at), -1);
  const next = list.slice(last + 1).find((v) => isOut(v, now) && !watched.has(v.id));
  return next ?? list[Math.max(last, 0)];
}

export const episodeCode = (v: { season?: number | null; episode?: number | null }) => (v.season != null && v.episode != null ? `S${v.season} E${v.episode}` : "");
/** A series video id is "<imdb id>:<season>:<episode>". */
export const codeOfId = (videoId: string | undefined) => {
  const [, season, episode] = (videoId ?? "").split(":");
  return season && episode ? `S${season} E${episode}` : "";
};

export function seasonWords(episodes: Video[], watched: Set<string>, now: number): string {
  const seen = episodes.filter((v) => watched.has(v.id)).length;
  const coming = episodes.filter((v) => !isOut(v, now)).length;
  if (seen === episodes.length && seen > 0) return `All ${seen} watched`;
  return [seen ? `${seen} of ${episodes.length} watched` : `${episodes.length} ${episodes.length === 1 ? "episode" : "episodes"}`, coming ? `${coming} to come` : ""].filter(Boolean).join(" · ");
}

export const minutesLeft = (p: ProgressItem) => Math.max(1, Math.round((p.durationSec - p.positionSec) / 60));
export const percent = (p: ProgressItem) => (p.durationSec > 0 ? Math.min(100, (p.positionSec / p.durationSec) * 100) : 0);

/** Watched titles, most often first; a series counts its episodes' repeats. */
export function mostWatched(items: WatchedItem[]): WatchedItem[] {
  const by = new Map<string, WatchedItem>();
  for (const w of items) {
    const known = by.get(w.mediaId);
    if (known) known.plays += w.plays - 1;
    else by.set(w.mediaId, { ...w });
  }
  return [...by.values()].sort((a, b) => b.plays - a.plays || b.watchedAt - a.watchedAt);
}

/** "today", "yesterday", a weekday within a week, else the date. */
export function dayText(t: number, now: number): string {
  const day = (x: number) => Math.floor((x - new Date(x).getTimezoneOffset() * 60_000) / DAY);
  const d = day(t) - day(now);
  if (d === 0) return "today";
  if (d === -1) return "yesterday";
  if (d === 1) return "tomorrow";
  const date = new Date(t);
  return Math.abs(d) < 7 ? date.toLocaleDateString("en-GB", { weekday: "long" }) : date.toLocaleDateString("en-GB", { day: "numeric", month: "short" });
}

/** A named part of the file that people skip, while the position is in it. */
export function chapterAt(chapters: { title: string; time: number }[], position: number, duration: number): { kind: "intro" | "credits"; end: number } | null {
  const i = chapters.findLastIndex((c) => c.time <= position + 0.25);
  if (i < 0) return null;
  const title = chapters[i].title;
  const end = chapters[i + 1]?.time ?? duration;
  if (/\b(intro|opening|op|recap|title sequence)\b/i.test(title)) return { kind: "intro", end };
  if (/\b(credits|ending|outro|ed)\b/i.test(title) && position > duration / 2) return { kind: "credits", end };
  return null;
}
