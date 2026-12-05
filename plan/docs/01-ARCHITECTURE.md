# 01 — Architecture

> **R3 ownership and runtime amendment:** [05 — RightKit integration](05-RIGHTKIT-INTEGRATION.md) is normative. All business logic belongs to RK; app owns presentation/config and journeys. The product features below remain unchanged, but references to starter modules are logical seams, not production app files. The shared RK shell owns GUI-affine surfaces and a lazy RK engine owns domain state, using shared sidecar/CLI framing. The standalone R2 starter and its toolchain pins are historical.
>
> Section by section, what file 05 changes: **3** the single Rust core is a shell process plus an engine sidecar. **4** `webviews.rs` is G1 in `rightkit-tauri-shell` and G2 in a RightKit crate. **5.3** `profile_identifier` and "one browser process on Windows" are replaced by `ContentProfile` (a data directory per slot) and are unverified until M0a measures them. **5.4** allow-lists are exact origins until G1 adds domain matching and a log mode. **5.2, 5.6** the coordinator lives with the service lifecycle in the shell process; "show before retire" holds only while the new view is silent. **7** media keys are `rightkit-now-playing`, not `souvlaki` directly; the mpv backend is a feature of `rightkit-playback`; file grants are its `SourceId`; in-process libmpv waits on an LGPL ruling. **10** storage is `rightkit-db`, `rightkit-cache`, `rightkit-credentials` and `rightkit-logs`. **11** DevTools are denied in every build, so the isolation test is a hosted page, not a console. The design itself (two playback paths, lifecycle, caps, security boundaries, budgets) stands.
Consolidated 2026-12-04, revision 2. Windows 11 and macOS 14+. This is a design; nothing in it has been run on real hardware. Statements about services playing are hypotheses until M0 (file 02) fills in the matrix (file 04).

## 1. What is being built

One desktop app that replaces a browser full of streaming tabs and the Stremio desktop app.

- Netflix, Prime Video, JioHotstar, Apple TV, YouTube and SoundCloud open as signed-in web views inside one window, one at a time.
- Stremio add-on content gets a Netflix-style home screen and a native mpv player.
- One search box tells you which of your services carries a title and takes you there.
- Only what you are watching costs memory and CPU.

Not being built:

- DRM circumvention, stream extraction from paid services, ad stripping, region spoofing, or pretending to be a different browser.
- A merged catalog or watch history scraped from the paid services. They offer no public API for it.
- Linux (no usable DRM in WebKitGTK) or app-store distribution in v1.
- A general browser, an extension platform, or a cloud backend. The hub needs no account of its own.

## 2. The central fact: two playback paths that cannot merge

| Source | Who decodes | Why |
|---|---|---|
| Netflix, Prime Video, JioHotstar, Apple TV | The OS web view and its DRM module | The stream is encrypted; only the platform DRM may decrypt it, and it hands frames only to the web view's own video pipeline. There is nothing to intercept and nothing to improve |
| YouTube, SoundCloud | The OS web view | Their players already use hardware decode |
| Stremio streams, direct links, local files | libmpv, natively | Web views handle MKV, HEVC 10-bit, DTS, TrueHD and image subtitles poorly. mpv plays all of it with hardware decode. This is the only place "better than the browser" is real |

Decoded frames never pass through JavaScript, Tauri IPC, a canvas or a localhost frame server. Only control messages cross the UI bridge.

## 3. System overview

```mermaid
flowchart TB
  subgraph Window["Main window (Tauri 2)"]
    UI["Shell UI (React)\nrail, top bar, home, player controls"]
    SVC["Service web view (child, one visible)\nofficial site + platform DRM"]
    MPV["mpv video surface (native)"]
  end
  subgraph Core["Rust core"]
    WV["webviews: create, show, hide, pause, destroy"]
    REG["registry: services.json"]
    ST["stremio: add-ons, library"]
    PL["player: mpv control, media keys"]
    DB[("store: SQLite")]
  end
  SRV["stream-server sidecar\n127.0.0.1, started on demand"]
  UI <-->|"typed commands and events\n(main web view only)"| Core
  WV --> SVC
  PL --> MPV
  PL -.->|"only for torrent-backed streams"| SRV
  ST -->|HTTPS| ADD["Stremio add-ons"]
  SVC -->|"HTTPS + DRM licence"| NET["Streaming services"]
```

