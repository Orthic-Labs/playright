// Updates. @rightkit/app-update holds the state and the policy, and the native shell asks in the background
// (src-tauri/src/updates.rs). Nothing is downloaded or installed until the person asks.
import { useSyncExternalStore } from "react";
import { createAutoUpdateClient, createUpdateSession, tauriUpdateCheck } from "@rightkit/app-update";
import { listen } from "@tauri-apps/api/event";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import { invoke } from "./host";
import { updatePolicy } from "./updatePolicy";

const session = createUpdateSession(
  (hooks) => createAutoUpdateClient({ check: tauriUpdateCheck(check), ...updatePolicy, ...hooks }),
  { transport: { invoke, listen }, relaunch, background: { statusCommand: "update_status", statusEvent: "update-status" } },
);

/** What Settings drives: the same state the background check reports to. */
export const updates = { check: session.check, install: session.install, status: session.status };
export const restart = () => relaunch();

/** Say whether the shell may ask in the background, and follow what it finds. */
export async function backgroundChecks(on: boolean): Promise<void> {
  session.startBackground();
  await invoke<void>("set_update_checks", { on });
}

/** True while an update waits for the person. */
export const useUpdateWaiting = () => useSyncExternalStore(session.subscribe, () => session.status().kind === "available");
