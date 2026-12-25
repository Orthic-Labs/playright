# Implementation contract (build of 2026-12-04)

How the code is split, and the interfaces between the parts. The plan (plan/docs/05) puts all logic in RightKit;
RightKit's new crates cannot be published from here, so the gap crates live in `kit/` in this repository, with the
names plan/docs/05 section 6 proposes, `publish = false`, no product names inside them, ready to move into RightKit.

## Layout

| Path | Package | Gap | Owner process |
|---|---|---|---|
| `kit/media-services` | `rightkit-media-services` | G2: registry, lifecycle model, caps, eviction, who-may-play | shell |
| `kit/content-views` | `rightkit-content-views` | G1 (+G3 overlay hooks): child web views on Tauri's unstable multi-webview API | shell |
| `kit/mpv` | `rightkit-mpv` | G4: mpv helper process over JSON IPC | shell |
| `kit/stream-server` | `rightkit-stream-server` | G6: supervisor + lease client for the stream-server sidecar | shell |
| `crates/stream-server` | `playright-stream-server` | G6: the sidecar binary (librqbit behind our own loopback listener) | own process |
| `kit/stremio` | `rightkit-stremio` | G5: stremio-core adapter (Env on rightkit-http), add-ons, catalogues, meta, streams, account | engine |
| `kit/media-library` | `rightkit-media-library` | G8: history, watchlist, progress, unified search on rightkit-db | engine |
| `crates/engine` | `playright-engine` | engine command table (rightkit-job-queue) | engine |
| `src-tauri`, `src/` | `playright` | composition: shell host, commands, React UI | shell |

## Engine commands (`engine_call { cmd, input }`), JSON camelCase