RightKit Rust owns state, lifecycle, playback and persistence. The shared shell owns native handles; its lazy supervised engine owns domain state, persistence and playback arbitration. React renders and sends typed actions through the shared generated bridge. A service web view can talk to its own website and to nothing else.

## 4. Shell and layout

- One window. The shell UI is the window's first web view (label `main`). Each service is a child web view added with `Window::add_child`, which needs Tauri's `unstable` Cargo feature. All use of that API lives in one extension of `rightkit-tauri-shell` (the R2 `webviews.rs` is a reference); pin a verified Tauri/RK graph before building.
- **HTML cannot draw on top of a child web view.** A child is a native surface stacked above the shell page. The rail (56 px) and top bar (48 px) therefore sit outside the service rectangle, and the starter keeps those two numbers in sync between CSS and Rust.
- Anything that must float over a service (command palette, toasts) needs its own small overlay web view above the service, created hidden. That is M1 work. The alternative, shrinking the service view while the palette is open, causes a visible reflow.
- Keyboard shortcuts typed while a service page has focus go to that page. App-wide shortcuts need the global-shortcut plugin (M1).
- Immersive mode moves the active child to `(0,0)` at full window size and hides the chrome.

```
+----+----------------------------------------------------------+
|    |  Title   ← → ↻   [ Search this service ]   Browser Close |
| H  +----------------------------------------------------------+
| N  |                                                          |
| P  |   Content rectangle: one of                              |
| J  |   - Home / Stremio screens (the shell page itself)       |
| A  |   - a service web view (native child, above the page)    |
| Y  |   - mpv video (native, below a transparent page)         |
| SC |                                                          |
+----+----------------------------------------------------------+
```

## 5. Service web views

### 5.1 Registry

App-owned `resources/services.json` (historically in the starter), supplied to and validated by the RK media-services component at startup. Per service: id, name, kind (`video`, `audio`, `test`), home URL, search template, allow-list of domains, background policy, backend (`embedded` or `external`), optional profile key, optional warm time, query keys worth remembering, optional macOS user agent. The URL templates and provider ids in it are unverified starting values.

### 5.2 Lifecycle

```
Absent --open--> Active --switch away--> Warm --timer--> Absent
                   |                       ^
                   |                       +-- reopen: shown again, no reload
                   +--switch away, keep-playing--> Background --close--> Absent
```

Hard limits, enforced on every transition. These are what bound memory, so they are not preferences:

| Resource | Maximum |
|---|---|
| Visible service | 1 |
| Warm (paused, hidden) services | `maxWarm`, default 1 |
| Hidden service left playing audio | 1 |
| Native player | 1 |
| Streaming server | 1, only while a stream needs it |
| Any other service | 0: no web view exists |

| Policy (`background`) | On switch away | Released when |
|---|---|---|
| `pause-then-close` (video default) | Remember the stripped URL, request pause, hide | `warmSeconds` later (default 120), when a newer warm view pushes it over the cap, or on Close |
| `keep-playing` (music) | To Home: hide and keep playing. To another service: per `exclusiveAudio`, which is `pause` (default: pause it and treat it as warm), `close`, or `off` | As a warm view once paused; otherwise when you close it or a second background view displaces it |
| `close` | Remember the stripped URL, destroy | Immediately |

Rules:

- Destroying the web view is the only guaranteed way to stop its audio and free its memory. Hiding is not. The pause is requested by a one-line script and is **not confirmed**; players that use Web Audio or auto-advance may ignore it. Test each service in M0 and use `close` where the pause fails.
- A pause that cannot be issued, or a hide that fails, becomes a close.
- The new view is shown before the old one is retired. If opening fails, nothing else changes.
- State says "released" only after the close call succeeded. A failed close is recorded, shown on the service's card, and retried.
- One lifecycle operation runs at a time. A click cannot race eviction.
- Eviction sleeps until the next deadline. With nothing warm, nothing runs.
- Popups belong to the service that opened them and are closed with it.
- Cookies and sign-in live in the profile on disk, not in the web view. Destroying a view never signs you out.
- Nothing is created at startup except the shell.

The warm *duration* is a setting because nobody has measured the trade-off between reload time and memory held. Measure both in M1 and change the default. If you end up wanting minutes rather than seconds on Windows, WebView2's `TrySuspend` is the tool for that; macOS has no equivalent.

