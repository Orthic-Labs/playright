import { createLogsClient, installRendererLogging } from "@rightkit/logs";
import { invoke } from "./host";

// Closed, content-free field allow-list. Never add free-text fields.
export const logs = createLogsClient({
  invoke,
  allowedFields: ["surface", "kind", "duration_ms", "count", "code"],
});

export const installLogs = () => installRendererLogging(logs);
