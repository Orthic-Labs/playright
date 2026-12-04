// Native playback: the video rectangle (Windows embeds mpv there; macOS plays in mpv's own window)
// and the transport controls, laid out outside the video so they are never under the native surface.
import { useCallback, useEffect, useRef, useState } from "react";
import { formatTime, player, type PlayerView, type Rect } from "../lib/api";
import { Button, Notice, useRectReporter } from "../components/ui";

export default function Player(props: { view: PlayerView; onClose: () => void }) {
  const { view } = props;
  const st = view.state;
  const ref = useRef<HTMLDivElement>(null);
  const report = useCallback((r: Rect) => void player.setRect(r).catch(() => {}), []);
  useRectReporter(ref, report, !view.separateWindow);
  const [scrub, setScrub] = useState<number | null>(null);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.tagName === "INPUT") return;
      if (e.key === " ") {
        e.preventDefault();
        void player.control({ action: "toggle-pause" });
      } else if (e.key === "ArrowRight") void player.control({ action: "seek-relative", value: 10 });
      else if (e.key === "ArrowLeft") void player.control({ action: "seek-relative", value: -10 });
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  if (!view.active || !st) {
    return (
      <div className="pr-page">
        <p className="pr-muted">Nothing is playing.</p>
        <Button onClick={props.onClose}>Back</Button>
      </div>
    );
  }

  const paused = st.status === "paused";
  return (
    <div className="pr-player" data-testid="player">
      <div ref={ref} className="pr-video">
        {view.separateWindow && <p className="pr-muted">Playing in the player window.</p>}
        {st.status === "loading" && <p className="pr-muted">Loading…</p>}
      </div>
      <div className="pr-transport">
        <div className="pr-transport-row">
          <Button kind="primary" onClick={() => player.control({ action: "toggle-pause" })} testId="play-pause">
            {paused ? "Play" : "Pause"}
          </Button>
          <Button onClick={() => player.control({ action: "seek-relative", value: -10 })}>−10 s</Button>
          <Button onClick={() => player.control({ action: "seek-relative", value: 30 })}>+30 s</Button>
          <span className="pr-time">
            {formatTime(scrub ?? st.position)} / {formatTime(st.duration)}
          </span>
          <input
            className="pr-seek"
            type="range"
            min={0}
            max={Math.max(1, st.duration)}
            step={1}
            value={scrub ?? st.position}
            onChange={(e) => setScrub(Number(e.target.value))}
            onPointerUp={() => {
              if (scrub !== null) void player.control({ action: "seek-absolute", value: scrub });
              setScrub(null);
            }}
            onKeyUp={() => {
              if (scrub !== null) void player.control({ action: "seek-absolute", value: scrub });
              setScrub(null);
            }}
            aria-label="Position"
          />
          <Button kind="danger" onClick={() => { void player.stop(); props.onClose(); }} testId="stop">
            Stop
          </Button>
        </div>
        <div className="pr-transport-row pr-small">
          <strong className="pr-now">{view.media?.name}</strong>
          <label>
            Volume{" "}
            <input type="range" min={0} max={130} value={st.volume} onChange={(e) => player.control({ action: "volume", value: Number(e.target.value) })} />
          </label>
          <label>
            Speed{" "}
            <select value={st.speed} onChange={(e) => player.control({ action: "speed", value: Number(e.target.value) })}>
              {[0.5, 0.75, 1, 1.25, 1.5, 2].map((s) => (
                <option key={s} value={s}>
                  {s}×
                </option>
              ))}
            </select>
          </label>
          {st.audioTracks.length > 1 && (
            <label>
              Audio{" "}
              <select value={st.audioTracks.find((t) => t.selected)?.id ?? ""} onChange={(e) => player.control({ action: "audio-track", value: Number(e.target.value) })}>
                {st.audioTracks.map((t) => (
                  <option key={t.id} value={t.id}>
                    {[t.lang, t.title, t.codec].filter(Boolean).join(" · ") || `Track ${t.id}`}
                  </option>
                ))}
              </select>
            </label>
          )}
          <label>
            Subtitles{" "}
            <select
              value={st.subtitleTracks.find((t) => t.selected)?.id ?? "off"}
              onChange={(e) => player.control({ action: "subtitle-track", value: e.target.value === "off" ? null : Number(e.target.value) })}
            >
              <option value="off">Off</option>
              {st.subtitleTracks.map((t) => (
                <option key={t.id} value={t.id}>
                  {[t.lang, t.title].filter(Boolean).join(" · ") || `Track ${t.id}`}
                </option>
              ))}
            </select>
          </label>
          {st.hwdecCurrent && <span className="pr-muted">hwdec: {st.hwdecCurrent}</span>}
          {view.peerToPeer && <span className="pr-badge">P2P</span>}
        </div>
        {st.error && <Notice kind="error">{st.error}</Notice>}
      </div>
    </div>
  );
}
