// Native playback. The picture is a native surface (Windows embeds mpv in it; macOS plays in mpv's own window), and nothing
// can be drawn over it, so the title sits above the picture, the controls under it, and the panels beside it. While
// playing, all of it hides after 3 seconds without input and the picture fills the page; any input brings it back.
// For an episode the next one (stremio-core's rule, through the engine) is offered near the end and starts by itself after
// a short countdown unless cancelled.
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { api, formatTime, player, type MediaRef, type NextVideo, type PlayerView, type Rect, type Track } from "../lib/api";
import { changeQuality, screenNow, usePlayback } from "../lib/playback";
import { setPref } from "../lib/prefs";
import { pictureName, TIER_NAME, tiersOf, type Choice } from "../lib/quality";
import { chapterAt } from "../lib/titles";
import { art, Notice, useRectReporter } from "../components/ui";
import { BackIcon, FullIcon, MiniIcon, PauseIcon, PlayIcon, SoundIcon } from "../components/icons";

const IDLE_MS = 3000;
/** Seconds between the end of an episode and the next one starting by itself. */
const NEXT_COUNTDOWN = 10;
/** Without credits marked in the file, the next episode is offered this long before the end. */
const NEAR_END = 45;
const SETTLE_MS = 700;
/** Shorter waits are not worth a word. */
const WAIT_MS = 1000;
type Panel = "audio" | "subtitles" | "speed" | "quality";

const LANGUAGES = new Intl.DisplayNames(["en"], { type: "language" });
const trackName = (t: Track): string => {
  let lang = t.lang ?? "";
  try {
    lang = lang && lang !== "und" ? LANGUAGES.of(lang) ?? lang : "";
  } catch {
    // An unknown code is shown as the file wrote it.
  }
  return [lang, t.title].filter(Boolean).join(" · ") || `Track ${t.id}`;
};

