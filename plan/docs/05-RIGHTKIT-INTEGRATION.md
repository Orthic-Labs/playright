# 05 — RightKit ownership and integration contract

Revision 3 final, 2026-12-04. Normative for implementation: where it conflicts with files 01, 03, 04 or the starter, this file and file 02 win. It merges two independent RightKit passes over revision 2 (Claude's and GPT's); file 00 section 9 records what was taken from each and what was rejected.

## 1. Basis

- Read from a clone of `bogusyogi/rightkit` at commit `f3bef21341337ba8b1e805bf6b9d686ba2523d63` (2026-12-04). Every crate, package, version, path and line reference below was checked against that clone. **Nothing was compiled or run**, in RightKit or in this pack.
- Read: `README.md`, `AGENTS.md`, `INDEX.md`, `docs/APP-BOUNDARY.md`, `docs/GATE-CONTRACT.md` (rules table, Step 1C amendments, section 1A), `docs/E2E-TESTING-STANDARD.md`, `docs/RUNTIME-BUDGETS.md`, `docs/CRATE-DECLARATIONS.md`, `packages/release/ownership-mandatory-set.json` and `.mjs`, `rightkit-ownership.json`, `devtools-policy.json`, `deny.toml`, `desktop-app-template/`, and the READMEs or sources of the crates named here.
- Not read, because they live outside the repository: `docs/rules/rightkit.md`, `docs/rules/release-signing.md`, `docs/RIGHTKIT-SHARED-PACKAGES.md`, RustRight's `BROKER-CONTRACT.md`, and the app repositories (CutRight, GenRight, ScrapeRight). Read the first four before the first build.
- Conflicts seen in RightKit itself. Do not resolve them by guessing:
  - The README says the repository is private; GitHub reports it public.
  - `desktop-app-template` pins trail `INDEX.md` (for example `rightkit-tauri-shell =0.7.0` against 0.8.14 published), and its README names `pnpm dev:build:*` scripts its `package.json` does not define.
  - `docs/E2E-TESTING-STANDARD.md` and the template's `journeys.toml` describe a `qa-native` dev build; GATE-CONTRACT's Step 1C amendments say the gate ends at package and builds no `qa-native`. Ask the RightKit owner which QA build route is current.
- **Assumption to confirm.** RightKit already names a planned app, PlayRight, with this shape: "PlayRight service windows" (`docs/plans/2026-10-24-foundation-work-items.md`, item 10), "PlayRight's native player" (`crates/rightkit-now-playing/README.md`), "PlayRight pause on sleep" (`crates/rightkit-power/README.md`). This pack treats the hub as that app.

## 2. The boundary

`docs/APP-BOUNDARY.md` (locked 2026-11-16) puts all logic in RightKit, including logic only one app uses. Revision 2's rule ("split a crate out only when it gains a second consumer") is void.

**The app repository holds:** theme and brand assets; copy; composition (pages, rail order, onboarding steps, Settings sections); configuration it passes to RightKit, including `services.json`; declared exceptions; journey tests; `docs/compatibility/` results; a thin `src-tauri` host and the `crates/engine` entry point that registers RightKit command tables, as `desktop-app-template` does.

**RightKit holds:** every state machine, data handler, engine command and business rule. A RightKit component has no product name, no hard-coded colours or fonts, takes all text as labels, and can be restyled by the app. When a mandatory package lacks something, the generic piece is added to that package; it is never wrapped in an app-shaped one.

## 3. Mandatory packages: every desktop row

The catalogue has 21 enforced desktop rows (M1 to M20, M22), four pending rows (M21, M23, M24, M25) and two draft amendments. The hub is a new desktop app and owes every row unless Adrian ratifies an exception; it does not inherit Ember's or ViewRight's.

Versions are `catalogue minimum → published` (`INDEX.md` at `f3bef21`). The gap between the two is not a blocker: the checker treats the minimum as a floor (`ownership-mandatory-set.mjs:190-204`, status `below-required`), and has a separate `not-on-registry` status. Pin the published version exactly, never a staged-only one, and let the `rightkit-registry` row of `right-release doctor` confirm it.

