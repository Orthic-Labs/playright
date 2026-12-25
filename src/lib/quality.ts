// Which source plays. Add-ons describe a release in free text ("4k DV", "👤 89 💾 6.2 GB"); this reads the quality,
// health and size out of it, and ranks the sources for a chosen quality. Nothing here asks the network.
import type { LastUsed, StreamCandidate } from "./api";

export type Tier = "4k" | "1080" | "720" | "saver";
export type Choice = "auto" | Tier;

export const TIERS: Tier[] = ["4k", "1080", "720", "saver"];
export const TIER_NAME: Record<Choice, string> = { auto: "Auto", "4k": "4K", "1080": "1080p", "720": "720p", saver: "Data saver" };

export interface Release {
  tier: Tier | null;
  /** "Dolby Vision", "HDR" or nothing. */
  picture: string;
  /** "Atmos", "7.1", "5.1" or nothing. */
  sound: string;
  /** People sharing it; null when the add-on does not say. */
  seeders: number | null;
  gigabytes: number | null;
  /** A link, or a torrent a debrid service already holds: it starts without finding peers. */
  ready: boolean;
  /** Filmed in a cinema, or nobody shares it. */
  poor: boolean;
}

export function release(c: StreamCandidate): Release {
  const text = `${c.name ?? ""} ${c.title ?? ""}`;
  const has = (re: RegExp) => re.test(text);
  const tier: Tier | null = has(/\b(2160p?|4k|uhd)\b/i) ? "4k" : has(/\b1080[pi]?\b/i) ? "1080" : has(/\b720p?\b/i) ? "720" : has(/\b(576p?|480p?|360p?|sd|dvdrip)\b/i) ? "saver" : null;
  const seeders = /👤\s*(\d+)/u.exec(text);
  const size = /💾\s*([\d.]+)\s*([GM])i?B/iu.exec(text);
  const count = seeders ? Number(seeders[1]) : null;
  return {
    tier,
    picture: has(/\b(dv|dovi|dolby.?vision)\b/i) ? "Dolby Vision" : has(/\bhdr(10)?\+?/i) ? "HDR" : "",
    sound: has(/atmos/i) ? "Atmos" : has(/\b7\.1\b/) ? "7.1" : has(/(\b|[a-z])5\.1\b/i) ? "5.1" : "",
    seeders: count,
    gigabytes: size ? Number(size[1]) / (size[2].toUpperCase() === "M" ? 1024 : 1) : null,
    ready: c.kind === "direct" || has(/\[[A-Z]{2}\+\]|⚡/u),
    poor: has(/\b(cam|camrip|hdcam|hdts|telesync|telecine)\b/i) || (c.kind === "torrent" && count === 0),
  };
}

/** The best quality this screen can show. */
export function screenTier(physicalHeight: number): Tier {
  return physicalHeight >= 1600 ? "4k" : physicalHeight >= 900 ? "1080" : "720";
}

const health = (r: Release) => (r.ready ? 3 : (r.seeders ?? 0) >= 20 ? 2 : (r.seeders ?? 1) >= 3 ? 1 : 0);

/** Sources to play for `choice`, best first. External pages and unplayable streams are never picked by themselves.
 *  Order: sound copies first, then the exact stream played before, quality, the release played before, then health. A
 *  chosen quality keeps the other qualities behind it, so a dead source still leaves something to play. */
export function rank(streams: StreamCandidate[], choice: Choice, screen: Tier, last?: LastUsed | null): StreamCandidate[] {
  const best = TIERS.indexOf(choice === "auto" ? screen : choice);
  const distance = (tier: Tier | null) => {
    if (tier === null) return choice === "auto" ? 1.5 : 5;
    const d = TIERS.indexOf(tier) - best;
    return d >= 0 ? d : 3.5 - d;
  };
  return streams
    .filter((s) => s.kind === "direct" || s.kind === "torrent")
    .map((s, at) => {
      const r = release(s);
      const mine = last?.candidateId === s.candidateId;
      return {
        s,
        key: [r.poor ? 1 : 0, choice === "auto" && mine && last?.exact ? 0 : 1, distance(r.tier), mine ? 0 : 1, -health(r), -Math.min(r.seeders ?? 0, 500), at],
      };
    })
    .sort((a, b) => {
      const i = a.key.findIndex((v, n) => v !== b.key[n]);
      return i < 0 ? 0 : a.key[i] - b.key[i];
    })
    .map((x) => x.s);
}

/** The qualities that have a source that can start, each with its best source's facts. */
export function tiersOf(streams: StreamCandidate[], screen: Tier): { tier: Tier; facts: string }[] {
  return TIERS.flatMap((tier) => {
    const top = rank(streams.filter((s) => release(s).tier === tier), tier, screen)[0];
    if (!top || release(top).poor) return [];
    const r = release(top);
    return [{ tier, facts: [r.picture, r.sound].filter(Boolean).join(" · ") || (tier === "saver" ? "Uses the least data" : tier === "720" ? "Light on your connection" : "Standard picture") }];
  });
}

/** "4K Dolby Vision", or nothing when the add-on does not say. */
export function pictureName(c: StreamCandidate): string {
  const r = release(c);
  return [r.tier ? (r.tier === "saver" ? "SD" : TIER_NAME[r.tier]) : "", r.picture].filter(Boolean).join(" ");
}