export default function Player(props: {
  view: PlayerView;
  mini: boolean;
  onMini: () => void;
  onBack: () => void;
  onNext: (media: MediaRef, next: NextVideo) => void;
}) {
  const { view } = props;
  const st = view.state;
  const { session, switching, error } = usePlayback();
  const ref = useRef<HTMLDivElement>(null);
  const report = useCallback((r: Rect) => void player.setRect(r).catch(() => {}), []);
  useRectReporter(ref, report, !view.separateWindow);
  const [scrub, setScrub] = useState<number | null>(null);
  const [panel, setPanel] = useState<Panel | null>(null);
  const [idle, setIdle] = useState(false);
  const [full, setFull] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  const loud = useRef(100);
  const paused = st?.status !== "playing";
  const media = view.media;
  const [next, setNext] = useState<NextVideo | null>(null);
  const [dismissed, setDismissed] = useState(false);
  const [countdown, setCountdown] = useState<number | null>(null);

  useEffect(() => {
    setNext(null);
    setDismissed(false);
    if (!media?.mediaId || !media.videoId) return;
    let live = true;
    api
      .next(media.type ?? "series", media.mediaId, media.videoId)
      .then((n) => live && setNext(n))
      .catch(() => live && setNext(null));
    return () => {
      live = false;
    };
  }, [media?.mediaId, media?.videoId, media?.type]);

  // One advance per episode: the countdown, a key and a click can all ask for it in the same moment.
  const advanced = useRef(false);
  useEffect(() => {
    advanced.current = false;
  }, [next]);
  const playNext = useCallback(() => {
    if (!media || !next || advanced.current) return;
    advanced.current = true;
    props.onNext(media, next);
  }, [media, next, props]);

  // The episode ended: count down, then start the next one. Any status other than ended cancels the count.
  const ended = st?.status === "ended";
  useEffect(() => {
    if (!ended || !next || dismissed) {
      setCountdown(null);
      return;
    }
    setCountdown(NEXT_COUNTDOWN);
    const tick = window.setInterval(() => setCountdown((c) => (c === null ? null : c - 1)), 1000);
    return () => window.clearInterval(tick);
  }, [ended, next, dismissed]);
  useEffect(() => {
    if (countdown !== null && countdown <= 0) playNext();
  }, [countdown, playNext]);

  const fullScreen = useCallback((on: boolean) => {
    setFull(on);
    void player.fullScreen(on).catch(() => setFull(!on));
  }, []);
  useEffect(() => {
    if (!full) return;
    document.documentElement.classList.add("pr-full");
    return () => {
      document.documentElement.classList.remove("pr-full");
      void player.fullScreen(false).catch(() => {});
    };
  }, [full]);

  const stuck = switching || st?.status === "loading" || !!st?.buffering;
  useEffect(() => {
    if (!stuck) {
      setWaiting(false);
      return;
    }
    const t = window.setTimeout(() => setWaiting(true), WAIT_MS);
    return () => window.clearTimeout(t);
  }, [stuck]);

  const stays = paused || panel !== null || waiting;
  const wake = useCallback(() => {
    setIdle(false);
    window.clearTimeout(timer.current);
    if (!stays) timer.current = window.setTimeout(() => setIdle(true), IDLE_MS);
  }, [stays]);
  useEffect(() => {
    wake();
    const events = ["pointermove", "pointerdown", "keydown", "wheel"] as const;
    events.forEach((e) => window.addEventListener(e, wake));
    return () => {
      events.forEach((e) => window.removeEventListener(e, wake));
      window.clearTimeout(timer.current);
    };
  }, [wake]);

  // What lands on the picture reaches the player, not this page, and comes back with its state.
  const heard = useRef(st?.inputCount ?? 0);
  const turned = useRef(0);
  useEffect(() => {
    turned.current = Date.now();
  }, [idle]);
  useEffect(() => {
    if (!st || st.inputCount === heard.current) return;
    heard.current = st.inputCount;
    if (st.input !== "PointerMove") window.dispatchEvent(new KeyboardEvent("keydown", { key: st.input }));
    // The picture moves under a still pointer when the controls come or go.
    else if (Date.now() - turned.current > SETTLE_MS) wake();
  }, [st, wake]);

  const part = st ? chapterAt(st.chapters, st.position, st.duration) : null;
  const skipIntro = part?.kind === "intro" ? () => void player.control({ action: "seek-absolute", value: part.end }) : null;
  const mute = () => {
    if (!st) return;
    if (st.volume > 0) loud.current = st.volume;
    void player.control({ action: "volume", value: st.volume > 0 ? 0 : loud.current });
  };

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const at = e.target as HTMLElement | null;
      if (e.ctrlKey || e.metaKey || e.altKey || !st) return;
      const slider = at?.tagName === "INPUT" && (e.key.startsWith("Arrow") || e.key === "Home" || e.key === "End");
      // A focused button answers Space itself.
      if (slider || (e.key === " " && at?.tagName === "BUTTON")) return;
      const run: Record<string, (() => void) | null> = {
        " ": () => void player.control({ action: "toggle-pause" }),
        k: () => void player.control({ action: "toggle-pause" }),
        arrowright: () => void player.control({ action: "seek-relative", value: 30 }),
        arrowleft: () => void player.control({ action: "seek-relative", value: -10 }),
        arrowup: () => void player.control({ action: "volume", value: Math.min(100, st.volume + 5) }),
        arrowdown: () => void player.control({ action: "volume", value: Math.max(0, st.volume - 5) }),
        m: mute,
        f: () => fullScreen(!full),
        escape: () => (panel ? setPanel(null) : full && fullScreen(false)),
        n: playNext,
        mediatracknext: playNext,
        s: skipIntro,
      };
      const action = run[e.key.toLowerCase()];
      if (!action) return;
      e.preventDefault();
      action();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });

  if (!st) {
    return (
      <div className="pr-page pr-empty">
        {error && <Notice kind="error">{error}</Notice>}
        <p role="status">{switching ? "Trying another source…" : "Nothing is playing."}</p>
        {!switching && <button type="button" className="pr-btn" onClick={props.onBack}>Back</button>}
      </div>
    );
  }

  const position = scrub ?? st.position;
  const commit = () => {
    if (scrub !== null) void player.control({ action: "seek-absolute", value: scrub });
    setScrub(null);
  };
  const audio = st.audioTracks.find((t) => t.selected);
  const sub = st.subtitleTracks.find((t) => t.selected);
  const source = session?.order[session.at];
  const picture = source ? pictureName(source) : "";
  const tiers = session ? tiersOf(session.streams, screenNow()) : [];
  const offerNext = next && !dismissed && (ended || part?.kind === "credits" || (st.duration > 600 && st.duration - st.position < NEAR_END));
  const toggle = (p: Panel) => setPanel(panel === p ? null : p);
  const opener = (p: Panel, text: string, label: string, extra = "") => (
    <button type="button" className={`pr-dock-btn${panel === p ? " pr-dock-on" : ""}${extra}`} aria-label={label} aria-expanded={panel === p} onClick={() => toggle(p)} data-testid={`open-${p}`}>
      {text}
    </button>
  );
  const option = (key: string, on: boolean, name: ReactNode, note: string, pick: () => void) => (
    <button key={key} type="button" className={`pr-option${on ? " pr-option-on" : ""}`} aria-pressed={on} onClick={pick}>
      <span aria-hidden="true">{on ? "✓" : ""}</span>
      <b>{name}</b>
      <small>{note}</small>
    </button>
  );
  const chooseQuality = (c: Choice) => {
    setPanel(null);
    void setPref("playback.quality", c);
    void changeQuality(c).catch(() => {});
  };

  return (
    <div className={`pr-player${idle ? " pr-player-idle" : ""}`} data-testid="player">
      {!idle && !props.mini && (
        <header className="pr-player-top">
          <button type="button" className="pr-round" aria-label={`Back to ${media?.name ?? "the title"}`} onClick={props.onBack} data-testid="player-back"><BackIcon /></button>
          <div className="pr-now">
            <span className="pr-serif">{media?.name}</span>
            {media?.episode && <span className="pr-muted">{media.episode}</span>}
          </div>
          <button type="button" className="pr-round" aria-label="Mini player, always on top" onClick={props.onMini}><MiniIcon /></button>
        </header>
      )}
      <div className="pr-stage">
        <div
          ref={ref}
          className="pr-video"
          style={view.separateWindow ? { backgroundImage: art(media?.poster) } : undefined}
        >
          {view.separateWindow && <p className="pr-video-note">Playing in the player window. The controls below work as a remote.</p>}
        </div>
        {panel && !idle && (
          <aside className="pr-panel" aria-label={panel}>
            <h2 className="pr-label">{panel.toUpperCase()}</h2>
            {panel === "audio" && st.audioTracks.map((t) => option(`a${t.id}`, t.selected, trackName(t), t.codec ?? "", () => void player.control({ action: "audio-track", value: t.id })))}
            {panel === "subtitles" && option("off", !sub, "Off", "", () => void player.control({ action: "subtitle-track", value: null }))}
            {panel === "subtitles" && st.subtitleTracks.map((t) => option(`s${t.id}`, t.selected, trackName(t), "", () => void player.control({ action: "subtitle-track", value: t.id })))}
            {panel === "speed" && [0.75, 1, 1.25, 1.5, 2].map((s) => option(`x${s}`, st.speed === s, s === 1 ? "Normal" : `${s}×`, "", () => void player.control({ action: "speed", value: s })))}
            {panel === "quality" && session && (
              <>
                {option("auto", session.choice === "auto", "Auto", session.choice === "auto" && picture ? `${picture} now` : "Best for this screen", () => chooseQuality("auto"))}
                {tiers.map((t) => option(t.tier, session.choice === t.tier, TIER_NAME[t.tier], t.facts, () => chooseQuality(t.tier)))}
                <p className="pr-muted">Changing quality keeps your place. The source is chosen for you.{view.peerToPeer ? " This one is peer-to-peer." : ""}</p>
              </>
            )}
          </aside>
        )}
      </div>

      {(!idle || offerNext) && (
        <div className="pr-dock">
          {(skipIntro || offerNext || waiting) && (
            <div className="pr-dock-offers">
              {waiting && <span className="pr-muted" role="status">{switching ? "Trying another source…" : "Loading…"}</span>}
              {skipIntro && <button type="button" className="pr-btn pr-btn-ring" onClick={skipIntro} data-testid="skip-intro">Skip intro</button>}
              <span className="pr-grow" />
              {offerNext && next && (
                <span className="pr-next" data-testid="next-episode">
                  <button type="button" className="pr-next-card" onClick={playNext}>
                    <span className="pr-next-art" style={{ backgroundImage: art(next.thumbnail) }} aria-hidden="true" />
                    <span className="pr-next-text">
                      <span>{countdown !== null ? `Next in ${Math.max(0, countdown)} s` : "Next"}{next.season != null && next.episode != null ? ` · S${next.season} E${next.episode}` : ""}</span>
                      <b>{next.title}</b>
                    </span>
                  </button>
                  <button type="button" className="pr-link" onClick={() => setDismissed(true)}>Not now</button>
                </span>
              )}
            </div>
          )}
          {!idle && (
            <>
              <input
                className="pr-seek"
                type="range"
                min={0}
                max={Math.max(1, st.duration)}
                step={1}
                value={position}
                style={{ "--at": `${(position / Math.max(1, st.duration)) * 100}%` } as React.CSSProperties}
                onChange={(e) => setScrub(Number(e.target.value))}
                onPointerUp={commit}
                onKeyUp={commit}
                aria-label="Position"
                aria-valuetext={`${formatTime(position)} of ${formatTime(st.duration)}`}
              />
              <div className="pr-dock-row">
                <button type="button" className="pr-play" aria-label={paused ? "Play" : "Pause"} onClick={() => void player.control({ action: "toggle-pause" })} data-testid="play-pause">
                  {paused ? <PlayIcon size={20} /> : <PauseIcon />}
                </button>
                <button type="button" className="pr-dock-btn" aria-label="Back 10 seconds" onClick={() => void player.control({ action: "seek-relative", value: -10 })}>−10</button>
                <button type="button" className="pr-dock-btn" aria-label="Forward 30 seconds" onClick={() => void player.control({ action: "seek-relative", value: 30 })}>+30</button>
                <button type="button" className="pr-round pr-round-bare" aria-label={st.volume > 0 ? "Mute" : "Turn sound on"} onClick={mute}><SoundIcon off={st.volume === 0} /></button>
                <input className="pr-volume" type="range" min={0} max={100} value={Math.min(100, st.volume)} aria-label="Volume" style={{ "--at": `${Math.min(100, st.volume)}%` } as React.CSSProperties} onChange={(e) => void player.control({ action: "volume", value: Number(e.target.value) })} />
                <span className="pr-time">{formatTime(position)} / {formatTime(st.duration)}</span>
                <span className="pr-grow" />
                {!props.mini && (
                  <>
                    {st.audioTracks.length > 0 && opener("audio", audio ? trackName(audio) : "Audio", "Audio")}
                    {opener("subtitles", sub ? `Subtitles: ${trackName(sub)}` : "Subtitles: off", "Subtitles")}
                    {opener("speed", `${st.speed}×`, "Speed")}
                    {session && opener("quality", [TIER_NAME[session.choice], session.choice === "auto" ? picture.split(" ")[0] : ""].filter(Boolean).join(" · "), `Quality, ${TIER_NAME[session.choice]}${picture ? `, now ${picture}` : ""}`, " pr-dock-quality")}
                  </>
                )}
                <button type="button" className="pr-round pr-round-bare" aria-label={full ? "Leave full screen" : "Full screen"} onClick={() => fullScreen(!full)}><FullIcon /></button>
              </div>
            </>
          )}
          {st.error && !switching && <Notice kind="error">{st.error}</Notice>}
        </div>
      )}
    </div>
  );
}
