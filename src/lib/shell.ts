// The native shell for @rightkit/react-shell. Window controls, external links and native menu actions all go through
// @rightkit/tauri-shell (the renderer side of the rightkit-tauri-shell crate); the renderer never imports
// @tauri-apps/api/window, and the capability file grants no core:window permission.
import type { AppShellBridge } from "@rightkit/react-shell";
import { createShell } from "@rightkit/tauri-shell";
import { invoke, isTauri } from "./host";

// createShell() throws outside a Tauri webview, so a plain browser preview has no shell and the frame renders without native controls.
export const shell = isTauri() ? createShell() : undefined;
// The shell's own window command fails as soon as a service page shares the window (src-tauri/src/window.rs).
const press = (button: "minimize" | "toggle-maximize" | "close") => () => invoke<void>("window_button", { button });
export const shellBridge: AppShellBridge | undefined = shell && {
  ...shell.bridge(),
  window: { minimize: press("minimize"), toggleMaximize: press("toggle-maximize"), close: press("close") },
};

/** Tell the host the renderer is mounted: the shell reveals the main window (tauri.conf.json starts it hidden). No-op outside Tauri. */
export async function shellReady(): Promise<void> {
  await shell?.ready();
}