| cmd | input | output |
|---|---|---|
| `addons.list` | `{}` | `{ addons: Addon[] }` |
| `addons.install` | `{ transportUrl }` | `{ addon: Addon }` |
| `addons.remove` | `{ transportUrl }` | `{}` |
| `catalogs.home` | `{}` | `{ rows: CatalogRow[] }` (first page of every catalogue with no required extra) |
| `catalogs.page` | `{ transportUrl, type, id, skip?, genre? }` | `{ items: MetaPreview[] }` |
| `catalogs.episodes` | `{ ids: string[] }` | `{ items: Meta[] }` (recent and scheduled episodes of these series, from add-ons with a release calendar) |
| `meta.get` | `{ type, id }` | `{ meta: Meta }` |
| `meta.next` | `{ type, id, videoId }` | `{ next: Video \| null }` (stremio-core `MetaItem::next_video`: same or next season, released) |
| `streams.list` | `{ type, id, metaId? }` (`id` = video id, or meta id for movies) | `{ streams: StreamCandidate[], lastUsed: { candidateId, exact } \| null }` (stremio-core `StreamsBucket::last_stream_item`; `exact` false = same add-on, same binge group) |
| `streams.resolve` | `{ candidateId }` | `{ kind: "direct", url, title } \| { kind: "torrent", infoHash, fileIdx?, trackers[], title } \| { kind: "external", url }` |
| `streams.played` | `{ candidateId, type, metaId, videoId? }` | `{}` (records the stream in stremio-core's `StreamsBucket`, storage key `streams`) |
| `account.status` | `{}` | `{ signedIn, email? }` |
| `account.login` | `{ email, password }` | `{ signedIn, email }` |
| `account.logout` | `{}` | `{ signedIn: false }` |
| `library.list` | `{}` | `{ items: LibraryItem[] }` (Stremio library, synced when signed in) |
| `progress.save` | `{ mediaId, type, videoId?, name, poster?, positionSec, durationSec }` | `{}` |
| `progress.list` | `{}` | `{ items: ProgressItem[] }` (continue watching, newest first) |
| `progress.resume` | `{ mediaId, videoId? }` | `{ positionSec \| null }` |
| `watched.set` | `{ mediaId, type, name, poster?, videoIds?, watched }` | `{}` (without `videoIds`, the title itself; the saved position is dropped) |
| `watched.list` | `{ mediaId? }` | `{ items: WatchedItem[] }` (newest first; reaching 95% counts as watched) |
| `history.record` | `{ serviceId, url, title? }` | `{}` |
| `history.list` | `{ limit? }` | `{ items: HistoryItem[] }` (recently opened) |
| `watchlist.add` | `{ id, type, name, poster? }` | `{}` |
| `watchlist.remove` | `{ id }` | `{}` |
| `watchlist.list` | `{}` | `{ items: WatchItem[] }` |
| `search.unified` | `{ query, requestId, region? }` | `{ requestId, results: MetaPreview[], providers: { [metaId]: ProviderOffer[] } }` |
| `tmdb.status` / `tmdb.set` | `{}` / `{ key: string \| null }` | `{ configured }` |

Types: `Addon { transportUrl, id, name, version, description?, logo?, types[], catalogs[{type,id,name,extraRequired[],genres[],pages}], official, streams }`;
`CatalogRow { transportUrl, addonName, type, id, name, items: MetaPreview[], error? }`;
`MetaPreview { id, type, name, poster?, background?, logo?, description?, releaseInfo?, imdbRating?, genres?, released?, runtime?, trailer? }`;
`Meta = MetaPreview + { genres[], cast[], runtime?, videos: Video[], links? }`; `Video { id, title, season?, episode?, released?, thumbnail?, overview? }`;
`StreamCandidate { candidateId, addonName, name?, title?, kind: "direct"|"torrent"|"external"|"unsupported", reason? }`.
The UI never sees a stream URL before it plays; it passes `candidateId` to the shell.

## Shell commands (Tauri, `main` web view only)

`list_services`, `service_states`, `open_service {id}`, `show_home`, `close_service {id}`, `service_action {id, action}`,
`search_service {id, query}`, `open_externally {id}`, `reset_service_profile {id}`, `set_immersive {on}`,
`player_play {candidateId, mediaId, type, videoId?, name, poster?}`, `player_open_file` (native dialog; the UI never names a path),
`player_control {action, value?}`, `player_full_screen {on}`, `player_stop`, `player_state`, `stream_consent {granted}`.
Events: `service-states`, `player-state`.

## mpv crate API (`rightkit-mpv`)

```rust
pub fn find_mpv(extra: &[PathBuf]) -> Option<PathBuf>;
pub struct MpvConfig { pub binary: PathBuf, pub wid: Option<i64>, pub title: String, pub extra_safe_flags: Vec<String> }
pub struct Mpv;                      // one helper process, private pipe/socket
impl Mpv {
  pub fn start(cfg: MpvConfig, on_state: impl Fn(PlayerState) + Send + Sync + 'static) -> Result<Self, MpvError>;
  pub fn load(&self, source: &Source, start_at: Option<f64>) -> Result<(), MpvError>; // Source::Url(https/http loopback) | Source::File(PathBuf)
  pub fn control(&self, c: Control) -> Result<(), MpvError>;
  pub fn state(&self) -> PlayerState;
  pub fn stop(self);                 // staged kill, no orphan
  pub fn is_alive(&self) -> bool;
}
pub enum Control { Pause, Resume, TogglePause, SeekAbsolute(f64), SeekRelative(f64), Volume(f64), Speed(f64), AudioTrack(i64), SubtitleTrack(Option<i64>) }
pub struct PlayerState { session: u64, status: Status /* idle|loading|playing|paused|ended|error */, position: f64, duration: f64, volume: f64, speed: f64, audio_tracks, subtitle_tracks, hwdec_current: Option<String>, error: Option<String> }  // serde camelCase
```

## Stream server API (`rightkit-stream-server`)

```rust
pub struct StreamServer;
impl StreamServer {
  pub fn new(binary: PathBuf, cache_dir: PathBuf, cache_limit_bytes: u64) -> Self;   // nothing starts yet
  pub fn lease(&self, info_hash: &str, file_idx: Option<u32>, trackers: &[String]) -> Result<Lease, StreamError>; // starts on first use
  pub fn revoke(&self, lease: &Lease);  // last lease revoked → transfer cancelled; idle 10 min → process exits
  pub fn shutdown(&self);
}
pub struct Lease { pub url: String /* http://127.0.0.1:<port>/s/<secret>/ */, pub id: String }
```

## Rules for every crate

- Rust tests are tagged `// rk-test: pure` (no process) or `// rk-test: contract` (real child process).
- No product name ("Stream", "playright") inside `kit/`. Text that reaches the UI is passed in as labels or is an error code.
- No command takes a URL to fetch from the UI, a script, a file path from the UI, or an mpv command string.

## Build, CI and release

- Every build, test and package goes through `rightkit-gate` (local compile through RustRight on the Mac and the Dell; `.rightkit-local-build.json` declares it). Class A (`rightkit-gate check`) passes before any push.
- CI is the `right-git` `ci` lane only (`.rightgit.json`, rendered `.github/workflows/ci.yml`): `rightkit-gate --to compile` on Windows and macOS. No hand-written build or signing workflow lives in this repository.
- Signed, notarized builds come only from the `right-git` `release-candidate` lane, after the gate's package stage and a passing QA receipt. That lane is held until RightKit ships the Tauri candidate scripts (`candidate.buildScript`, `checkScript`, `admissionScript`, `stageSummaryScript`).
- RightKit crate and package pins follow the bundled feed (EC-05).
- QA drives the installed app through `rightkit-control` (ADR-0005), which every build includes: its public door answers `health`, and its owner door opens only on a computer holding an owner pass.
- The RightKit lint set (`@rightkit/lint`) applies to every crate; no lint waivers.
- Legal notices are generated from the committed lockfiles; app-specific sections (mpv/FFmpeg, librqbit) live in `legal/NOTICES.template.md`.
