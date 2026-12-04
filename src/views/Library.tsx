// The Stremio library (synced when signed in to a Stremio account) and local files.
import { useEffect, useState } from "react";
import { api, errorText, MPV_MISSING, player, type LibraryItem, type MetaPreview } from "../lib/api";
import { Button, Notice, Poster } from "../components/ui";

export default function Library(props: { onOpenMeta: (m: MetaPreview) => void; onPlaying: () => void }) {
  const [items, setItems] = useState<LibraryItem[] | null>(null);
  const [signedIn, setSignedIn] = useState<boolean | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    let live = true;
    api.account().then((a) => live && setSignedIn(a.signedIn)).catch(() => live && setSignedIn(false));
    api
      .library()
      .then((r) => live && setItems(r))
      .catch((e) => live && setError(errorText(e)));
    return () => {
      live = false;
    };
  }, []);

  const openFile = async () => {
    setError("");
    try {
      const r = await player.openFile();
      if (!r.cancelled) props.onPlaying();
    } catch (e) {
      const t = errorText(e);
      setError(t.includes(MPV_MISSING) ? "The native player (mpv) was not found. On macOS install it with Homebrew (brew install mpv)." : t);
    }
  };

  return (
    <div className="pr-page" data-testid="library">
      <div className="pr-actions">
        <Button kind="primary" onClick={openFile} testId="open-file">
          Open a local file…
        </Button>
      </div>
      {error && <Notice kind="error">{error}</Notice>}
      {signedIn === false && <Notice>Sign in to your Stremio account under Settings to see your Stremio library here.</Notice>}
      {items && items.length === 0 && signedIn && <p className="pr-muted">Your Stremio library is empty.</p>}
      <div className="pr-grid">
        {items?.map((i) => (
          <Poster
            key={i.id}
            item={{ id: i.id, type: i.type, name: i.name, poster: i.poster }}
            onOpen={props.onOpenMeta}
            sub={i.durationSec ? <progress max={i.durationSec} value={i.timeOffsetSec ?? 0} /> : undefined}
          />
        ))}
      </div>
    </div>
  );
}