### 5.3 Profiles and sign-in

- Each service gets its own profile through `WebviewBuilder::profile_identifier` (Tauri 2.13+): a `WKWebsiteDataStore` on macOS 14+, a named WebView2 profile on Windows. Windows profiles share one data directory and one browser process, so isolation does not multiply processes.
- The 16-byte id is derived from the service's profile key. That derivation must never change after first use, or every login is lost; the starter pins it with a test.
- Two services that should share a login (for example a second Google property) set the same `profile` key.
- Resetting one service is `AppHandle::remove_profile` for its id after closing its view.
- The app stores no passwords and never reads cookies. Sign-in happens in the service's own page.
- User agent: use the engine's default. If a service on macOS rejects it as an unsupported browser, set a truthful Safari string for that service and record in the M0 result that it was needed. Never claim another engine.

### 5.4 Navigation and popups

- Allow-list match is exact domain or a subdomain of it, https only. `evilnetflix.com` does not match `netflix.com`.
- `navigationPolicy: "log"` allows everything and lists off-list hosts on the Home screen. Use it for M0 so that a too-short list cannot look like a DRM failure. Switch to `"enforce"` in M1 after adding the sign-in hosts you saw.
- On Windows the navigation hook fires for the main frame only. On macOS it fires for every frame, so `enforce` there also blocks third-party iframes. Until the hook can tell frames apart, macOS may need a longer allow-list or to stay on `log`; decide from what M0 shows.
- The navigation hook does not see route changes inside a single-page app. Current location is read from the web view (`webview.url()`) when it is hidden or closed, and stripped before it is kept: no fragment, no user info, and only the query keys the registry lists for that service (`keepQuery`).
- `window.open` (sign-in and payment popups) opens a separate window that inherits the opener's configuration and profile. It matches no capability, so it has no IPC. At most three per service; all closed when the service is.
- Downloads and permission prompts are denied by default (M1).

### 5.5 When a service will not embed

Nothing is assumed acceptable here. Keeping a browser open for entertainment is what this app is meant to end, so the fallback is your decision once M0 has shown what fails.

1. Embedded system web view, if M0 qualifies it.
2. If core services fail to embed: evaluate a legitimately licensed embedded runtime (castLabs Electron, CEF with a licensed CDM). That is a different footprint and a project in itself, so it is considered only on evidence, never by default.
3. `backend: "external"`, with your approval: the rail button opens the service in your default browser, or in a chromeless app window (`--app=URL` on Chromium browsers), and shows an "external browser" badge. Separate login, no control from the hub, no resource reclamation.
4. Mark the service unsupported.

If Netflix, Prime Video and Apple TV all fail to embed, the app's value changes materially; stop and reconsider before M1.

Google is the likely first case: it has refused account sign-in from embedded web views for years. YouTube signed out should work; signed in may need option 3.

### 5.6 One owner for "who may play"

Switching between Netflix and Stremio, SoundCloud and YouTube, native video and a paid service, or music and browsing are all the same question: which engine is allowed to make sound and hold a decoder right now. One Rust module (`playback.rs`, M1) answers it for every engine. Web views and mpv ask it; neither decides alone.

- One foreground session (a service view or mpv) and at most one background audio session.
- Granting the foreground to one engine revokes it from the others first: service views are parked or closed, mpv is stopped.
- "Revoked" means the resource is gone or confirmed silent. For a web view that is a successful close, or on Windows a pause confirmed by WebView2's is-playing-audio state. A script pause alone is a request, not a confirmation.
- Every transition has explicit outcomes: done, failed (state unchanged, error shown), or retrying.

The starter's retire logic and caps are the web-view half of this. mpv joins in M3 through the same interface.

## 6. Stremio

- Use the official `stremio-core` crate (MIT, consumed from git at a pinned commit) behind an adapter module, so its types do not leak through the app. You implement its environment trait: HTTP fetch, storage, time, task execution. That brings account sign-in, library and continue-watching sync.
- `stremio-core` is the only engine that ships. The app replaces Stremio, so account sync, library, installed add-ons and progress are core features. M0 spikes the adapter and audits adapters that already exist before writing one. Add-ons are plain HTTPS + JSON (`/manifest.json`, `/catalog/...`, `/meta/...`, `/stream/...`, `/subtitles/...`), so a few lines of protocol client are fine as a test fixture or diagnostic, never as a second engine to migrate from later.
- React renders models pushed from Rust. It never calls add-ons itself.
- Merge items from different sources only on a verified external id (IMDb, TMDB) and type, never on title similarity.
- The add-on fetcher treats add-ons as untrusted: https only, no loopback, link-local or private addresses unless you approve a local add-on, redirects revalidated, response sizes capped.
- The app ships no add-ons. What you install and stream is your responsibility under your local law.

