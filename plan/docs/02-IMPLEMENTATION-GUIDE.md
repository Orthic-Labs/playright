# 02 — Implementation guide

Revision 3 final, 2026-12-04. Built on RightKit. File 05 is the ownership contract: which RightKit package owns what, the mandatory rows, the gaps G1 to G8, the process model and the decisions that are Adrian's. This file is the order of work. The build order still puts the biggest unknowns first and leaves something usable after every milestone. No durations are given.

Nothing in this revision was compiled or run.

## 0. Rules

1. Nothing is "done" because a mock works. A service is supported when a real account played a real protected title on that OS, and the result is written down.
2. Sign in by hand. No scripted passwords, no stored credentials, no test that attacks a real service.
3. When a service stops working after an OS or web view update, record it and fall back. Do not work around the service.
4. **All logic lives in RightKit**, including logic only this app uses (file 05 section 2). The app keeps theme, copy, composition, configuration and journeys.
5. **Reuse before adding.** CutRight, GenRight and ScrapeRight already put a player, a playback owner, an engine framework and a verified-binary pattern into RightKit (file 05 section 4.1). Extend those. Add a crate only for a capability no owner has.
6. **Mandatory set from the first commit**, exact published pins, no path, git, link, workspace or vendored copies.
7. **One gate.** `rightkit-gate --to check|compile|package`, Class A first on the exact commit, the RustRight broker on the Mac and the Dell. No bare `cargo`, no `tauri dev`, no `tauri build`. Compiling, building, pushing where a push triggers CI, publishing and installing need Adrian's express approval (`AGENTS.md`); edits and local commits do not.
8. **Tests are journeys** on the installed package, on real data, under snapshot and restore. No unit tests in the app without Adrian's written approval, no mocks, no seeded data, no test-mode feature.
9. **DevTools are denied in every build.**
10. One module touches the unstable multi-webview API (G1, in `rightkit-tauri-shell`). One module talks to mpv (G4). React never holds business state. Tauri stays on one pinned graph for the suite.

## 1. Prerequisites

- Toolchain from the nearest `rust-toolchain.toml` (the template pins Rust 1.98.0; RightKit itself 1.99.1). Node 20 or newer and the pnpm in the template's `packageManager`. Never npm or npx.
- Mac and Dell: `rustright` and the installed gate. `AGENTS.md`, "Builds and release", has the current procedure for running work on a gate.
- Tauri: the template's graph (its lock resolves 2.12.5; the shell's `wv2-0_39` feature goes with 2.12). Not the starter's 2.13.0 pin (file 05 section 9, item 2).
- macOS 14+, Windows 11 with WebView2.
- From M3: an mpv build as a staged, verified artifact (G4), not `brew install`.
- Before the first build: `docs/rules/rightkit.md`, `docs/rules/release-signing.md` and RustRight's `BROKER-CONTRACT.md`, which this pack's authors could not read.

## 2. Repository shape

```
<app>/                              created by `right-release init` from desktop-app-template
  assets/brand/brand.json           theme source
  src/                              composition, copy, theme only
  src-tauri/                        thin host: Shell::builder, host services, command registration
    capabilities/default.json       main web view only; content web views match nothing
    resources/services.json         the registry (configuration)
  crates/engine/                    registers RightKit command tables; the headless CLI (M22)
  crates/protocol/                  app id, method names, data root
  rightkit-mandatory.json  right-release.config.json  switches.json
  journeys.toml  rightkit-qa.toml  tests/scenarios/
  legal/  docs/compatibility/

rightkit/                           where the logic goes (names are proposals; file 05 section 6)
  crates/rightkit-tauri-shell       G1 embedded content views, G3 overlay
  crates/rightkit-media-services    G2 registry, lifecycle, caps, who may play
  crates/rightkit-playback          G4 mpv backend beside the existing FFmpeg path
  crates/rightkit-stremio           G5
  crates/rightkit-stream-server     G6
  crates/rightkit-media-library     G8 history, watchlist, progress, unified search
  packages/media-ui                 G7 headless transport shared with MediaPlayer and CutRight's NativePlayer
  packages/library-ui               G7 catalogue grids, if LibrarySource fits
```

The starter is not the base. It is the donor for G1 and G2 (file 05 section 8) and a reference for M0.

