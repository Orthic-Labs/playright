// Add-ons: what is installed, install by address, configure on the add-on's own page, remove. The app ships Cinemeta only; what
// you install and stream is your responsibility under your local law.
import { useEffect, useState } from "react";
import { api, errorText, type Addon } from "../lib/api";
import { Button, Notice } from "../components/ui";

/** What a person may paste, as the add-on's address without its last part: a bare host, a link with or without
 * manifest.json or configure, or a stremio:// link. */
function baseOf(typed: string): string {
  const t = typed.trim().replace(/^stremio:\/\//i, "https://");
  const url = /^[a-z][a-z0-9+.-]*:\/\//i.test(t) ? t : `https://${t}`;
  return url.replace(/\/(manifest\.json|configure)?\/?$/i, "");
}

export default function Addons(props: { onConfigure: (address: string, installed?: Addon) => void }) {
  const [addons, setAddons] = useState<Addon[]>([]);
  const [url, setUrl] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const load = () => api.addons().then(setAddons).catch((e) => setError(errorText(e)));
  useEffect(() => {
    void load();
  }, []);

  const install = async () => {
    setBusy(true);
    setError("");
    try {
      await api.installAddon(`${baseOf(url)}/manifest.json`);
      setUrl("");
      await load();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="pr-page" data-testid="addons">
      <h1>Add-ons</h1>
      <div className="pr-inline-form">
        <input
          className="pr-input"
          placeholder="Add-on address"
          aria-label="Add-on address"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          data-testid="addon-url"
        />
        <Button kind="primary" disabled={busy || !url.trim()} onClick={install} testId="addon-install">
          Install
        </Button>
        <Button disabled={busy || !url.trim()} onClick={() => props.onConfigure(baseOf(url))} testId="addon-configure">
          Configure
        </Button>
      </div>
      <p className="pr-muted pr-small">Configure opens the add-on's own settings page here, when it has one. Add-ons are fetched over HTTPS only. Local-network add-ons are refused.</p>
      {error && <Notice kind="error">{error}</Notice>}
      <ul className="pr-addon-list">
        {addons.map((a) => (
          <li key={a.transportUrl} className="pr-addon">
            {a.logo ? <img src={a.logo} alt="" referrerPolicy="no-referrer" /> : <span className="pr-addon-logo" />}
            <div>
              <strong>{a.name}</strong> <span className="pr-muted">{a.version}</span>
              {a.description && <p className="pr-muted pr-small">{a.description}</p>}
              <p className="pr-small">{a.types.join(", ")} · {a.catalogs.length} catalogue{a.catalogs.length === 1 ? "" : "s"}</p>
            </div>
            {a.configurable && <Button onClick={() => props.onConfigure(a.transportUrl, a)} testId="addon-settings">Configure</Button>}
            {!a.protected && (
              <Button kind="danger" onClick={async () => { await api.removeAddon(a.transportUrl); await load(); }}>
                Remove
              </Button>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}
