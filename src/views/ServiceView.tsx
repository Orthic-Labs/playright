// A service's content area. The service page itself is a native view the shell places exactly over
// this element; this page only keeps its rectangle reported and shows state behind it.
import { useCallback, useRef } from "react";
import { services, type Rect, type ServiceInfo, type ServiceState } from "../lib/api";
import { Notice, useRectReporter } from "../components/ui";

export default function ServiceView(props: { info: ServiceInfo; state?: ServiceState; error?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const report = useCallback((r: Rect) => void services.setRect(r).catch(() => {}), []);
  useRectReporter(ref, report);
  return (
    <div ref={ref} className="pr-service-area" data-testid="service-area">
      <div className="pr-service-behind">
        <p>Opening {props.info.name}…</p>
        {props.info.notes && <p className="pr-muted pr-small">{props.info.notes}</p>}
        {props.error && <Notice kind="error">{props.error}</Notice>}
        {props.state?.error && <Notice kind="error">{props.state.error}</Notice>}
      </div>
    </div>
  );
}
