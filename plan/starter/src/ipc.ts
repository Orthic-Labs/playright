// Typed wrappers around the Rust commands. This is the only file that calls
// invoke/listen; components never talk to Tauri directly.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Kind = "video" | "audio" | "test";
export type Backend = "embedded" | "external";
export type Background = "pause-then-close" | "keep-playing" | "close";
export type Status = "absent" | "active" | "warm" | "background";
export type Action = "back" | "forward" | "reload" | "home";

export interface ServiceInfo {
  id: string;
  name: string;
  short: string;
  kind: Kind;
  backend: Backend;
  background: Background;
  hasSearch: boolean;
  notes: string | null;
}

export interface ServiceState {
  id: string;
  status: Status;
  closesInSeconds: number | null;
  offListHosts: string[];
  /** Last lifecycle failure for this service, e.g. a close that did not succeed. */
  error: string | null;
}

export const listServices = () => invoke<ServiceInfo[]>("list_services");
export const serviceStates = () => invoke<ServiceState[]>("service_states");
export const openService = (id: string) => invoke<Backend>("open_service", { id });
export const showHome = () => invoke<void>("show_home");
export const closeService = (id: string) => invoke<void>("close_service", { id });
export const serviceAction = (id: string, action: Action) =>
  invoke<void>("service_action", { id, action });
export const searchService = (id: string, query: string) =>
  invoke<void>("search_service", { id, query });
export const openExternally = (id: string) => invoke<void>("open_externally", { id });

export const onServiceStates = (handler: (states: ServiceState[]) => void): Promise<UnlistenFn> =>
  listen<ServiceState[]>("service-states", (event) => handler(event.payload));
