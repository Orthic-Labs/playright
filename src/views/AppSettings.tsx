// The app's own settings, beside RightKit's standard sections: the Stremio account, TMDB key,
// peer-to-peer consent, and the per-service sign-in reset.
import { useEffect, useState } from "react";
import { api, errorText, player, services, type ServiceInfo } from "../lib/api";
import { animationsOff } from "../components/Trailer";
import { setPref, usePref } from "../lib/services";
import { Button, Notice } from "../components/ui";

export default function AppSettings(props: { services: ServiceInfo[]; hidden: string[]; onShow: (id: string, show: boolean) => Promise<void> }) {
  const [account, setAccount] = useState<{ signedIn: boolean; email?: string; sessionOnly?: boolean } | null>(null);
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [tmdb, setTmdb] = useState<{ configured: boolean; available?: boolean } | null>(null);
  const [tmdbKey, setTmdbKey] = useState("");
  const [p2p, setP2p] = useState(false);
  const [navEnforce, setNavEnforce] = useState(true);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const trailersOff = usePref("trailers.off");
  const spoilers = usePref("spoilers.show");

  useEffect(() => {
    api.account().then(setAccount).catch(() => setAccount({ signedIn: false }));
    api.tmdbStatus().then(setTmdb).catch(() => {});
    player.consentStatus().then(setP2p).catch(() => {});
    services.navigationPolicy().then((p) => setNavEnforce(p === "enforce")).catch(() => {});
  }, []);

  const run = async (f: () => Promise<unknown>, done: string) => {
    setError("");
    setMessage("");
    try {
      await f();
      setMessage(done);
    } catch (e) {
      setError(errorText(e));
    }
  };

  return (
    <div className="pr-page pr-settings" data-testid="app-settings">
      <h1>Stream</h1>
      {message && <Notice>{message}</Notice>}
      {error && <Notice kind="error">{error}</Notice>}

      <section>
        <h2>Platforms</h2>
        <p className="pr-muted pr-small">Choose what the title bar shows. Turning one off keeps its sign-in. Stremio is Stream's own home page and always stays.</p>
        <ul className="pr-reset-list">
          {props.services.map((s) => (
            <li key={s.id}>
              <label className="pr-check">
                <input
                  type="checkbox"
                  checked={!props.hidden.includes(s.id)}
                  onChange={(e) => {
                    const show = e.target.checked;
                    void run(() => props.onShow(s.id, show), `${s.name} is ${show ? "back in" : "off"} the title bar.`);
                  }}
                  data-testid={`show-${s.id}`}
                />
                {s.name}
              </label>
            </li>
          ))}
        </ul>
      </section>

      <section>
        <h2>Watching</h2>
        <label className="pr-check">
          <input type="checkbox" checked={!trailersOff} onChange={(e) => { const off = !e.target.checked; void run(() => setPref("trailers.off", off), off ? "Trailers stay off." : "Trailers play, muted."); }} data-testid="trailers" />
          Play trailers, muted, on Home and title pages (from YouTube)
        </label>
        {!trailersOff && animationsOff() && <p className="pr-muted pr-small">Animations are turned off on this computer, so trailers stay off too.</p>}
        <label className="pr-check">
          <input type="checkbox" checked={!spoilers} onChange={(e) => { const show = !e.target.checked; void run(() => setPref("spoilers.show", show), show ? "Synopses are shown." : "Synopses are hidden until you watch the episode."); }} />
          Hide the synopsis and picture of episodes you have not watched
        </label>
      </section>

      <section>
        <h2>Stremio account</h2>
        {account?.signedIn ? (
          <div className="pr-inline-form">
            <span>Signed in as {account.email}{account.sessionOnly && ". This computer could not save the sign-in, so it ends when Stream closes."}</span>
            <Button onClick={() => run(async () => setAccount(await api.logout()), "Signed out.")}>Sign out</Button>
          </div>
        ) : (
          <div className="pr-inline-form">
            <input className="pr-input" type="email" placeholder="Email" value={email} onChange={(e) => setEmail(e.target.value)} autoComplete="username" />
            <input className="pr-input" type="password" placeholder="Password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="current-password" />
            <Button
              kind="primary"
              disabled={!email || !password}
              onClick={() =>
                run(async () => {
                  setAccount(await api.login(email, password));
                  setPassword("");
                }, "Signed in. Your library and add-ons sync from your account.")
              }
            >
              Sign in
            </Button>
          </div>
        )}
        <p className="pr-muted pr-small">The password goes to Stremio once; the app keeps only the session key in the system keychain.</p>
      </section>

      <section>
        <h2>Where to watch (TMDB)</h2>
        <p className="pr-muted pr-small">Optional. With a TMDB API key, search shows which of your services carries a title.</p>
        {tmdb?.available === false ? (
          <Notice kind="warn">The system keychain is not available, so a key cannot be stored.</Notice>
        ) : (
          <div className="pr-inline-form">
            <input className="pr-input" type="password" placeholder={tmdb?.configured ? "Key saved" : "TMDB API key"} value={tmdbKey} onChange={(e) => setTmdbKey(e.target.value)} />
            <Button kind="primary" disabled={!tmdbKey} onClick={() => run(async () => { setTmdb(await api.tmdbSet(tmdbKey)); setTmdbKey(""); }, "TMDB key saved.")}>
              Save
            </Button>
            {tmdb?.configured && <Button onClick={() => run(async () => setTmdb(await api.tmdbSet(null)), "TMDB key removed.")}>Remove</Button>}
          </div>
        )}
      </section>

      <section>
        <h2>Peer-to-peer streams</h2>
        <label className="pr-check">
          <input type="checkbox" checked={p2p} onChange={(e) => run(async () => setP2p(await player.consent(e.target.checked)), e.target.checked ? "Peer-to-peer streams allowed." : "Peer-to-peer streams turned off.")} />
          Allow torrent-backed streams. They upload to other people while playing and show them your IP address.
        </label>
      </section>

      <section>
        <h2>Service sign-ins</h2>
        <p className="pr-muted pr-small">Each service keeps its own sign-in, except YouTube, YouTube Music and SoundCloud: they share one Google profile, so you sign in once. Resetting one signs you out of all three.</p>
        <label className="pr-check">
          <input
            type="checkbox"
            checked={!navEnforce}
            onChange={(e) => {
              const logOnly = e.target.checked;
              void run(
                async () => {
                  const next = await services.setNavigationPolicy(!logOnly);
                  setNavEnforce(next === "enforce");
                },
                logOnly ? "Allow-list checks are logging only for this run." : "Strict allow-list enforcement is on.",
              );
            }}
            data-testid="nav-policy-log"
          />
          Log off-list hosts instead of blocking for this run only (for qualifying a new service; resets on restart)
        </label>
        <ul className="pr-reset-list">
          {props.services
            .filter((s) => s.backend === "embedded")
            .map((s) => (
              <li key={s.id}>
                <span>{s.name}</span>
                <Button kind="danger" onClick={() => run(() => services.resetProfile(s.id), `${s.name}: signed out and cleared.`)}>
                  Reset sign-in
                </Button>
              </li>
            ))}
        </ul>
      </section>
    </div>
  );
}
