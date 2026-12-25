// The renderer side of the host services the shell registers in src-tauri/src/services.rs, all trusted for the main window
// only: settings (M10, @rightkit/settings-ui over `rightkit_settings_*`) and the licence (M12, @rightkit/license over
// `rightkit_license_*`). Native code owns every store and every licence credential; the renderer gets views and fixed
// error codes.
import { listen } from "@tauri-apps/api/event";
import { createLicenseClient, licenseMessage, type LicenseView } from "@rightkit/license";
import { licenseBackendFromView } from "@rightkit/onboarding";
import { createShellBackends } from "@rightkit/settings-ui/shell-adapter";
import { invoke, isTauri } from "./host";

const transport = {
  invoke,
  listen: <T,>(event: string, handler: (payload: T) => void) => listen<T>(event, (e) => handler(e.payload)),
};

/** Settings backend: `load`, `patch(expectedRevision)`, `describe`, `reset` and change events. */
export const settings = createShellBackends(transport).settings;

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
