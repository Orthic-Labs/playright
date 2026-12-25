// The renderer side of the host services the shell registers in src-tauri/src/services.rs, all trusted for the main window
// only: settings (M10, @rightkit/settings-ui over `rightkit_settings_*`) and the licence (M12, @rightkit/license over
// `rightkit_license_*`). Native code owns every store and every licence credential; the renderer gets views and fixed
// error codes.
import { listen } from "@tauri-apps/api/event";
import { createLicenseClient, licenseMessage, type LicenseView } from "@rightkit/license";
import { licenseBackendFromView } from "@rightkit/onboarding";
import { createPreferenceStore, usePreference } from "@rightkit/settings-ui";
import { createShellBackends } from "@rightkit/settings-ui/shell-adapter";
import { invoke, isTauri } from "./host";
import type { Choice } from "./quality";

const transport = {
  invoke,
  listen: <T,>(event: string, handler: (payload: T) => void) => listen<T>(event, (e) => handler(e.payload)),
};

/** Settings backend: `load`, `patch(expectedRevision)`, `describe`, `reset` and change events. */
export const settings = createShellBackends(transport).settings;

let loadError: unknown;
/** What the person chose, in memory, over the same document. The settings panel writes through it too. */
export const preferences = createPreferenceStore({ backend: settings, onError: (e) => { loadError = e; } });

/** Load the stored document, or fail with the reason. */
export async function loadPreferences(): Promise<Record<string, unknown>> {
  if (!(await preferences.boot())) throw loadError;
  return preferences.snapshot()?.values ?? {};
}

const NONE: string[] = [];
const strings = (v: unknown): string[] => (Array.isArray(v) && v.every((x) => typeof x === "string") ? v : NONE);

/** Stream's own keys. A stored value of the wrong shape reads as the default. */
const read = {
  "playback.quality": (v: unknown): Choice => (v === "4k" || v === "1080" || v === "720" || v === "saver" ? v : "auto"),
  "providers.order": strings,
  "providers.hidden": strings,
  "trailers.off": (v: unknown): boolean => v === true,
  "spoilers.show": (v: unknown): boolean => v === true,
  "updates.check": (v: unknown): boolean => v !== false,
};
type Prefs = { [K in keyof typeof read]: ReturnType<(typeof read)[K]> };

export function usePref<K extends keyof Prefs>(key: K): Prefs[K] {
  return read[key](usePreference(preferences, key)) as Prefs[K];
}

/** Store a choice. A failed write goes back to the old value and throws, so the screen can say so. */
export async function setPref<K extends keyof Prefs>(key: K, value: Prefs[K]): Promise<void> {
  const { ok, error } = await preferences.set(key, value);
  if (!ok) throw error;
}

/** The licence client. Until the app registers its appKey, host and key natively, `status()` reports `mode: "disabled"`. */
export const license = createLicenseClient({ invoke, listen });

/** The onboarding licence step's backend; trials are offered only once licensing is configured. */
export const licenseBackend = licenseBackendFromView(license, { messageText: licenseMessage });

/** Licensing is configured natively (a registered appKey, host and key). Outside Tauri there is no licence. */
export async function licensingEnabled(): Promise<boolean> {
  if (!isTauri()) return false;
  const view: LicenseView = await license.status();
  return view.mode !== "disabled";
}
