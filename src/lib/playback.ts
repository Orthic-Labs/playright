// What is playing and what stands behind it. The ranked sources of a title are kept while it plays: when the one playing
// fails or stalls, the next one takes over at the same second, and a change of quality keeps the place the same way.
import { useSyncExternalStore } from "react";
import { api, errorText, MPV_MISSING, P2P_CONSENT_REQUIRED, player, type LastUsed, type MediaRef, type NextVideo, type PlayerView, type StreamCandidate } from "./api";
import { rank, screenTier, type Choice } from "./quality";
import { watch } from "./sourceWatch";
import { episodeCode } from "./titles";

/** Sources tried in one go, and takeovers in one sitting, before the person is asked. */
const TRIES = 4;
/** Silence before a source counts as stalled. A torrent finds its peers first. */
const STALL_MS = { direct: 25_000, torrent: 60_000 };

export interface Session {
  media: MediaRef;
  streams: StreamCandidate[];
  last: LastUsed | null;
  order: StreamCandidate[];
  at: number;
  choice: Choice;
}

interface Now {
  session: Session | null;
  /** Another source is being opened. */
  switching: boolean;
  /** Why playback ended, when it was not the person's choice. */
  error: string;
}

let now: Now = { session: null, switching: false, error: "" };
let position = 0;
let failed = false;
let takeovers = 0;
let stall: number | undefined;
const listeners = new Set<() => void>();

function set(next: Partial<Now>) {
  now = { ...now, ...next };
  for (const l of listeners) l();
}

export const usePlayback = (): Now =>
  useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => now,
  );

export const screenNow = () => screenTier(Math.min(window.screen.height, window.screen.width) * window.devicePixelRatio);

const quiet = () => {
  window.clearTimeout(stall);
  stall = undefined;
};

/** A refusal the person has to settle; the next source would meet it too. */
const isFinal = (text: string) => text.includes(P2P_CONSENT_REQUIRED) || text.includes(MPV_MISSING);

async function open(session: Session, from: number, at: number | null): Promise<"native" | "external"> {
  quiet();
  failed = false;
  set({ session, switching: true, error: "" });
  let reason: unknown = new Error("No source for this title can start.");
  try {
    for (let i = from; i < Math.min(session.order.length, from + TRIES); i++) {
      try {
        const { opened } = await player.play(session.order[i].candidateId, session.media, at);
        if (now.session !== session) return opened; // Stopped, or another title was started meanwhile.
        set({ session: opened === "native" ? { ...session, at: i } : null });
        // It died before this call returned, and its states have already gone by: the next one, once this is done.
        if (opened === "native" && failed) window.setTimeout(() => void takeOver(), 0);
        return opened;
      } catch (e) {
        reason = e;
        if (isFinal(errorText(e))) break;
      }
    }
    set({ session: null });
    throw reason;
  } finally {
    set({ switching: false });
  }
}

/** Play a title at `resume` seconds. `first` is a source the person picked; the ranked ones stand behind it. */
export function play(input: { media: MediaRef; streams: StreamCandidate[]; last: LastUsed | null; choice: Choice; resume: number | null; first?: StreamCandidate }): Promise<"native" | "external"> {
  const { media, streams, last, choice, resume, first } = input;
  const ranked = rank(streams, choice, screenNow(), last);
  const order = first ? [first, ...(first.kind === "external" ? [] : ranked.filter((s) => s !== first))] : ranked;
  position = resume ?? 0;
  takeovers = 0;
  return open({ media, streams, last, order, at: 0, choice }, 0, resume);
}

/** The next episode, in the player as it is: the quality and the release carry over. */
export async function playNext(media: MediaRef, next: NextVideo, choice: Choice): Promise<void> {
  if (!media.mediaId) return;
  set({ switching: true });
  try {
    const { streams, lastUsed } = await api.streams(media.type ?? "series", next.id, media.mediaId);
    const resume = await api.resume(media.mediaId, next.id).catch(() => null);
    const episode = [episodeCode(next), next.title].filter(Boolean).join(" · ");
    await play({ media: { ...media, videoId: next.id, episode }, streams, last: lastUsed ?? null, choice, resume });
  } finally {
    set({ switching: false });
  }
}

/** Another quality of what is playing, from the same second. */
export async function changeQuality(choice: Choice): Promise<void> {
  const s = now.session;
  if (!s) return;
  const current = s.order[s.at];
  const order = rank(s.streams, choice, screenNow(), s.last);
  if (order[0] === current || order.length === 0) {
    set({ session: { ...s, choice } });
    return;
  }
  await open({ ...s, order, at: 0, choice }, 0, position);
}

async function takeOver(): Promise<void> {
  const s = now.session;
  if (!s || now.switching) return;
  if (s.at + 1 >= s.order.length || takeovers >= TRIES) {
    quiet();
    set({ session: null, error: "This source stopped and no other one could take over. Your place is saved." });
    return;
  }
  takeovers += 1;
  try {
    await open(s, s.at + 1, position);
  } catch (e) {
    const text = errorText(e);
    set({ error: text.includes(P2P_CONSENT_REQUIRED) ? "This source stopped. The others are peer-to-peer; open the title to allow them." : "This source stopped and no other one could take over. Your place is saved." });
  }
}

/** Every state the player reports passes here. */
export function follow(view: PlayerView): void {
  const s = now.session;
  if (!s) return;
  const seen = watch(failed, now.switching, view);
  failed = seen.failed;
  if (seen.move === "wait") return;
  if (seen.move === "takeOver") return void takeOver();
  if (seen.move === "close") {
    quiet();
    set({ session: null });
    return;
  }
  if (view.state && view.state.position > 0) position = view.state.position;
  if (seen.move === "healthy") quiet();
  else if (stall === undefined) stall = window.setTimeout(() => void takeOver(), STALL_MS[s.order[s.at].kind === "torrent" ? "torrent" : "direct"]);
}

export async function stop(): Promise<void> {
  quiet();
  set({ session: null, error: "" });
  await player.stop();
}

export const clearPlaybackError = () => set({ error: "" });
