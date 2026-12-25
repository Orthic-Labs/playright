import { createLogsClient, installRendererLogging, installWindowCrashCapture } from "@rightkit/logs";
import { invoke } from "./host";

// Closed, content-free field allow-list. Never add free-text fields.
export const logs = createLogsClient({
  invoke,
  allowedFields: ["surface", "kind", "duration_ms", "count", "code"],
});

/** Count the page's errors in the log, and keep the full, scrubbed report of each in this computer's crash folder. */
export function installLogs(): void {
  installRendererLogging(logs);
  installWindowCrashCapture({ invoke });
}
