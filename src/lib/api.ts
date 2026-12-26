// Typed access to the shell's commands and the engine's command table (docs/IMPLEMENTATION-CONTRACT.md).
// The page holds no business state of its own: it renders what the shell and engine return.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { invoke, isTauri } from "./host";

// ---------- engine ----------

export interface Addon {
  transportUrl: string;
  id: string;
  name: string;
  version: string;
  description?: string;
  logo?: string;
  types: string[];
  catalogs: { type: string; id: string; name: string; extraRequired: string[]; genres: string[]; pages: boolean }[];
  /** It lists streams, so titles can play here. */
  streams: boolean;
  official: boolean;
  protected?: boolean;
  /** It has a configuration page of its own. */
  configurable?: boolean;
}

export interface MetaPreview {
  id: string;
  type: string;
  name: string;
  poster?: string;
  background?: string;
  logo?: string;
  description?: string;
  releaseInfo?: string;
  imdbRating?: string;
  genres?: string[];
  released?: string;
  runtime?: string;
  /** The YouTube id of its trailer. */
  trailer?: string;
}

export interface Video {
  id: string;
  title: string;
  season?: number;
  episode?: number;
  released?: string;
  thumbnail?: string;
  overview?: string | null;
}

export interface Meta extends MetaPreview {
  genres: string[];
  cast: string[];
  videos: Video[];
}

/** One film (no `videoId`) or episode that was watched. */
export interface WatchedItem {
  mediaId: string;
  type: string;
  videoId?: string;
  name: string;
  poster?: string;
  plays: number;
  watchedAt: number;
}

export interface CatalogRow {
  transportUrl: string;
  addonName: string;
  type: string;
  id: string;
  name: string;
  items: MetaPreview[];
  error?: string;
}

export interface StreamCandidate {
  candidateId: string;
  addonName: string;
  name?: string;
  title?: string;
  kind: "direct" | "torrent" | "external" | "unsupported";
  reason?: string;
}

export interface ProgressItem {
  mediaId: string;
  type: string;
  videoId?: string;
  name: string;
  poster?: string;
  positionSec: number;
  durationSec: number;
  updatedAt: number;
}

export interface HistoryItem {
  serviceId: string;
  url: string;
  title?: string;
  openedAt: number;
}

export interface WatchItem {
  id: string;
  type: string;
  name: string;
  poster?: string;
  addedAt: number;
}

export interface LibraryItem {
  id: string;
  type: string;
  name: string;
  poster?: string;
  lastWatched?: number;
  timeOffsetSec?: number;
  durationSec?: number;
  videoId?: string;
}

export interface ProviderOffer {
  providerId: number;
  providerName: string;
  kind?: string;
}

/** The stream stremio-core remembers for this video: the same one (`exact`), or the same add-on's next release. */
export interface LastUsed {
  candidateId: string;
  exact: boolean;
}

export interface NextVideo {
  id: string;
  title: string;
  season?: number | null;
  episode?: number | null;
  thumbnail?: string | null;
}

export async function engine<T>(cmd: string, input: Record<string, unknown> = {}): Promise<T> {
  return invoke<T>("engine_call", { cmd, input });
}

const metas = new Map<string, { at: number; meta: Promise<Meta> }>();
const META_FOR = 10 * 60_000;

/** Details of a title, asked for once in ten minutes: Home, the title page and the player want the same ones. */
function metaOnce(type: string, id: string): Promise<Meta> {
  const key = `${type}:${id}`;
  const known = metas.get(key);
  if (known && Date.now() - known.at < META_FOR) return known.meta;
  const meta = engine<{ meta: Meta }>("meta.get", { type, id }).then((r) => r.meta);
  metas.set(key, { at: Date.now(), meta });
  meta.catch(() => metas.delete(key));
  return meta;
}

