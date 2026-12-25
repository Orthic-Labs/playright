// Updates. @rightkit/app-update holds the policy and Settings shows the state; nothing installs until the person asks.
import { createAutoUpdateClient, tauriUpdateCheck } from "@rightkit/app-update";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";

export const updates = createAutoUpdateClient({ check: tauriUpdateCheck(check) });
export const restart = () => relaunch();