## 7. Native player

- libmpv, an LGPL build, loaded dynamically. Controls are React; video is a native surface.
- Windows: mpv renders into a child window handle under a transparent shell page. `tauri-plugin-libmpv` (MPL-2.0) does this and is tested on Windows; Stremio Shell NG is the reference for doing it by hand.
- macOS: that plugin is untested there. Stage it. First a separate borderless mpv window positioned over the content rectangle and driven over mpv's JSON IPC socket, which unblocks daily use. Then a layer-backed `NSView` below the web view using mpv's render API. Read Harbor (MIT, Tauri 2 + libmpv on both platforms) before writing any of this; IINA is the deeper reference but is GPL, so learn from it without copying.
- Prefer running mpv as an on-demand helper process, confirmed per OS by the M0 player spike. A decoder crash then cannot take the app down, mpv costs nothing when unused, and ending the process is a clean way to give everything back. On Windows a helper can render into the app's window handle. macOS does not allow one process to draw inside another's window, so a helper there means a separate player window (the first stage above); the in-process render API trades that isolation for embedded video. The command set is the same either way.
- mpv's JSON IPC has no authentication. The control channel is a named pipe (Windows) or a socket in a private directory (macOS) with a per-launch random name and owner-only access, never a TCP port.
- Typed commands only: open (validated source, resume position), pause, seek, volume, speed, select track, stop. No raw mpv command string or option is reachable from the UI. Script and config auto-loading is off in the shipped build.
- Events: state changes immediately; position at about 4 Hz only while playing and visible; each tagged with a session id so stale events are dropped.
- Starting options: `vo=gpu-next`, `hwdec=auto-safe`, `keep-open=yes`. Confirm hardware decode from mpv's `hwdec-current`, not from the option you set. No promise of HDR, Dolby Vision or passthrough until tested on your display and receiver.
- Media keys and OS Now Playing for mpv via the `souvlaki` crate. Service web views publish their own media sessions through the web engine; the hub does not relay them.
- Local files and direct links play through the same path at no extra cost. An indexed local library is out of scope for v1.

## 8. Streaming server

- Direct HTTP and debrid links go straight to mpv. No server.
- Torrent-backed streams need a local HTTP server. Stremio's own `server.js` is proprietary. Use `stremio-native/stream-server` (MIT, Rust; default backend librqbit, optional libtorrent) as a sidecar, started the first time a stream needs it and stopped after it has been idle.
- Binding to `127.0.0.1` keeps other machines out. It does **not** keep out a page running in a local web view, which can send requests to loopback addresses. The server therefore needs its own access control: a random port per launch, a per-session secret in every request, rejection of any request carrying a web `Origin` or an unexpected `Host`, and strict validation of ranges and targets. Whether the upstream server offers this is an M4 audit item; if it does not, run it as a library behind your own listener, or patch it.
- The hub owns its lifetime: started for a stream, stopped when the last stream ends. Bounded disk cache.
- Peer-to-peer is opt-in with a plain warning that it uploads and exposes your IP address.

## 9. "Show me everything"

What works without scraping:

1. **Unified search.** Type a title once. Results come from Stremio metadata, plus TMDB's watch-provider data for your region if you add a TMDB key. A Stremio result plays natively. A service chip opens that service's own search page for the title. Availability is indicative, not proof you are entitled to watch.
2. **Recently opened.** The hub knows which service pages you had open (URL sampled at hide and close, title from the document-title hook). It records them as "opened", never as "watched", and never reads the page.
3. **Watchlist.** A local list keyed by TMDB or IMDb id.
4. **Continue watching.** Real progress exists only for native playback and the Stremio library.

Not possible cleanly: the paid services' own rows, recommendations or progress inside the hub.

## 10. Storage

