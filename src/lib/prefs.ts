// The few choices the app remembers, kept in the shell's settings document. Screens read them with usePref.
import { useSyncExternalStore } from "react";
import type { Choice } from "./quality";
import { settings } from "./services";

interface Prefs {
  "playback.quality": Choice;
  "providers.order": string[];
  "trailers.off": boolean;
  "spoilers.show": boolean;
}

let prefs: Prefs = { "playback.quality": "auto", "providers.order": [], "trailers.off": false, "spoilers.show": false };
const listeners = new Set<() => void>();

const strings = (v: unknown): v is string[] => Array.isArray(v) && v.every((x) => typeof x === "string");

/** Take what was stored. A value of the wrong shape is left at its default. */
export function readPrefs(values: Record<string, unknown>): void {
  const quality = values["playback.quality"];
  const order = values["providers.order"];
  prefs = {
    "playback.quality": quality === "4k" || quality === "1080" || quality === "720" || quality === "saver" ? quality : "auto",
    "providers.order": strings(order) ? order : [],
    "trailers.off": values["trailers.off"] === true,
    "spoilers.show": values["spoilers.show"] === true,
  };
  for (const l of listeners) l();
}

export const pref = <K extends keyof Prefs>(key: K): Prefs[K] => prefs[key];

export async function setPref<K extends keyof Prefs>(key: K, value: Prefs[K]): Promise<void> {
  prefs = { ...prefs, [key]: value };
  for (const l of listeners) l();
  await settings.patch({ [key]: value });
}

export function usePref<K extends keyof Prefs>(key: K): Prefs[K] {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => prefs[key],
  );
}
