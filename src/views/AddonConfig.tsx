// An add-on's own configuration page. It is a native view the shell places over this element, like a service page; this
// page keeps its rectangle reported and installs what the page's Install button offers.
import { useCallback, useEffect, useRef, useState } from "react";
import { addonConfig, api, errorText, on, type Addon, type Rect } from "../lib/api";
import { Button, Notice, useRectReporter } from "../components/ui";

export default function AddonConfig(props: { address: string; installed?: Addon; onDone: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const opened = useRef<Promise<void> | null>(null);
  const [error, setError] = useState("");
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
        void (async () => {
          try {
            const { id } = await api.installAddon(transportUrl);
            // New settings are a new address; the one they replace goes.
            if (installed && installed.id === id && installed.transportUrl !== transportUrl) await api.removeAddon(installed.transportUrl);
            onDone();
          } catch (e) {
            await addonConfig.close().catch(() => {});
            setError(errorText(e));
          }
        })();
      }),
    [installed, onDone],
  );

  return (
    <div ref={ref} className="pr-service-area" data-testid="addon-config">
      <div className="pr-service-behind">
        {error ? (
          <>
            <Notice kind="error">{error}</Notice>
            <Button onClick={onDone}>Back to Add-ons</Button>
          </>
        ) : (
          <b>Opening the add-on's settings…</b>
        )}
      </div>
    </div>
  );
}
