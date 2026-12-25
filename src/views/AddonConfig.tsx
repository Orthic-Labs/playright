// An add-on's own configuration page. It is a native view the shell places over this element, like a service page; this
// page keeps its rectangle reported. What the page offers to install is asked about first: the page may be anyone's.
import { useCallback, useEffect, useRef, useState } from "react";
import { addonConfig, api, errorText, on, type Addon, type Rect } from "../lib/api";
import { Button, Notice, useRectReporter } from "../components/ui";

export default function AddonConfig(props: { address: string; installed?: Addon; onDone: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const opened = useRef<Promise<void> | null>(null);
  const [error, setError] = useState("");
  const [offer, setOffer] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { address, installed, onDone } = props;

  const report = useCallback(
    (r: Rect) => {
      if (opened.current) void opened.current.then(() => addonConfig.place(r)).catch(() => {});
      else {
        opened.current = addonConfig.open(address, r);
        opened.current.catch((e) => setError(errorText(e)));
      }
    },
    [address],
  );
  useRectReporter(ref, report);

  // The page closes after it has opened, so leaving quickly never leaves it on screen.
  useEffect(() => () => void opened.current?.catch(() => {}).then(() => addonConfig.close()).catch(() => {}), []);

  useEffect(
    () =>
      on<{ transportUrl: string }>("addon-configured", ({ transportUrl }) => {
        // The page is drawn above this one, so it goes before the question can be seen.
        void addonConfig.close().then(() => setOffer(transportUrl)).catch((e) => setError(errorText(e)));
      }),
    [],
  );

  const install = async (transportUrl: string) => {
    setBusy(true);
    try {
      const { id } = await api.installAddon(transportUrl);
      // New settings are a new address; the one they replace goes.
      if (installed && installed.id === id && installed.transportUrl !== transportUrl) await api.removeAddon(installed.transportUrl);
      onDone();
    } catch (e) {
      setError(errorText(e));
    }
  };

  return (
    <div ref={ref} className="pr-service-area" data-testid="addon-config">
      <div className="pr-service-behind">
        {error ? (
          <>
            <Notice kind="error">{error}</Notice>
            <Button onClick={onDone}>Back to Add-ons</Button>
          </>
        ) : offer ? (
          <div role="alertdialog" className="pr-offer" aria-labelledby="addon-offer" data-testid="addon-offer">
            <h2 id="addon-offer">{installed ? `Save these settings for ${installed.name}?` : "Install this add-on?"}</h2>
            <p>It comes from <b>{new URL(offer).host}</b>. Install it only if you pressed Install on that page.</p>
            <div className="pr-actions">
              <Button kind="primary" disabled={busy} onClick={() => void install(offer)} testId="addon-offer-install">{busy ? "Installing…" : "Install"}</Button>
              <Button autoFocus disabled={busy} onClick={onDone} testId="addon-offer-refuse">Not now</Button>
            </div>
          </div>
        ) : (
          <b>Opening the add-on's settings…</b>
        )}
      </div>
    </div>
  );
}