export const api = {
  addons: () => engine<{ addons: Addon[] }>("addons.list").then((r) => r.addons),
  installAddon: (transportUrl: string) => engine<{ addon: Addon }>("addons.install", { transportUrl }).then((r) => r.addon),
  removeAddon: (transportUrl: string) => engine<object>("addons.remove", { transportUrl }),
  home: () => engine<{ rows: CatalogRow[] }>("catalogs.home").then((r) => r.rows),
  catalogPage: (transportUrl: string, type: string, id: string, skip = 0, genre?: string) =>
    engine<{ items: MetaPreview[] }>("catalogs.page", { transportUrl, type, id, skip, genre }).then((r) => r.items),
  episodes: (ids: string[]) => (ids.length ? engine<{ items: Meta[] }>("catalogs.episodes", { ids }).then((r) => r.items) : Promise.resolve([])),
  meta: metaOnce,
  watched: (mediaId?: string) => engine<{ items: WatchedItem[] }>("watched.list", { mediaId }).then((r) => r.items),
  setWatched: (m: { id: string; type: string; name: string; poster?: string }, watched: boolean, videoIds?: string[]) =>
    engine<object>("watched.set", { mediaId: m.id, type: m.type, name: m.name, poster: m.poster, videoIds, watched }),
  streams: (type: string, id: string, metaId?: string) =>
    engine<{ streams: StreamCandidate[]; errors?: { addonName: string; error: string }[]; lastUsed?: LastUsed | null }>("streams.list", {
      type,
      id,
      metaId,
    }),
  next: (type: string, id: string, videoId: string) =>
    engine<{ next: NextVideo | null }>("meta.next", { type, id, videoId }).then((r) => r.next),
  resume: (mediaId: string, videoId?: string) =>
    engine<{ positionSec: number | null }>("progress.resume", { mediaId, videoId }).then((r) => r.positionSec),
  // `sessionOnly`: the computer's password store could not keep the sign-in, so it ends when Stream closes.
  account: () => engine<{ signedIn: boolean; email?: string; sessionOnly?: boolean }>("account.status"),
  login: (email: string, password: string) => engine<{ signedIn: boolean; email?: string; sessionOnly?: boolean }>("account.login", { email, password }),
  logout: () => engine<{ signedIn: boolean }>("account.logout"),
  library: () => engine<{ items: LibraryItem[] }>("library.list").then((r) => r.items),
  progress: () => engine<{ items: ProgressItem[] }>("progress.list").then((r) => r.items),
  history: (limit = 20) => engine<{ items: HistoryItem[] }>("history.list", { limit }).then((r) => r.items),
  watchlist: () => engine<{ items: WatchItem[] }>("watchlist.list").then((r) => r.items),
  watchAdd: (m: { id: string; type: string; name: string; poster?: string }) => engine<object>("watchlist.add", { ...m }),
  watchRemove: (id: string) => engine<object>("watchlist.remove", { id }),
  search: (query: string, requestId: string, region?: string) =>
    engine<{ requestId: string; results: MetaPreview[]; providers: Record<string, ProviderOffer[]> }>("search.unified", {
      query,
      requestId,
      region,
    }),
  tmdbStatus: () => engine<{ configured: boolean; available?: boolean }>("tmdb.status"),
  tmdbSet: (key: string | null) => engine<{ configured: boolean }>("tmdb.set", { key }),
};

// ---------- shell: services ----------

export type ServiceStatus = "absent" | "active" | "warm" | "background";

export interface ServiceInfo {
  id: string;
  name: string;
  short: string;
  icon?: string | null;
  kind: "video" | "audio" | "test";
  backend: "embedded" | "external";
  background: "pause-then-close" | "keep-playing" | "close";
  hasSearch: boolean;
  notes?: string | null;
  tmdbProviderIds: number[];
}

export interface ServiceState {
  id: string;
  status: ServiceStatus;
  closesInSeconds?: number | null;
  offListHosts: string[];
  error?: string | null;
}

export interface HubState {
  active: string | null;
  nativePlaying: boolean;
  services: ServiceState[];
}

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** An add-on's own configuration page, shown over the content area. Its first install link arrives as
 * `addon-configured`, once; nothing is installed until the person says so. */
export const addonConfig = {
  open: (address: string, rect: Rect) => invoke<void>("open_addon_config", { address, rect }),
  place: (rect: Rect) => invoke<void>("place_addon_config", { rect }),
  close: () => invoke<void>("close_addon_config"),
};

/** A page outside a service's allow-list that was refused. */
export interface Blocked {
  id: string;
  host: string;
  canOpen: boolean;
}

/** Small and above other windows, or back to normal. */
export const setMini = (on: boolean) => invoke<void>("set_mini", { on });
/** False when another program owns the shortcut. */
export const miniHasShortcut = () => invoke<boolean>("mini_has_shortcut");