| Row | Owner(s), minimum → published | What the hub uses it for |
|---|---|---|
| M1 Window host | `rightkit-tauri-shell` 0.4.0 → 0.8.14; `rightkit-device` 0.3.0 → 0.5.2; `@rightkit/tauri` 0.2.3 → 0.4.7 | Main window, web view hardening, window state, single instance, tray, navigation and popup policy, hand-off to the system browser, DevTools policy, `content_webview` for service views and sign-in popups, `idle` for WebView2 `TrySuspend` |
| M2 App frame | `@rightkit/react-shell` 0.7.1 → 0.7.10; `@rightkit/platform-ui` 0.4.0 → 0.4.5; `@rightkit/theme` 0.3.1 → 0.3.4 (0.3.5 staged only) | Rail and title bar, command palette, shortcut registry and help, toasts, dialogs; brand tokens |
| M3 Engine supervision | `rightkit-job-queue` 0.4.0 → 0.6.2; `rightkit-child-process` 0.5.2 → 0.5.17 | One engine sidecar, started on demand: restart budget, per-call deadline, no replay |
| M4 Window/CLI protocol | `rightkit-job-queue`; `rightkit-sidecar` 0.3.0 → 0.3.4 | One command table served to the window and as the headless CLI. No second app protocol |
| M5 Other child processes | `rightkit-child-process` | mpv helper and streaming server: owned tree, staged kill, health, no orphans |
| M6 Data location | `rightkit-daemon` 0.3.0 → 0.9.5 | One data root for shell and engine; no working-directory fallback |
| M7 Local services | `rightkit-daemon` | The control door `right-ctl` reaches. The stream-byte listener is separate (section 7) |
| M8 Safe file writes | `rightkit-fs` 0.4.4 → 0.5.3 | Atomic state writes, profile folders, owner-only files for control channels |
| M9 Database | `rightkit-db` 0.5.0 → 0.5.11 | SQLite store. Use its re-export (`rightkit_db::rusqlite`), not a second `rusqlite` |
| M10 Settings | `rightkit-app-settings` 0.2.4 → 0.4.5; `@rightkit/settings-ui` 0.7.0 → 0.7.9 | Service order and visibility, warm time, start screen, region, player and server options |
| M11 Secrets | `rightkit-credentials` 0.4.2 → 0.5.12 | Stremio account key, TMDB key. Service passwords and cookies stay in the service's own web view and are never read |
| M12 Licence/device | `rightkit-license` 0.2.3 → 0.3.6; `rightkit-device`; `@rightkit/license` 0.2.1 → 0.3.6 | Declared and wired as the template does, `mode: disabled`, until Adrian rules. Separate from every streaming account |
| M13 Pro entitlement | `rightkit-license` | Native check for any future paid capability. No tier is invented here |
| M14 Legal/onboarding | `@rightkit/legal` 0.6.1 → 0.6.4; `@rightkit/legal-ui` 0.4.0 → 0.4.2; `@rightkit/onboarding` 0.6.1 → 0.6.12 | First-run agreement and receipt. The peer-to-peer warning and opt-in is a separate consent step |
| M15 Logging | `rightkit-logs` 0.3.3 → 0.4.5; `@rightkit/logs` 0.1.6 → 0.1.7 | Bounded, redacted logs. No content, credentials or signed URLs |
| M16 Crash reporting | `rightkit-crash` 0.3.3 → 0.4.4 | Installed first in shell and engine |
| M17 HTTP | `rightkit-http` 0.3.6 → 0.4.1 | Add-on, Stremio and TMDB requests, artwork: address policy on every hop, redirect allow-list, bounded bodies, cancellation. Never a proxy for DRM traffic |
| M18 Updates | `@rightkit/app-update` 0.4.1 → 0.4.8 | Update tiers; endpoint and key come from the suite |
| M19 Release tooling | `@rightkit/release` 0.4.1 → 0.6.96 (0.6.97 staged only) | `rightkit-gate`, `right-release` (doctor, build, upload, `stage-sidecar`, legal, QA receipt) |
| M20 QA | `rightkit-qa` 0.7.0 → 0.10.22 (0.10.23 staged only); `@rightkit/qa` 0.5.1 → 0.7.0; `@rightkit/qa-chrome` 0.1.8 → 0.1.12 | Journeys on the installed build, snapshot and restore, hashed evidence |
| M22 Agent surface | `rightkit-agent-tools` 0.2.0 → 0.4.4 | Headless CLI in the release artifact, role `host`, callable by `right-ctl` with the GUI closed (rightkit#994) |
| M21, M23, M24, M25 | Pending, never fail yet | No test-mode feature (M21). `switches.json` (M23) and `journeys.toml` (M25) are already in the template |

Draft amendments, not enforced: v2.1 adds `@rightkit/tauri-shell` (0.1.1 → 0.1.4) to M1; v2.2 adds `rightkit-roots` (0.2.0 → 0.3.0) to M6. The template already uses the first.

## 4. Existing RightKit owners to reuse

### 4.1 What CutRight, GenRight and ScrapeRight already put here

The hub is the fourth media app, so the rule is: extend what those three extracted, and add nothing parallel. Their app repositories were not readable for this pack; this is what is in RightKit.

| From | In RightKit as | The hub reuses | The hub does not reuse |
|---|---|---|---|
| ScrapeRight | `rightkit-playback` 0.3.2 (extracted from its `playback.rs`): `SourceRegistry`, `SourceId`, `PlaybackRegistry`, `compatibility_copy` | `SourceRegistry` / `SourceId` as the file grant: the UI names a registered file by id and never supplies a raw path. The crate is the existing `media-playback` owner, so the mpv backend goes here (section 6, G4) | The FFmpeg remux as the main path. It is the fallback when mpv is unavailable |
| ScrapeRight, and used by all three | `@rightkit/media-ui` 0.3.6 `MediaPlayer` (870 lines; already the player inside `@rightkit/library-ui`, `@rightkit/media-gen-ui` and `@rightkit/video-ui`) | The control bar, labels, icons, speeds, captions track and error card. As it is, for anything the web view can play itself (trailers, previews, plain MP4 and audio). For mpv, its controls are split out as a headless transport (G7) | A hidden second media element behind native video |
| CutRight | `@rightkit/video-ui` `NativePlayer` and its `VideoPlaybackHost` contract (`open`, `close`, `status`, `control`, `frame`, `setGain`) | The contract's shape for a host-driven native session, and its control UI folded into the same headless transport, so CutRight's preview, `MediaPlayer` and mpv share one control bar | Its frame path. It decodes in Rust and sends RGBA frames over IPC to a canvas, which file 01 section 2 rules out for watching |
| GenRight | `rightkit-engine-host` 0.2.1 (built from `genright-engine`): `EngineSpec`, `CommandRegistry`, CLI and stdio dispatch, contract and TypeScript export | The hub engine's framework and its typed bridge | — |
| GenRight, ScrapeRight | `@rightkit/media-gen-ui` `Gallery`; `@rightkit/library-ui` `LibraryScreen` over a host-supplied `LibrarySource`; `MediaThumbnail` | Evaluate these for poster grids and the watchlist before writing a catalogue grid | ScrapeRight's queue screens, GenRight's pages |
| All three | `rightkit-ffmpeg` 0.3.5: verified artifact catalogue, LGPL builds shipped as separate processes, notices and source offer | The same pattern for the mpv and streaming-server binaries | A second FFmpeg |

### 4.2 Other owners

| Owner (published) | Use | Limit |
|---|---|---|
| `rightkit-tauri-shell` `content_webview` | `ContentWebviewSpec`, `ContentProfile`, origin and popup rules, no-IPC validation, DevTools registration | Opens separate windows today, not child views (G1). `allowed_origins` is exact origins. No log mode, no user agent setting |
| `rightkit-now-playing` 0.1.0 | Media keys and Now Playing for mpv (`Source::Native`). Its one-owner rule is file 01 section 7's rule | Its README says it was written against the `souvlaki` docs and never run on a device, and says "not yet published" while `INDEX.md` records 0.1.0 |
| `rightkit-power` 0.1.0 | Pause on sleep, recover on resume, keep the computer awake during native playback | Reports events; policy is the hub's |
| `rightkit-cache` 0.2.5 | Artwork and metadata: `DiskCache` with a hard cap and `get_or_fetch` | Not a torrent piece cache |
| `rightkit-sidecar` 0.3.4 | Bounded newline-delimited JSON: the wire format of mpv's JSON IPC | Transport only |
| `rightkit-system-monitor` 0.3.3, `rightkit-bench` 0.2.1 | Process groups, per-process footprint, memory pressure; timing percentiles | — |
| `rightkit-hotkeys` 0.1.8 | Chord parsing and conflict checks; registration only while the window is focused | No low-level hooks and no always-on global capture for this app |
| `@rightkit/react-shell` palette, `rightkit-overlay` 0.2.4 | Palette, shortcuts, placement maths | HTML cannot draw over a child web view (G3). `OverlayHost` is for panels that never take focus |
| `rightkit-doctor` 0.2.0 | Optional: engine doctor rows (binaries present and verified, folders writable) | — |

**Do not adopt for this app:** `rightkit-media-control` (it pauses *other apps'* players while a host records; it is neither the hub's coordinator nor a media-session publisher), `rightkit-web-session` and `rightkit-browser` (agent-driven Chromium, a different capability with no platform DRM), `rightkit-media-fetch`, `rightkit-web-extract`, `rightkit-media-gen`, `rightkit-media-pipeline` (download, extraction and generation are not the approved streaming path).

## 5. Third-party dependencies revision 2 planned

| Planned | Use instead | Fingerprinted in `rightkit-ownership.json` |
|---|---|---|
| `rusqlite` | `rightkit-db` | yes |
| `reqwest` | `rightkit-http` (`AsyncClient` behind feature `async`) | yes |
| `tauri-plugin-global-shortcut` | react-shell registry, `rightkit-hotkeys` | yes |
| `keyring` or similar | `rightkit-credentials` | yes |
| `tauri-plugin-single-instance`, `-window-state`, `-notification`, `-autostart` | `rightkit-tauri-shell` | yes |
| `souvlaki` | `rightkit-now-playing` | no |
| `tauri-plugin-opener` | `rightkit-tauri-shell` `external_link` (`AllowlistOpener`) | no |
| `stremio-core` from git | Not allowed as written (G5) | n/a |
| `tauri-plugin-libmpv`, in-process libmpv | Needs a ruling (G4) | n/a |

## 6. What RightKit lacks: the work to add there

No `mpv`, `stremio` or child web view code exists at `f3bef21`. Each row is one RightKit issue. Names are proposals to ratify. Each new crate carries what existing ones do (`crates/rightkit-now-playing` is a small example): `rightkit-ownership.json`, a `ci/consumers/<crate>` consumer, and the runtime-budget class `right-release publish cargo` requires (`docs/RUNTIME-BUDGETS.md`; these would be `held-resource`). It is published through CI before the app pins it.

| ID | Gap | Goes in | From |
|---|---|---|---|
| G1 | **Embedded content web views.** The same spec as a child of the main window: bounds, show, hide, close; URL read-back at hide and close; title-changed hook; deny for downloads and permission prompts; a fixed "request media pause" call; the Windows is-playing-audio read; per-view user agent; profile removal; a log mode that records off-list hosts; domain-and-subdomain matching beside exact origins; forwarding of app accelerators from a focused content view | `rightkit-tauri-shell` (M1, feature `viewer`) | M1 |
| G2 | **Service hub core.** Registry validation, lifecycle (absent, active, warm, background), hard caps, deadline-driven eviction, serialised operations, close-failure retry, URL stripping, popup bookkeeping, and the one owner of "who may play" across web views and the native player. A pure transition model over host traits, with a thin UI-thread adapter | New crate, proposed `rightkit-media-services` | M1 |
| G3 | **Focusable overlay above embedded content**, for the palette and toasts | `rightkit-tauri-shell`, rendered by `@rightkit/react-shell` | M1 |
| G4 | **Native player.** mpv as a supervised helper (`rightkit-child-process` `OwnedCommand`), JSON IPC on a private pipe or socket (`rightkit-sidecar`, `rightkit-fs`), the typed command set of file 01 section 7, throttled state with session ids, Windows child-window embed, macOS separate window. Plus a verified mpv artifact catalogue and a `stage-sidecar` kind, after `rightkit-ffmpeg` | A feature-gated backend in `rightkit-playback`, the existing `media-playback` owner. A separate crate only if the RightKit owner wants one for dependency or licence reasons | M0b, M3 |
| G5 | **Stremio engine.** Adapter over `stremio-core`, add-on fetcher on `rightkit-http`, account, library and progress sync, typed stream candidates | New crate, proposed `rightkit-stremio` (and `rightkit-stremio-core` if vendored) | M0c, M2 |
| G6 | **Streaming server.** `stremio-native/stream-server` as an on-demand sidecar: authorised info-hash, scoped range lease, cancellation, idle stop | New crate, proposed `rightkit-stream-server` | M4 |
| G7 | **Shared transport and catalogue UI.** A headless transport in `@rightkit/media-ui` driven by host state, used by `MediaPlayer`, CutRight's `NativePlayer` and mpv alike. Service state cards and hooks. Catalogue hero, virtualised rows and detail, built on `LibrarySource` or `Gallery` if they fit | `@rightkit/media-ui`; `@rightkit/library-ui`. A new neutral package only if neither fits | M1 to M3 |
| G8 | **Hub domain.** Canonical media ids, opened-history, watchlist, progress, unified search over Stremio and TMDB, on `rightkit-db` | New crate, proposed `rightkit-media-library`. Not the existing `rightkit-library`, which is the local artifact library ScrapeRight uses | M1 to M5 |

Three points that change the plan:

1. **LGPL.** `deny.toml` fails LGPL crates and says LGPL ffmpeg "ships only as a separate sidecar process, never linked". The mpv helper route matches that. In-process libmpv (`tauri-plugin-libmpv` on Windows, the render API on macOS) links LGPL code and needs Adrian's ruling first. Until then macOS ships the separate-window stage.
2. **`stremio-core` sourcing.** `deny.toml` has `unknown-git = "deny"` and allows only the crates.io registry, and a crate published to crates.io cannot carry a git dependency. File 03 says `stremio-core` is consumed from git. A web search found no official crates.io release (search only; check crates.io). If there is none, vendor it under its MIT licence and publish it as a RightKit crate, as `rightkit-tts-qwen` does for `qts`.
3. **Profiles on Windows.** `ContentProfile` gives each slot its own `data_directory` (and a `data_store_identifier` on macOS 14+). A separate data directory is a separate WebView2 environment, with its own browser processes. Revision 2 assumed named profiles in one environment through Tauri 2.13's `profile_identifier`. M0a measures the cost; the mechanism is a G1 design item.

## 7. Process model and trust boundaries

- **Shell process.** The mandatory Tauri shell, the trusted local page, and everything bound to the window: service views, popups, the overlay, the mpv surface and its helper. Content views and popups match no capability and get no IPC, no engine bridge, no credential access and no QA port.
- **Engine process.** Started on first need through M3: the store's single writer, Stremio, add-on fetches, search, watchlist, progress, and the streaming server's supervision. The headless CLI serves the same registry. With the GUI closed, catalogue, search and watchlist work; a command that needs a window answers with an explicit `GUI_REQUIRED` error (to add; the name is a proposal). No headless DRM playback is claimed.
- **Who may play.** One coordinator, in `rightkit-media-services`, in the shell process. It sits there because every confirmation it waits for arrives there (a view closed, WebView2's audio state, the mpv helper stopped), and because switching between two services must not need the engine running. The engine asks it for a grant before native playback. Rules: one grant per playback generation; the previous owner is revoked and confirmed silent or closed before the next audible grant; a timeout is a typed failure and no new grant; acknowledgements from a stale generation are dropped. A new view may be shown before the old one is retired only while it is silent; where the platform cannot guarantee that, retire first. Native and service playback never share frames or cookies.
- **mpv helper.** Private per-launch pipe or socket with owner-only access, never TCP. A verified absolute binary. Typed commands and an opaque stream candidate or `SourceId` only: no mpv option or command string, no script, no secret URL in logs or argv, config and script auto-load off. Restrict the protocols mpv may open.
- **Streaming server.** Not on the daemon control channel. Loopback only, random port, a high-entropy lease per stream, exact method, path and `Host` checks, any request carrying a web `Origin` refused, no CORS, no directory access. The lease never reaches logs, cookies or the page. Consent before any peer-to-peer transfer. It exits when its last lease is revoked.
- **Resources.** No permanent engine, no always-on torrent worker, no second database writer. Budgets in file 01 section 12 apply to the whole tree: shell, engine, web view processes, mpv, server.

## 8. Starter extraction map

| Starter path | Destination |
|---|---|
| `src-tauri/src/registry.rs` | G2: parsing, validation, `safe_url`, label and profile rules. The global compiled registry becomes injected, validated host configuration. `services.json` values stay in the app |
| `src-tauri/src/webviews.rs` | Split. Lifecycle (`Hub`, `Inner`, `Warm`, `activate`, `retire_others`, `park`, `enforce_caps`, `evict_due`, `settle`, state snapshots) to G2. Surface work (`service_webview`, `open_popup`, `destroy`, layout, `with_webview`) to G1. Policies `ContentWebviewSpec` already has are not duplicated |
| `src-tauri/src/lib.rs`, `build.rs`, `main.rs` | Handlers are RightKit's; the app registers them through `rightkit_tauri_shell::handler![...]` and declares capabilities |
| `src/ipc.ts` | Generated bindings from the engine-host registry and G2's typed client |
| `src/App.tsx` | Layout and composition stay. Dispatch, subscriptions, state and selectors move to RightKit hooks. The frame becomes react-shell's |
| `src/styles.css`, icons, service list | App |
| `capabilities/main.json`, `tauri.conf.json` | App identity and capability allow-list; the shell validates that content views get nothing |
| Planned `store.rs`, `playback.rs`, `stremio/`, `player/`, `server.rs`, `overlay.rs` | G8, G2, G5, G4, G6, G3 |

## 9. Blockers before the first native run

1. **Identity.** Repository name, app id, visibility and distribution (section 10). Register the repository in `packages/release/ownership-repositories.json` and run `right-release ownership trust-refresh` on both hosts; that step needs a person with administrator rights.
2. **Toolchain and Tauri.** The starter pins Tauri 2.13.0 and Rust 1.92. `rightkit-tauri-shell` declares `rust-version` 1.98.0; the template's lock resolves Tauri 2.12.5; the shell's Windows binding features are `wv2-0_38` (Tauri 2.11) and `wv2-0_39` (Tauri 2.12). Nothing here shows 2.13 works with them. `ContentProfile` does not need 2.13. Start on the template's graph; moving the suite to 2.13 is a RightKit decision.
3. **Pins.** Exact published versions (section 3). Staged-only versions wait for publication.
4. **Gate.** `rightkit-gate --to check|compile|package` only; `dev`, `test`, `qualify`, `render` and `release` are refused at the gate door. Class A first on the exact commit. Mac and Dell compile through the broker. Install, QA and upload run outside the gate through `right-release`. The GC-A36 cross-approval packet precedes any run that costs build time. No bare `cargo`, no `tauri dev` or `tauri build`.
5. **Tests.** Journeys on the installed package under snapshot and restore; `right-release qa --stage installed --platform mac|win --release <sealed-id>`. A test sits at the lowest layer that reproduces the bug (OD-44); no mocks, no seeded data, no test-mode feature.
6. **DevTools.** Denied in every build. `packages/release/devtools-policy.json` lists ViewRight alone, and says to edit it only on the owner's instruction.

## 10. Decisions that are Adrian's

| Decision | Default this pack assumes |
|---|---|
| Is the hub PlayRight; repository name, id, visibility, distribution provider | PlayRight, private, R2 |
| Does it join `defaultApps`; are M12, M13 and M14 owed | All rows declared, licence `mode: disabled` |
| Names and split of the new crates (G2, G5, G6, G8) and whether the mpv backend lives in `rightkit-playback` | As proposed in section 6 |
| In-process libmpv (LGPL linked) | No: helper process only |
| `stremio-core` vendored and published as a RightKit crate | Yes, if no official crates.io release exists |
| Tauri 2.13 for the suite; named WebView2 profiles instead of a data directory per service | Stay on the template's Tauri until M0a gives numbers |
| Build order: DRM evidence on existing content windows before G1 and G2 are built (file 02, M0a) | Yes |
| A DevTools allow-list entry for the hub | No |
| Torrent-backed streaming, an indexed local library, a TMDB key | Off, no, off |

## 11. Acceptance of the port itself

- Every enforced desktop row has an exact published pin, a production call site and installed evidence. Missing, blocked and not-applicable rows are reported separately. Adoption is not a percentage.
- The mandatory shell is composed directly. The app holds no state machine, data fetching, process launcher, or private settings, database or HTTP client.
- Both verification matrices of file 04 are kept, negative DRM results included. No service is called supported without real playback on that OS.
- The M22 CLI works from the release artifact with the GUI closed, verifies the installed host's signature before running it, and accepts no arbitrary URL, script, file path or shell command.
- Package receipts, lock hashes, the selected commit and both platforms' evidence are traceable. Nothing in this pack asserts that any of this has run.
