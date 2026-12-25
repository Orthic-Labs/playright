# PlayRight handoff (updated 2026-12-04)

Current state for the next chat. Read this first, then `docs/IMPLEMENTATION-CONTRACT.md` (its "Build, CI and release" section holds the build rules) and `docs/design/DESIGN.md` (the UI redesign).

## State

- **Branch:** `claude/pensive-carson-3q76mg`, to be merged into `main` once Class A and the gated CI pass. Tracking issue: #2.
- **Plan:** the Unified Media Hub pack R3 in `plan/` (`plan/docs/`, and the pack zip, which also holds the R2 prototype). The old r0.1 plan is archived in `docs/archive/`.
- **Phases:** M−1 to M6 are implemented. Only compiled; no feature has been seen working end to end.
- **Build:** through `rightkit-gate` only (local compile through RustRight; `.rightkit-local-build.json`). CI is the `right-git` `ci` lane (`.github/workflows/ci.yml`).
- **Signed builds:** none on the current pipeline. The `release-candidate` lane waits for RightKit's Tauri candidate scripts. The `release` environment (Apple and Azure secrets, variables, federated credential) is provisioned.
- **QA:** headless, on the installed app, through `rightkit-control`'s owner door (ADR-0005). No QA receipt exists yet.
- **Redesign:** `docs/design/DESIGN.md` and `docs/design/mockups/`; not implemented.

## Layout

| Path | What |
|---|---|
| `src-tauri/src/` | The Tauri shell. `lib.rs` wires everything. `services_hub.rs` handles service views and their lifecycle. `player.rs` handles mpv, torrent leases, progress and the consent gate. `commands.rs` holds the UI commands (typed ids only). `main_guard.rs` applies the shell's hardening and navigation policy to the `main` webview only. Also `media_session.rs`, `power.rs`, and `video_surface.rs` (Windows child HWND for `mpv --wid`). |
| `src-tauri/resources/services.json` | The service registry: ids, URLs, allow-lists, background policy, TMDB provider ids. It is compiled in. |
| `crates/engine` | The `playright-engine` sidecar. A Stremio-core based command table: add-ons, catalogues, meta, streams, account, library, progress, history, watchlist, unified search, TMDB. |
| `crates/stream-server` | The `playright-stream-server` sidecar. librqbit, loopback HTTP, a lease per stream; it refuses `Origin` and foreign `Host` headers. |
| `crates/protocol` | Shared engine protocol types. |
| `kit/*` | Plan gaps G1–G8 as `publish = false` crates under their planned `rightkit-*` names: `media-services` (registry and hub state machine), `content-views` (child webviews with per-service profiles), `stremio`, `media-library`, `mpv` (helper over JSON IPC), `stream-server` (supervisor and lease client). |
| `src/` | React UI. `App.tsx` handles routes and nav. `views/` has Home, Search, Library, Addons, Detail, Player, ServiceView and AppSettings. `lib/api.ts` is the typed API. `components/ui.tsx` holds shared pieces. |
| `scripts/stage-mpv.mjs` | Downloads the pinned Windows mpv build (SourceForge mirror) using curl, checks both SHA-256 values, and writes `src-tauri/binaries/mpv-<target>.exe`. |
| `.github/workflows/ci.yml` | Rendered by `right-git sync` from `.rightgit.json`; never edit it by hand. Runs `rightkit-gate --to compile` on Windows and macOS for pull requests and pushes to `main`. |
| `rightkit-qa.toml`, `journeys.toml`, `tests/scenarios/`, `qa-e2e/` | QA: the engine black-box scenario, and the installed-app journeys in `qa-e2e/tests/` (app launch, first run, and `release.rs`, which runs both), driven hidden through `rightkit-control`'s owner door. |
| `docs/design/` | The UI redesign: `DESIGN.md` and HTML mockups. |

## Build and check

Everything goes through the gate; direct `cargo` is refused on the Mac and the Dell.

```sh
pnpm install --frozen-lockfile --ignore-scripts    # the one install form the gate's door admits (or --lockfile-only)
rightkit-gate check --commit HEAD                  # Class A, before any push
rightkit-gate --to compile                         # compile, lint and test scans
rightkit-gate --to package --platform win|mac      # the one build (release profile)
```

Windows bundles mpv (`scripts/stage-mpv.mjs` stages the pinned build); macOS bundles the mpv project's own release as `Contents/Helpers/mpv.app` (same script; Apple silicon, macOS 15 or later).

