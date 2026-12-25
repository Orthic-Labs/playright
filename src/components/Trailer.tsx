// A trailer through YouTube's own embed, muted until asked. It shows only once YouTube says it is playing, so a video that
// is blocked or gone leaves the artwork as it was.
import { useEffect, useRef, useState } from "react";
import { usePref } from "../lib/services";
import { SoundIcon } from "./icons";

const HOST = "https://www.youtube-nocookie.com";
const GIVE_UP_MS = 8000;
const HELLO_MS = 250;
export const animationsOff = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

export function useTrailersOn(): boolean {
  const off = usePref("trailers.off");
  const [still] = useState(animationsOff);
  return !off && !still;
}

export function Trailer({ id, name }: { id: string; name: string }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const [state, setState] = useState<"asked" | "playing" | "over">("asked");
  const [muted, setMuted] = useState(true);

  const tell = (func: string) => frame.current?.contentWindow?.postMessage(JSON.stringify({ event: "command", func, args: [] }), HOST);

  useEffect(() => {
    // YouTube answers only once its player is up, so the hello is repeated until it does.
    const hello = window.setInterval(() => frame.current?.contentWindow?.postMessage(JSON.stringify({ event: "listening", id: 1, channel: "widget" }), HOST), HELLO_MS);
    const heard = (e: MessageEvent) => {
      if (e.origin !== HOST || e.source !== frame.current?.contentWindow || typeof e.data !== "string") return;
      window.clearInterval(hello);
      let said: { event?: string; info?: { playerState?: number; currentTime?: number } | number | null };
      try {
        said = JSON.parse(e.data);
      } catch {
        return;
      }
      if (said.event === "onError") setState("over");
      const now = typeof said.info === "number" && said.event === "onStateChange" ? said.info : typeof said.info === "object" ? said.info?.playerState : undefined;
      if (now === 1 || (typeof said.info === "object" && (said.info?.currentTime ?? 0) > 0)) setState("playing");
      if (now === 0) setState("over");
    };
    window.addEventListener("message", heard);
    const t = window.setTimeout(() => setState((s) => (s === "asked" ? "over" : s)), GIVE_UP_MS);
    return () => {
      window.removeEventListener("message", heard);
      window.clearInterval(hello);
      window.clearTimeout(t);
    };
  }, []);

  if (state === "over") return null;
  return (
    <div className={`pr-trailer${state === "playing" ? " pr-trailer-on" : ""}`}>
      <iframe
        ref={frame}
        title={`Trailer of ${name}`}
        tabIndex={-1}
        src={`${HOST}/embed/${id}?autoplay=1&mute=1&controls=0&playsinline=1&rel=0&iv_load_policy=3&disablekb=1&enablejsapi=1&origin=${encodeURIComponent(window.location.origin)}`}
        allow="autoplay; encrypted-media"
        referrerPolicy="strict-origin-when-cross-origin"
      />
      {state === "playing" && (
        <div className="pr-trailer-bar">
          <span>{muted ? "Trailer · muted" : "Trailer"}</span>
          <button
            type="button"
            className="pr-round"
            aria-label={muted ? "Turn trailer sound on" : "Turn trailer sound off"}
            onClick={(e) => {
              e.stopPropagation();
              tell(muted ? "unMute" : "mute");
              setMuted(!muted);
            }}
          >
            <SoundIcon off={muted} />
          </button>
        </div>
      )}
    </div>
  );
}
