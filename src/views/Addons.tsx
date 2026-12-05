// Add-ons: what is installed, install by manifest URL, remove. The app ships Cinemeta only; what
// you install and stream is your responsibility under your local law.
import { useEffect, useState } from "react";
import { api, errorText, type Addon } from "../lib/api";
import { Button, Notice } from "../components/ui";

export default function Addons() {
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
      await api.installAddon(url.trim());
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
          placeholder="https://…/manifest.json"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          data-testid="addon-url"
        />
        <Button kind="primary" disabled={busy || !url.trim().startsWith("https://")} onClick={install} testId="addon-install">
          Install
        </Button>
      </div>
      <p className="pr-muted pr-small">Add-ons are fetched over HTTPS only. Local-network add-ons are refused.</p>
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