## 3. M−1 — foundation

No media code yet. The aim is an app that installs, passes Class A, and has its decisions made.

1. Get Adrian's rulings (file 05 section 10): name and repository, visibility and distribution, mandatory-row applicability, crate names, in-process libmpv, `stremio-core` vendoring, and the M0a build order.
2. Create the app: "Create a new app" in `desktop-app-template/README.md`. Copy, `right-release init --name ... --id ...`, `pnpm install`, `pnpm release:doctor`. Registering the repository on each host needs a person with administrator rights.
3. Move every `rightkit-*` and `@rightkit/*` pin to the published version (file 05 section 3). `rightkit-tauri-shell` in particular: its changelog lists `content_webview` (#963) under 0.7.3, after the template's `=0.7.0`.
4. Declare the desktop profile and the M22 role in `rightkit-mandatory.json`. Keep licensing wired and disabled.
5. Put the engine on `rightkit-engine-host`: one `CommandRegistry`, served to the window and as the CLI.
6. File G1 to G8 as RightKit issues with the names Adrian ratified.
7. Ask the RightKit owner which QA build route is current (file 05 section 1, third conflict).
8. `rightkit-gate --to check` green on the exact commit. Prepare the GC-A36 packet for the first compile.

**Exit:** rulings recorded; app instantiated; pins admitted by `right-release doctor`; Class A green; gaps filed. No exception without Adrian's quoted words.

## 4. M0 — find out what actually works

The release blocker. The spikes are independent; run them on both machines.

### M0a. Services: DRM and sign-in

**Build order.** This uses `content_webview::open`, which exists today: each service opens as its own content window with a profile slot. That is not the final layout, but DRM and sign-in depend on the web view, its profile and the shell's hardening, not on where the view is parented, and this tests the hardening the app will ship with. It answers the biggest unknown before G1 and G2 are written. The alternative, porting the starter's lifecycle into RightKit first, spends that work before knowing whether any service plays. The few lines that build one `ContentWebviewSpec` per registry entry are throwaway host wiring, deleted when G2 lands.

1. `rightkit-gate --to check`, then `--to package --platform mac` and `--platform win` on the native hosts. Install the exact sealed package. Record its SHA-256, the commit and the host.
2. Open the DRM check entry and note the key systems the web view reports. Context, not a result.
3. For each service: open it, sign in by hand, play a real protected title (not a trailer) for 20 minutes. Fill in the matrix in file 04 and save one JSON per platform and service from `templates/compatibility-result.json` into `docs/compatibility/`.
4. Play the same title in Safari or Edge on the same machine as the control. Note the resolution each gets.
5. Allow-lists: `allowed_origins` is exact origins and there is no log mode yet. An off-list top-level navigation leaves for the system browser, which you will see. When that happens during sign-in, add the origin and retry, so a short list is not recorded as a DRM failure. Popups need their origin in `popup_origin`.
6. Profiles on Windows: record the process count and whole-tree memory with one service open and with three (file 05 section 6, point 3).
7. Quit and relaunch. Still signed in?
8. IPC isolation. DevTools are denied, so the console check of revision 2 cannot be run. Two things replace it: `ContentWebviewSpec::validate` refuses any capability that grants a content view permissions, and a registry entry of kind `test` pointing at a static page you host calls `window.__TAURI_INTERNALS__.invoke('list_services')` and prints the outcome on the page. It must show a rejection, from the view and from a popup it opens.
9. macOS only, for a service that shows an "unsupported browser" page: there is no user agent setting on `ContentWebviewSpec` today. Record the failure; the override is part of G1.

Moved to M1, because they need G1 and G2: the switch-away pause test, the background-audio test, the caps after rapid switching, and the flash check.

Decision rules:

- A service that passes stays `embedded`.
- A service that fails for DRM or sign-in: stop and decide, in the order of file 01 section 5.5. Nothing is applied for you.
- A region or entitlement error is recorded as that, not as a DRM failure.
- If nothing protected plays on one OS, or the services you care most about all fail, stop and re-plan before any RightKit gap is built.

### M0b. Native player

A spike of G4's helper route, with no web content. RightKit keeps spikes and their evidence under `spikes/`; where this one lives is Adrian's call.

1. Read Harbor's player code (MIT) and Stremio Shell NG for Windows window-handle embedding. Read CutRight's `NativePlayer` contract in `@rightkit/video-ui` for the session shape.
2. mpv as a child under `rightkit-child-process`, driven over JSON IPC on a private named pipe or socket with a random per-launch name. Windows: render into a child window handle under a transparent page. macOS: its own borderless window. This is the only route that needs no licence ruling.
3. Kill the helper mid-playback. The app survives and no process is left.
4. Play your own real files. Record `hwdec-current`, dropped frames, CPU and GPU. Resize, DPI change, fullscreen, second monitor, sleep and wake, 50 start/stop cycles.
5. Compare with standalone mpv from the same build.
6. Only if the helper route fails a test: write up what in-process libmpv would buy and take it to Adrian with the LGPL point.

Output: a decision note per OS with the numbers, and the mpv build (source, flags, licence) proposed for the artifact catalogue.

### M0c. Stremio core

1. Settle sourcing first (file 05 section 6, point 2).
2. Pin a commit. Read its `Cargo.toml`, runtime module and docs at that commit.
3. Read the adapters that exist (Stremio Native's `core-env`, `stremio-core-web`, StremioX if it exists). GPL code is for reading only and none of it goes into RightKit.
4. Implement the environment trait far enough to load Cinemeta's manifest and one catalogue page, with HTTP on `rightkit-http`. Note whether the trait needs futures and therefore the `async` feature.
5. If it is slow going, the answer is more time or borrowing an adapter's approach, not a second engine.

### M0d. Reuse audit

The foundation is not open: RightKit is the base. What remains is which Harbor subsystems are worth porting into G4, by file, at a pinned commit, with their MIT notices. Its Stremio layer runs on its own `harbor-core` and stays a reference.

**M0 exit:** matrix filled for both platforms including explicit failures; Windows profile cost measured; player route chosen per OS; `stremio-core` sourcing and adapter effort known; reuse list written; your decision on any service that failed.

## 5. M1 — the shell

Deliverable: you can stop using the browser for the services that passed M0.

RightKit work first (G1, G2, G3, the cards in G7, the store in G8), published through CI. Then the app moves its pins and composes.

| Revision 2 item | Owner now |
|---|---|
| Rail, top bar, Home | App composition over `@rightkit/react-shell`; service cards from G7 |
| Lazy child web views, per-service profiles, popups | G1 |
| Background policies, caps, eviction, serialised lifecycle, close retry, URL stripping, registry validation | G2 |
| `navigationPolicy: "enforce"`, and the log mode | G1. The macOS all-frames caveat of file 01 section 5.4 still applies |
| `store.rs` | G8 on `rightkit-db`; settings on `rightkit-app-settings` |
| `playback.rs` coordinator | G2, with the rules of file 05 section 7 |
| Confirmed pause on Windows | G1 |
| Opened-history | G1 hooks, G8 records |
| Overlay web view for the palette | G3 |
| App-wide shortcuts | react-shell's registry; G1 forwards accelerators from a focused content view; `rightkit-hotkeys` registration only while the window is focused |
| Immersive mode | G1 bounds plus app composition |
| Downloads and permission prompts denied | G1 |
| Profile reset | G1, with a react-shell confirm dialog |
| Background audio release, tray "stop music" | G1 signal, G2 rule, `rightkit-tauri-shell` tray |
| Memory-pressure eviction | G2 rule; signal from `rightkit-system-monitor` |
| Windows `TrySuspend` | `rightkit-tauri-shell` `idle` already wraps hide-then-suspend; extend to content views only if measurements ask for a warm time of minutes |
| Measure reload time against memory held | `rightkit-system-monitor`; recorded as the installed-scope measurement the held-resource crates need |

Acceptance. Journeys (file 04 section 7, RK04 to RK08) cover what a runner can drive. These stay owner-observed:

- [ ] Sign in to each service, quit, relaunch: still signed in.
- [ ] Switching away stops video audio within a second, or the view is closed.
- [ ] SoundCloud keeps playing on Home and is silent within a second of Netflix opening.
- [ ] No flash of the old service over the new one when switching.
- [ ] Sign-in popups complete and close.
- [ ] Page fullscreen fills the screen; Escape restores the chrome.
- [ ] Whole-tree memory with one service playing is about one browser tab; after everything is closed it returns near idle.

The QA snapshot (`[snapshot]` in `rightkit-qa.toml`) must cover the web view profile folders, or a journey can cost you your sign-ins.

## 6. M2 — Stremio home

Deliverable: Netflix-style home, detail pages, stream lists. Playback may hand off to an external mpv window until M3.

- G5 in the engine: list catalogues, page a catalogue, get detail, get streams, account, library, progress. React subscribes to models pushed from the engine; it never fetches.
- Add-on fetcher on `rightkit-http`: https only. The default address policy denies loopback, RFC 1918 and link-local addresses on every request and redirect hop, and link-local and cloud-metadata addresses can never be allowed, even for an approved local add-on. Body size caps; bounded concurrency (start with 4); superseded searches cancelled with `CancelToken` and dropped by request id.
- Cinemeta installed by default. No other add-on ships.
- UI from G7, composed and themed by the app. Trailers and previews the web view can play use `MediaPlayer` as it is. Artwork through `rightkit-cache`.
- Detail: a stream is a direct URL (play), an info-hash (needs M4) or an external URL (open in the matching service or browser). Unsupported kinds say why.

Acceptance (RK09): a journey browses Cinemeta, opens a detail page and lists streams on the installed app; one failing add-on does not blank the page; a superseded search never overwrites a newer one. The hostile-input cases of file 04 (S08 to S10) are properties of the fetcher, proved in the RightKit crate under RightKit's own test rules, not with mocks in the app.

## 7. M3 — native player

Deliverable: Stremio direct streams and local files play in the hub with native quality.

- G4 behind its typed command set. The supervisor starts the helper on first play, owns the control channel, restarts it after a crash and ends it when playback stops.
- Local files are named by `SourceId` from `rightkit-playback`'s `SourceRegistry`. The UI never supplies a path.
- The player registers with G2's coordinator: native playback waits for confirmed revoke of every service view; opening a service waits for confirmed mpv stop.
- Window transparency arrives here: `WindowSpec.transparent` in `rightkit-tauri-shell`, and on macOS the `macos-private-api` setting. Transparent only on the player route.
- One throttled player-state event (about 4 Hz) with a session id.
- Transport controls from G7's headless transport in `@rightkit/media-ui`; hide after 3 s idle along with the cursor.
- `rightkit-now-playing` for media keys and Now Playing (`Source::Native`; on Windows pass the top-level window handle). Service views publish their own media sessions; the hub registers nothing for them.
- `rightkit-power`: pause on `Suspending`, recover on `Resumed`, hold keep-awake while playing.
- Progress saved at pause, seek, stop and every 15 s (G8), and reported to the Stremio library.
- If mpv is missing or fails, the fallback for a local file is `rightkit-playback`'s compatibility copy played in `MediaPlayer`, said plainly in the UI.
- macOS ships the separate-window stage. An embedded view through the render API is in-process libmpv and waits on the ruling.

Acceptance, owner-observed with your own files: 4K HEVC 10-bit MKV with DTS and PGS subtitles plays with hardware decode confirmed by `hwdec-current`; seeking an HTTP source is responsive; media keys work. Journeys (RK10, RK11): 50 start/stop cycles leave no orphan process; a forced quit resumes from the last checkpoint.

## 8. M4 — streaming server and Stremio account

- G6: the server binary staged per target with `right-release stage-sidecar`, signed with the app, started the first time a stream has an info-hash, health-checked, stopped on exit and after 10 idle minutes.
- Audit its access control before bundling, against file 05 section 7. If it cannot meet that, run it as a library behind your own listener or patch it.
- Cache size and location in Settings. First use shows the peer-to-peer warning and needs opt-in.
- The Stremio account key goes in `rightkit-credentials`. Service web view cookies are never read.

Acceptance (RK12): direct links never start the server; range and seek are correct on a real public-domain torrent; stopping playback cancels the transfer and ends the server; nothing listens off loopback; a request from the test page inside a service view is refused; the cache stays under its cap.

## 9. M5 — unified mode

- Search in G8: Stremio metadata, plus TMDB watch providers for your region if a TMDB key is set. Confirm TMDB's attribution terms and the provider ids in the registry first. Merge by id only.
- A Stremio result plays natively; a service chip asks G2 to open that service's search for the title.
- Home rows: Continue Watching (native and Stremio only), Recently Opened, Watchlist.
- Settings sections composed from `@rightkit/settings-ui`.
- Tray through `rightkit-tauri-shell`: play/pause, current title, stop background audio, quit.

## 10. M6 — release

Read `docs/rules/release-signing.md` first.

- Class A, compile, package through the gate on the selected commit. Install the exact sealed package on a clean machine.
- `right-release qa --stage installed` outside the gate. The receipt binds the package SHA-256, the journey-list SHA-256 and the session record, and is required before upload or publish (GATE-CONTRACT NN-18).
- `right-release upload` is build-free and needs an explicit patch or update tier. No changed bytes between QA and upload.
- `distribution.provider` is explicit: R2 for a private product (the template ships `r2-rightapps`), `github-releases` for a public one. Private repositories use no GitHub Actions.
- Signing and notarisation use the provisioned native-host signers. Never run a browser login, `az login` or signing setup. Installer formats come from the template's recipes, not from an assumption.
- Sidecars (engine, mpv helper, streaming server) are declared in `right-release.config.json` and staged by `right-release stage-sidecar`.
- CSP: `right-release` refuses `devtools` in a release build, so revision 2's "build once with devtools" is out. Report `securitypolicyviolation` events through `@rightkit/logs` renderer events instead (a suggestion; not checked against that package).
- Licences: Tauri MIT/Apache-2.0; stremio-core MIT; stream-server MIT; mpv LGPL, shipped as a separate process with notices and source offer staged as `rightkit-ffmpeg` does. The release legal contract refuses a missing third-party notice. No code from stremio-web (GPL-2.0), IINA or Stremio Native (GPL-3.0). No service logos without permission.
- Record the installed-scope runtime measurements (file 04 section 5) for the whole process tree.

## 11. Command surface

Typed ids and enums only. One registry per process; the tables are logical names, not a second protocol.

Shell-hosted (window-bound), handlers from G2 and G4, registered through `rightkit_tauri_shell::handler![...]`, granted to the `main` web view only:

| Command | Request | Result |
|---|---|---|
| `list_services` | none | registry view |
| `service_states` | none | status per service |
| `open_service` | service id | `embedded` or `external` |
| `show_home` | none | none |
| `close_service` | service id | none |
| `service_action` | service id, `back` / `forward` / `reload` / `home` | none |
| `search_service` | service id, query (1 to 200 chars) | none |
| `open_externally` | service id | none |
| `reset_service_profile` (M1) | service id | none |
| `play`, `control_playback`, `stop_playback` (M3) | stream candidate id or `SourceId`; typed action | none |

Events: `service-states`, `player-state`.

Engine registry (`rightkit-engine-host`), served to the window through the supervisor and as the headless CLI:

| Milestone | Commands | Events |
|---|---|---|
| M1 | `get_settings`, `update_settings`, `recent_opened` | none |
| M2 | `list_catalogs`, `catalog_page`, `search_catalog` (with request id), `get_media`, `resolve_streams`, `install_addon`, `remove_addon` | `catalog-delta` |
| M5 | `unified_search`, `watchlist_add`, `watchlist_remove` | none |

A window-bound action asked for with the GUI closed answers `GUI_REQUIRED`. Never add, on either surface: a command that takes a URL to fetch, a script to evaluate, a file path from the UI, or an mpv command string.

## 12. Working with a coding agent

- RightKit's `AGENTS.md` applies: `main` in the primary checkout, no branches or worktrees; one owner per file; pnpm only; no compile, build, CI push, publish or install without Adrian's express approval; an approval request carries the full Class A output for the exact commit.
- Give it one gap or one milestone at a time, with files 01, 02, 04 and 05. RightKit gaps land, are qualified by CI and published first; the app then moves its pins by hand.
- Good first prompt: "Read RightKit's APP-BOUNDARY, mandatory set and gate contract, then file 05. Do M−1 steps 2 to 5: instantiate the app from `desktop-app-template`, move the pins, run `pnpm release:doctor` and `rightkit-gate --to check`, and report every row. Do not compile."
- The agent cannot sign in to your accounts or judge video quality. You fill in the M0 matrix and the owner-observed rows.
- Ask for the journey receipt and the checklist results, not for "it works".