export const services = {
  list: () => invoke<ServiceInfo[]>("list_services"),
  states: () => invoke<HubState>("service_states"),
  open: (id: string) => invoke<"embedded" | "external">("open_service", { id }),
  home: () => invoke<void>("show_home"),
  close: (id: string) => invoke<void>("close_service", { id }),
  action: (id: string, action: "back" | "forward" | "reload" | "home") => invoke<void>("service_action", { id, action }),
  search: (id: string, query: string) => invoke<void>("search_service", { id, query }),
  openExternally: (id: string) => invoke<void>("open_externally", { id }),
  openBlocked: () => invoke<void>("open_blocked"),
  navigationPolicy: () => invoke<"enforce" | "log">("navigation_policy"),
  setNavigationPolicy: (enforce: boolean) => invoke<"enforce" | "log">("set_navigation_policy", { enforce }),
  resetProfile: (id: string) => invoke<void>("reset_service_profile", { id }),
  setRect: (rect: Rect) => invoke<void>("set_content_rect", { rect }),
  setOverlay: (open: boolean) => invoke<void>("set_overlay", { open }),
};

// ---------- shell: player ----------

export interface Track {
  id: number;
  title?: string | null;
  lang?: string | null;
  selected: boolean;
  codec?: string | null;
}

export interface PlayerState {
  session: number;
  status: "idle" | "loading" | "playing" | "paused" | "ended" | "error";
  position: number;
  duration: number;
  volume: number;
  speed: number;
  buffering: boolean;
  chapters: { title: string; time: number }[];
  /** The last key, click or pointer move that landed on the picture; the count grows with each. */
  input: string;
  inputCount: number;
  audioTracks: Track[];
  subtitleTracks: Track[];
  hwdecCurrent?: string | null;
  error?: string | null;
}

export interface MediaRef {
  mediaId?: string;
  type?: string;
  videoId?: string;
  name: string;
  /** The episode in words: "S2 E5 · Low Water". */
  episode?: string;
  poster?: string;
}

export interface PlayerView {
  active: boolean;
  media: MediaRef | null;
  state: PlayerState | null;
  peerToPeer: boolean;
  separateWindow: boolean;
}

export type Control =
  | { action: "pause" }
  | { action: "resume" }
  | { action: "toggle-pause" }
  | { action: "seek-absolute"; value: number }
  | { action: "seek-relative"; value: number }
  | { action: "volume"; value: number }
  | { action: "speed"; value: number }
  | { action: "audio-track"; value: number }
  | { action: "subtitle-track"; value: number | null };

export const player = {
  play: (candidateId: string, media: MediaRef, resumeSec?: number | null) =>
    invoke<{ opened: "native" | "external"; peerToPeer?: boolean }>("player_play", {
      request: { candidateId, ...media, resumeSec: resumeSec ?? undefined },
    }),
  openFile: () => invoke<{ cancelled?: boolean; fileId?: string; name?: string }>("player_open_file"),
  control: (control: Control) => invoke<void>("player_control", { control }),
  fullScreen: (on: boolean) => invoke<void>("player_full_screen", { on }),
  stop: () => invoke<void>("player_stop"),
  state: () => invoke<PlayerView>("player_state"),
  setRect: (rect: Rect) => invoke<void>("player_set_rect", { rect }),
  consent: (granted: boolean) => invoke<boolean>("stream_consent", { granted }),
  consentStatus: () => invoke<boolean>("stream_consent_status"),
};

/** Fixed error codes the shell returns. */
export const P2P_CONSENT_REQUIRED = "P2P_CONSENT_REQUIRED";
export const MPV_MISSING = "MPV_MISSING";

export function on<T>(event: string, handler: (payload: T) => void): () => void {
  if (!isTauri()) return () => {};
  let unlisten: UnlistenFn | undefined;
  let dead = false;
  void listen<T>(event, (e) => handler(e.payload)).then((u) => {
    if (dead) u();
    else unlisten = u;
  });
  return () => {
    dead = true;
    unlisten?.();
  };
}

export function errorText(e: unknown): string {
  if (e instanceof Error) return e.message;
  if (typeof e === "string") return e;
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}

export function formatTime(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return "0:00";
  const s = Math.floor(sec % 60);
  const m = Math.floor((sec / 60) % 60);
  const h = Math.floor(sec / 3600);
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}