- SQLite (WAL, foreign keys, migrations) in the app data directory: settings, service state, last URLs, opened-history, watchlist, playback progress. Progress is written at pause, seek, stop and every 15 s, not per tick.
- Artwork in a separate disk cache with an LRU cap (256 MiB to start).
- Hub-owned tokens (Stremio account, TMDB key) in the OS keychain or Credential Manager.
- Web view profiles are managed by the OS web view. The app never copies or parses them.
- Logs are bounded and strip query strings, tokens and home-directory paths.

## 11. Security model

| Boundary | Rule |
|---|---|
| Shell page | Loads only bundled assets. Strict CSP. Never navigates to a remote URL |
| Commands | Declared in `build.rs` (app manifest) so the ACL applies; granted in `capabilities/main.json` to the `main` web view only (later also `overlay`). No `remote` block, ever |
| Service views and popups | Match no capability. Tauri's IPC bootstrap is present in every web view, so isolation is enforced on the Rust side; test it by calling `invoke` from a service view's console and confirming rejection |
| Scripts into service pages | One fixed pause snippet and history back/forward. Nothing is read back. No credential, cookie or DOM access |
| Command surface | Typed ids and enums only. No generic fetch, eval, shell, file path or mpv command |
| Add-on and artwork fetches | Untrusted: scheme, address-range, redirect and size checks |
| Player and server | Player control over a private pipe or socket, never TCP. Server on loopback with a random port and per-session secret, rejecting web-origin requests. Validated sources; no secrets on command lines |
| Supply chain | Locked dependencies, pinned Tauri, licence notices, signed releases if distributed |

## 12. Resource budgets

Targets to measure against, not claims. Always measure the whole process tree (Rust process, web view processes, mpv, server), on the same machine and content as the thing you compare with.

| Metric | Target |
|---|---|
| Cold launch to interactive shell | 2 s or less, p95 |
| Idle, no service open: whole tree | 180 MiB or less; investigate above 250 MiB |
| Idle CPU | 1% of one core or less |
| Switch to a warm service | 300 ms or less, p95 |
| One service playing | About one browser tab of the same site. Not less |
| After a service is destroyed | Tree back near idle within 60 s |
| Native playback overhead vs standalone mpv | 100 MiB or less extra |
| Loaded service views at any moment | 1 visible + 1 warm + 1 background audio, never more |
| Background activity with nothing loaded | No timers, polls or wakeups |
| Battery, GPU decoder use, temperature over a long session | No worse than the same title in the browser |

The saving over a browser comes from having one live site instead of six, no extensions and no tab strip. A playing service costs what a browser tab costs.

## 13. Platform notes

| Topic | macOS | Windows |
|---|---|---|
| Web engine | WKWebView (system WebKit) | WebView2 (Edge Chromium, evergreen) |
| DRM, expected | FairPlay | PlayReady; Widevine unconfirmed |
| Per-service profile | macOS 14+ | WebView2 Runtime 101+ |
| Navigation hook scope | All frames | Main frame |
| Suspend | None; destroy and recreate | `TrySuspend` available |
| Element fullscreen | Enabled by wry | Handle fullscreen change and toggle window fullscreen |
| mpv embed | Separate window, then render API into an NSView | Child window by handle |
| Distribution | Developer ID + notarisation, or build locally | Unsigned builds trigger SmartScreen |

## 14. Risks, in order

| Risk | Likelihood | Response |
|---|---|---|
| A service does not play, or plays at a low resolution, in the embedded web view | Unknown until M0 | Record it. Use the external backend for that service, with your approval |
| Google refuses sign-in in the web view | High | YouTube signed out; external backend for signed-in use |
| libmpv under a web view on macOS | Medium | Separate-window stage first; study Harbor |
| The unstable multi-webview API changes | Medium | Pinned version, one module |
| `stremio-core`'s API differs from what the packs assumed | Medium | M0 spike; thin-client fallback |
| Enforced allow-list breaks a sign-in flow | Medium | `log` mode in M0 reveals the hosts first |
| A service's player ignores the pause request | Medium | Tested in M0; `close` for that service |
| A local web page reaches the streaming server | Real unless designed out | Section 8 access control; test S14 |
| Building on the starter repeats work Harbor already did | Unknown | M0d reuse audit decides the foundation |
| Service terms of use | Know it | Each service runs in its own page with your own account, as in a browser. Keep it that way |
