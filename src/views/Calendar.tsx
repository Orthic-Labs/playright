// Calendar: the episodes of the series a person follows, by day: the week behind and what is scheduled ahead.
import { useEffect, useState } from "react";
import { api, errorText, type Meta, type Video } from "../lib/api";
import { DAY, dateText, dayText, episodeCode, isOut } from "../lib/titles";
import { followed, mine } from "../lib/shelf";
import { Notice } from "../components/ui";
import type { Open } from "./Home";

interface Entry {
  meta: Meta;
  video: Video;
  at: number;
}

export default function Calendar(props: { onOpen: (o: Open) => void; onDiscover: () => void }) {
  const [now] = useState(() => Date.now());
  const [days, setDays] = useState<[string, Entry[]][] | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let live = true;
    mine()
      .then((m) => api.episodes(followed(m)))
      .then((metas) => {
        if (!live) return;
        const all = metas
          .flatMap((meta) => meta.videos.map((video) => ({ meta, video, at: Date.parse(video.released ?? "") })))
          .filter((e) => e.at > now - 7 * DAY)
          .sort((a, b) => a.at - b.at);
        const by = new Map<string, Entry[]>();
        for (const e of all) by.set(new Date(e.at).toDateString(), [...(by.get(new Date(e.at).toDateString()) ?? []), e]);
        setDays([...by]);
      })
      .catch((e) => live && setError(errorText(e)));
    return () => {
      live = false;
    };
  }, [now]);

  return (
    <div className="pr-page" data-testid="calendar">
      <h1 className="pr-title">Calendar</h1>
      {error && <Notice kind="error">The release dates could not load: {error}</Notice>}
      {!days && !error && <span className="pr-skel pr-skel-row" />}
      {days?.length === 0 && (
        <div className="pr-dashed pr-empty">
          <b>No episodes coming up</b>
          Add series to your watchlist or start one, and their episodes show up here.
          <button type="button" className="pr-btn" onClick={props.onDiscover}>Find a series</button>
        </div>
      )}
      {days?.map(([day, entries]) => (
        <section key={day} className="pr-section">
          <header className="pr-section-head">
            <h2 className="pr-day">{dayText(entries[0].at, now)}</h2>
            <span className="pr-muted">{dateText(entries[0].at)}</span>
          </header>
          <div className="pr-days">
            {entries.map(({ meta, video }) => {
              const out = isOut(video, now);
              return (
                <button key={video.id} type="button" className="pr-next-card" onClick={() => props.onOpen({ type: "series", id: meta.id, videoId: video.id })}>
                  <span className={`pr-next-art${out ? "" : " pr-art-soon"}`} style={{ backgroundImage: `url(${JSON.stringify(video.thumbnail ?? meta.poster ?? "")})` }} aria-hidden="true" />
                  <span className="pr-next-text">
                    <b>{meta.name}</b>
                    <span>{[episodeCode(video), video.title].filter(Boolean).join(" · ")}</span>
                    <span>{out ? "Out now" : "Not available yet"}</span>
                  </span>
                </button>
              );
            })}
          </div>
        </section>
      ))}
    </div>
  );
}
