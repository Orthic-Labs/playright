import assert from "node:assert/strict";
import { test } from "node:test";
import { rank, release, tiersOf } from "../../src/lib/quality.ts";
import { cardLines, chapterAt, dueEpisode, minutes, mostWatched, seasonWords, sorted, unreleased } from "../../src/lib/titles.ts";

const s = (candidateId: string, name: string, title = "", kind = "torrent") => ({ candidateId, name, title, kind, addonName: "A" }) as never;
const ids = (list: { candidateId: string }[]) => list.map((x) => x.candidateId).join(" ");
const NOW = Date.parse("2026-12-25T12:00:00Z");

test("a release is read from the add-on's text", () => {
  const r = release(s("a", "Torrentio\n4k DV | HDR", "Film.2160p.DDP5.1\n👤 89 💾 6.2 GB ⚙️ X"));
  assert.deepEqual([r.tier, r.picture, r.sound, r.seeders, r.gigabytes, r.ready, r.poor], ["4k", "Dolby Vision", "5.1", 89, 6.2, false, false]);
  assert.equal(release(s("b", "[RD+] Torrentio\n1080p")).ready, true);
  assert.equal(release(s("c", "x\nCAM", "👤 900")).poor, true);
  assert.equal(release(s("d", "x\n1080p", "👤 0 💾 700 MB")).poor, true);
});

test("sources are ranked for the quality that was asked for", () => {
  const list = [s("cam", "CAM 4k", "👤 999"), s("hd", "1080p", "👤 50"), s("uhd", "4k", "👤 30"), s("weak", "4k", "👤 4"), s("web", "x", "", "external"), s("sd", "480p", "👤 9")];
  assert.equal(ids(rank(list, "auto", "4k")), "uhd weak hd sd cam");
  assert.equal(ids(rank(list, "auto", "1080")), "hd sd uhd weak cam");
  assert.equal(ids(rank(list, "saver", "4k")).split(" ")[0], "sd");
  assert.equal(ids(rank(list, "auto", "4k", { candidateId: "hd", exact: true })).split(" ")[0], "hd");
  assert.equal(ids(rank(list, "auto", "4k", { candidateId: "weak", exact: false })).split(" ")[0], "weak");
  assert.deepEqual(tiersOf(list, "4k").map((t) => t.tier), ["4k", "1080", "saver"]);
});

test("the due episode follows what was watched", () => {
  const v = (id: string, season: number, episode: number, released = "2024-01-01T00:00:00Z") => ({ id, title: id, season, episode, released });
  const all = [v("sp", 0, 1), v("a", 1, 1), v("b", 1, 2), v("c", 2, 1), v("d", 2, 2, "2027-01-01T00:00:00Z")];
  const due = (seen: string[], going?: string) => dueEpisode(all, new Set(seen), going, NOW)?.id;
  assert.equal(due([]), "a");
  assert.equal(due(["a"]), "b");
  assert.equal(due(["b"]), "c");
  assert.equal(due(["a"], "a"), "a");
  assert.equal(due(["a", "b", "c", "sp"]), "sp");
  assert.equal(seasonWords(all.slice(3), new Set(["c"]), NOW), "1 of 2 watched · 1 to come");
});

test("lists are ordered and labelled by what was chosen", () => {
  const m = (id: string, extra: object) => ({ id, type: "movie", name: id, ...extra });
  const list = [m("b", { imdbRating: "7", released: "2024-05-01T00:00:00Z", runtime: "108 min" }), m("a", { released: "2025-05-01T00:00:00Z" }), m("c", { imdbRating: "8.6" })];
  const names = (sort: never) => sorted(list, sort).map((x) => x.name).join("");
  assert.equal(names("az" as never), "abc");
  assert.equal(names("top" as never), "cba");
  assert.equal(names("new" as never), "abc");
  assert.equal(cardLines(list[1], "top").lead, "No score yet");
  assert.equal(cardLines(list[0], "new").lead, "1 May 2024");
  assert.equal(minutes("1h 48min"), 108);
  assert.equal(unreleased(m("x", { releaseInfo: "2027" }), NOW), true);
});

test("intro and credits come from the file's own chapters", () => {
  const c = [{ title: "Chapter 1", time: 0 }, { title: "Intro", time: 60 }, { title: "Part A", time: 90 }, { title: "Credits", time: 3000 }];
  assert.deepEqual(chapterAt(c, 70, 3100), { kind: "intro", end: 90 });
  assert.equal(chapterAt(c, 100, 3100), null);
  assert.deepEqual(chapterAt(c, 3050, 3100), { kind: "credits", end: 3100 });
});

test("rewatched titles come first", () => {
  const w = (mediaId: string, plays: number, watchedAt: number) => ({ mediaId, plays, watchedAt, type: "movie", name: mediaId });
  assert.equal(mostWatched([w("a", 1, 9), w("b", 3, 1), w("a", 1, 2)]).map((x) => x.mediaId).join(""), "ba");
});
