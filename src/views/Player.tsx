// Native playback. The picture is a native surface (Windows embeds mpv in it; macOS plays in mpv's own window), so
// nothing is drawn over it: the controls sit in a black dock under the picture and the tracks panel opens beside it.
// While playing, the dock and panel hide after 3 seconds without input and the picture grows; any input brings them back.
// For an episode, the dock offers the next one (stremio-core's next-video rule, through the engine); when the episode
// ends it starts by itself after a short countdown unless cancelled. N, Shift+N and the media Next key start it now.
import { useCallback, useEffect, useRef, useState } from "react";
import { mediaClock } from "@rightkit/media-ui";
import { useRectReporter } from "@rightkit/platform-ui/react";
import { api, player, type MediaRef, type NextVideo, type PlayerView, type Rect } from "../lib/api";
import { Button, Notice } from "../components/ui";

const IDLE_MS = 3000;
/** Seconds between the end of an episode and the next one starting by itself. */
const NEXT_COUNTDOWN = 10;

export default function Player(props: { view: PlayerView; onClose: () => void; onNext: (media: MediaRef, next: NextVideo) => void }) {
  const { view } = props;
  const st = view.state;
  const ref = useRef<HTMLDivElement>(null);
  const report = useCallback((r: Rect) => void player.setRect(r).catch(() => {}), []);
  useRectReporter(ref, report, !view.separateWindow);
  const [scrub, setScrub] = useState<number | null>(null);
  const [panel, setPanel] = useState(false);
  const [idle, setIdle] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  const paused = st?.status !== "playing";
  const media = view.media;
  const [next, setNext] = useState<NextVideo | null>(null);
  const [countdown, setCountdown] = useState<number | null>(null);

  useEffect(() => {
    setNext(null);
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
    if (!ended || !next) {
      setCountdown(null);
      return;
    }
    setCountdown(NEXT_COUNTDOWN);
    const tick = window.setInterval(() => setCountdown((c) => (c === null ? null : c - 1)), 1000);
    return () => window.clearInterval(tick);
  }, [ended, next]);
  useEffect(() => {
    if (countdown !== null && countdown <= 0) playNext();
  }, [countdown, playNext]);

  const wake = useCallback(() => {
    setIdle(false);
    window.clearTimeout(timer.current);
    if (!paused) timer.current = window.setTimeout(() => setIdle(true), IDLE_MS);
  }, [paused]);

  useEffect(() => {
    wake();
    const events = ["pointermove", "pointerdown", "keydown", "wheel"] as const;
    events.forEach((e) => window.addEventListener(e, wake));
    return () => {
      events.forEach((e) => window.removeEventListener(e, wake));
      window.clearTimeout(timer.current);
    };
  }, [wake]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.tagName === "INPUT" || (e.target as HTMLElement)?.tagName === "SELECT") return;
      if (e.key === " " || e.key.toLowerCase() === "k") {
        e.preventDefault();
        void player.control({ action: "toggle-pause" });
      } else if (e.key === "ArrowRight") void player.control({ action: "seek-relative", value: e.shiftKey ? 30 : 10 });
      else if (e.key === "ArrowLeft") void player.control({ action: "seek-relative", value: e.shiftKey ? -30 : -10 });
      else if (e.key === "ArrowUp" && st) void player.control({ action: "volume", value: Math.min(130, st.volume + 5) });
      else if (e.key === "ArrowDown" && st) void player.control({ action: "volume", value: Math.max(0, st.volume - 5) });
      else if (e.key.toLowerCase() === "t") setPanel((p) => !p);
      else if (e.key.toLowerCase() === "n" || e.key === "MediaTrackNext") playNext();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [st, playNext]);

  if (!view.active || !st) {
    return (
      <div className="pr-page pr-empty">
        <p>Nothing is playing.</p>
        <Button onClick={props.onClose}>Back</Button>
      </div>
    );
  }

  const position = scrub ?? st.position;
  const commit = () => {
    if (scrub !== null) void player.control({ action: "seek-absolute", value: scrub });
    setScrub(null);
  };
  const selectedSub = st.subtitleTracks.find((t) => t.selected)?.id ?? null;

  return (
    <div className={`pr-player${idle ? " pr-player-idle" : ""}`} data-testid="player">
      <div className="pr-stage">
        <div ref={ref} className="pr-video">
          {view.separateWindow && (
            <div className="pr-video-note">
              {view.media?.poster && <img src={view.media.poster} alt="" referrerPolicy="no-referrer" />}
              <p>Playing in the player window. The controls below work as a remote.</p>
            </div>
          )}
          {st.status === "loading" && <p className="pr-video-note">Loading…</p>}
        </div>
        {panel && !idle && (
          <aside className="pr-panel" aria-label="Audio, subtitles and speed">
            {st.audioTracks.length > 0 && (
              <fieldset>
                <legend>Audio</legend>
                {st.audioTracks.map((t) => (
                  <label key={t.id} className="pr-radio">
                    <input type="radio" name="audio" checked={!!t.selected} onChange={() => player.control({ action: "audio-track", value: t.id })} />
                    {[t.lang, t.title, t.codec].filter(Boolean).join(" · ") || `Track ${t.id}`}
                  </label>
                ))}
              </fieldset>
            )}
            <fieldset>
              <legend>Subtitles</legend>
              <label className="pr-radio">
                <input type="radio" name="sub" checked={selectedSub === null} onChange={() => player.control({ action: "subtitle-track", value: null })} />
                Off
              </label>
              {st.subtitleTracks.map((t) => (
                <label key={t.id} className="pr-radio">
                  <input type="radio" name="sub" checked={!!t.selected} onChange={() => player.control({ action: "subtitle-track", value: t.id })} />
                  {[t.lang, t.title].filter(Boolean).join(" · ") || `Track ${t.id}`}
                </label>
              ))}
            </fieldset>
            <fieldset>
              <legend>Speed</legend>
              {[0.75, 1, 1.25, 1.5, 2].map((s) => (
                <label key={s} className="pr-radio">
                  <input type="radio" name="speed" checked={st.speed === s} onChange={() => player.control({ action: "speed", value: s })} />
                  {s === 1 ? "Normal" : `${s}×`}
                </label>
              ))}
            </fieldset>
          </aside>
        )}
      </div>

      {!idle && (
        <div className="pr-dock">
          <input
            className="pr-seek"
            type="range"
            min={0}
            max={Math.max(1, st.duration)}
            step={1}
            value={position}
            onChange={(e) => setScrub(Number(e.target.value))}
            onPointerUp={commit}
            onKeyUp={commit}
            aria-label="Position"
            aria-valuetext={`${mediaClock(position)} of ${mediaClock(st.duration)}`}
          />
          <div className="pr-dock-row">
            <button type="button" className="pr-icon pr-icon-lg" aria-label={paused ? "Play" : "Pause"} onClick={() => player.control({ action: "toggle-pause" })} data-testid="play-pause">
              {paused ? "▶" : "❚❚"}
            </button>
            <button type="button" className="pr-icon" aria-label="Back 10 seconds" onClick={() => player.control({ action: "seek-relative", value: -10 })}>↺10</button>
            <button type="button" className="pr-icon" aria-label="Forward 30 seconds" onClick={() => player.control({ action: "seek-relative", value: 30 })}>30↻</button>
            <span className="pr-time">{mediaClock(position)} / {mediaClock(st.duration)}</span>
            <strong className="pr-now">{view.media?.name}</strong>
            {view.peerToPeer && <span className="pr-badge">P2P</span>}
            {next && (
              <span className="pr-next" data-testid="next-episode">
                <button type="button" className="pr-next-go" onClick={playNext} title={next.title}>
                  {countdown !== null ? `Next in ${Math.max(0, countdown)}s` : "Next"} ·{" "}
                  {next.season != null && next.episode != null ? `S${next.season} E${next.episode}` : next.title} ▸
                </button>
                {countdown !== null && (
                  <button type="button" className="pr-icon" aria-label="Cancel next episode" onClick={() => setNext(null)}>
                    ✕
                  </button>
                )}
              </span>
            )}
            <label className="pr-volume">
              <span aria-hidden="true">🔊</span>
              <input type="range" min={0} max={130} value={st.volume} aria-label="Volume" onChange={(e) => player.control({ action: "volume", value: Number(e.target.value) })} />
            </label>
            <button type="button" className={`pr-icon${panel ? " pr-icon-on" : ""}`} aria-label="Audio, subtitles and speed" aria-pressed={panel} onClick={() => setPanel((p) => !p)}>
              CC
            </button>
            <button type="button" className="pr-icon pr-danger" aria-label="Stop" onClick={() => { void player.stop(); props.onClose(); }} data-testid="stop">
              ■
            </button>
          </div>
          {st.error && <Notice kind="error">{st.error}</Notice>}
        </div>
      )}
    </div>
  );
}
