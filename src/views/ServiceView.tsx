// A service's content area. The service page itself is a native view the shell places exactly over this element,
// edge to edge under the bar; this page only keeps its rectangle reported and shows state behind it (while the page
// loads, when it fails, or while a dialog hides it).
import { useCallback, useRef } from "react";
import { services, type Rect, type ServiceInfo, type ServiceState } from "../lib/api";
import { useRectReporter } from "@rightkit/platform-ui/react";

export default function ServiceView(props: { info: ServiceInfo; state?: ServiceState; error?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const report = useCallback((r: Rect) => void services.setRect(r).catch(() => {}), []);
  useRectReporter(ref, report);
  const failure = props.error || props.state?.error;
  return (
    <div ref={ref} className="pr-service-area" data-testid="service-area">
      {!failure && <span className="pr-progress-line" aria-hidden="true" />}
      <div className="pr-service-behind">
        <span className="pr-mono pr-mono-lg">{props.info.short}</span>
        {failure ? (
          <>
            <b>{props.info.name} could not open this page</b>
            <p className="pr-muted" role="alert">{failure}</p>
            <div className="pr-actions">
              <button type="button" className="pr-btn" onClick={() => void services.action(props.info.id, "reload")}>Reload</button>
              <button type="button" className="pr-btn" onClick={() => void services.openExternally(props.info.id)}>Open in browser</button>
            </div>
          </>
        ) : (
          <b>Opening {props.info.name}…</b>
        )}
        {props.info.notes && <p className="pr-muted pr-small">{props.info.notes}</p>}
      </div>
    </div>
  );
}