## Behaviour to prove (nothing below is verified)

Each item becomes a QA journey run headless on the installed app; none is checked by hand.

1. **Startup:** the app starts, setup and onboarding pass, and Home shows Cinemeta catalogue rows.
2. **Detail and streams:** open a title. The episodes show, and streams list once a stream add-on is installed (Add-ons → manifest URL).
3. **Direct stream:** it plays in mpv. On Windows it should be **embedded** in the video rect; on macOS it plays in a separate mpv window. Pause, seek, tracks and stop all work, and Continue Watching appears afterwards.
4. **Torrent stream:** the consent modal appears, then playback goes through the stream server. On stop, the lease is revoked and the cache deleted.
5. **Services:** open a service from the sidebar. Its page should sit exactly over the content area, with Back/Forward/Reload/Home/Open in browser/Close working.
   - Switch to another service: the first pauses, goes warm, and closes after its timer.
   - Music services keep playing in the background.
   - Opening a modal hides the service view.
   - Resetting a sign-in in Settings clears only that service.
6. **System integration:** OS media keys and the tray (play/pause, stop) work. The display stays awake while playing and playback pauses on system sleep.
7. **Search:** debounced results appear. With a TMDB key, provider chips map to services and open the service's own search.
8. **Account:** Stremio login syncs the library, and the key is stored in the keychain.

Likely trouble spots:
- Child-webview placement and DPI scaling (`content-views` `Rect` is logical pixels).
- `--wid` z-order against the webview on Windows (`video_surface.rs`).
- The macOS 14+ `data_store_identifier` profiles.
- librqbit IPv6/UDP binding (it falls back to IPv4).
- First-run behaviour when mpv is missing (expects the `MPV_MISSING` notice).

## Signing

Signing runs only in the `right-git` `release-candidate` lane, after the gate's package stage and a passing QA receipt. The `release` environment already holds the Apple secrets (`APPLE_CERTIFICATE_BASE64`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_KEYCHAIN_PASSWORD`, `APPLE_API_KEY_BASE64`, `APPLE_API_KEY`, `APPLE_API_ISSUER`), the Apple and Azure variables, and the Entra federated credential `github-playright-release-idbound`. A one-off run on 2026-12-04 (run 47286881169, since removed) proved the secrets: notarized app and DMG, Authenticode on the installer and every bundled exe. Two facts from it for the lane: Tauri notarizes the `.app` but not the DMG, and on Windows the exes to verify are the ones inside the NSIS installer.

## Known deviations and open items

**Deviations from the plan or repo rules:**
- **`kit/` crates:** not published to RightKit, so the shell uses path deps instead of the registry-pin rule. Publish them and switch to exact pins later.
- **stremio-core:** a git dep at rev `59be1830c26bb8a14ea11177a0a97930a2f44095`, with Stremio/local-search through it; both are allowed by name in `deny.toml`.
- **ringbuf advisory:** RUSTSEC-2026-0293 (ringbuf 0.4.8 through librqbit-utp) is recorded in `.rightkit/advisory-exceptions.json`, `deny.toml` and `.cargo/audit.toml`: librqbit-utp stores `u8`, which has no `Drop`. It needs the owner's approval.
- **G3 overlay:** simplified. Modals hide the native view instead of compositing over it.
- **Repo visibility:** the repo is public; R3 assumed private.

**Features not implemented:**
- Denying service-webview permission prompts (camera, mic, notifications).
- The WebView2 audio-state confirmation for background audio.

**Code and legal items:**
- **Version pins:** RightKit pins follow the bundled feed (Class A EC-05). Tauri uses the `unstable` feature for `Window::add_child`.
- **Legal:** the Windows mpv (shinchiro build) is GPL and about 121 MB uncompressed. Its notice and source offer live in `legal/NOTICES.template.md`, so regenerating the notices keeps them; get legal review before release.
- **Unused C dependency:** the stream server pulls in `aws-lc-sys`. It built on both runners without NASM settings.
- **Lint:** the RightKit lint set (`@rightkit/lint`) applies to every crate; it bans `unwrap`, `expect`, direct file and environment calls, and unsafe code outside declared FFI crates.

## Commit conventions

- One push per batch, after Class A passes on the commit.
- Every commit cites an issue (`Refs #N`); a commit that changes code or behaviour also names its contract section (`Contract: docs/IMPLEMENTATION-CONTRACT.md#<heading>`).
- No model names in commits or code.
