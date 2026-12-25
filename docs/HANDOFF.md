# Stream handoff (updated 2026-12-25)

Current state for the next chat. Read this first, then `docs/IMPLEMENTATION-CONTRACT.md` (its "Build, CI and release" section holds the build rules) and `docs/design/DESIGN.md` (the UI redesign).

## State

- **Name:** the app was PlayRight until 25 December 2026. The id `playright` stays in the bundle identifier, the data folder, the credential and settings namespaces, the binaries and the crates: stored data and sign-ins hang on it. Never rename it without a migration.
- **Branch:** work lands on `main` through pull requests. Issues 19 to 27 hold the open work.
- **Plan:** the Unified Media Hub pack R3 in `plan/` (`plan/docs/`, and the pack zip, which also holds the R2 prototype). The old r0.1 plan is archived in `docs/archive/`.
- **Services:** Prime Video, JioHotstar, Apple TV, YouTube and SoundCloud play on both systems; `docs/compatibility/` records what the owner saw. Every file is still `partial`: quality against a browser, seek, full screen and sign-in after a restart are not recorded. Netflix is untested.
- **Service pages are held to their allow-lists** (`navigationPolicy: enforce`), may not use the camera, microphone, notifications or location, and a refused page can be opened in the browser from the title bar. `kit/content-views/tests/guard.rs --run` proves it against a hostile page (passed on Windows; not yet run on the Mac).
- **Stremio:** browse, stream list, direct and torrent playback on Windows (J-007). Torrentio is set up on Stream's own screen (J-009). It is not bundled.
- **Build:** Go `gate` only (`gate build … --to package`). CI is the `right-git` `ci` lane (`.github/workflows/ci.yml`), run when the owner asks.
- **Signed builds:** made and installed locally on both computers. Nothing is released; the release lane has not been used for this pipeline.
- **QA:** headless journeys on the installed app (`journeys.toml`), driven through `rightkit-control`'s owner door and, once a service page is open, the accessibility tree.
- **Design:** built from `docs/design/DESIGN.md`, which also lists where the app differs from the canvas and why.

## Layout

| Path | What |
|---|---|
| `src-tauri/src/` | The Tauri shell. `lib.rs` wires everything. `services_hub.rs` handles service views and their lifecycle. `player.rs` handles mpv, torrent leases, progress and the consent gate. `commands.rs` holds the UI commands (typed ids only). `main_guard.rs` applies the shell's hardening and navigation policy to the `main` webview only. Also `media_session.rs`, `power.rs`, and `video_surface.rs` (Windows child HWND for `mpv --wid`). |
| `src-tauri/resources/services.json` | The service registry: ids, URLs, allow-lists, background policy, TMDB provider ids. It is compiled in. |
| `crates/engine` | The `playright-engine` sidecar. A Stremio-core based command table: add-ons, catalogues, meta, streams, account, library, progress, history, watchlist, unified search, TMDB. |
| `crates/stream-server` | The `playright-stream-server` sidecar. librqbit, loopback HTTP, a lease per stream; it refuses `Origin` and foreign `Host` headers. |
| `crates/protocol` | Shared engine protocol types. |
| `kit/*` | Plan gaps G1–G8 as `publish = false` crates under their planned `rightkit-*` names: `media-services` (registry and hub state machine), `content-views` (child webviews with per-service profiles), `stremio`, `media-library`, `mpv` (helper over JSON IPC), `stream-server` (supervisor and lease client). |
| `src/` | React UI. `App.tsx` handles routes and nav. `views/` has Home, Discover, Calendar, Search, Library, Addons, Detail, Player, ServiceView and AppSettings. `lib/api.ts` is the typed API. `components/ui.tsx` holds shared pieces. |
| `scripts/stage-mpv.mjs` | macOS only: downloads the pinned `mpv.app`, checks its SHA-256 and stages it. Windows mpv is a sidecar row in `right-release.config.json` |
| `.github/workflows/ci.yml` | Rendered by `right-git sync` from `.rightgit.json`; never edit it by hand. Runs `rightkit-gate --to compile` on Windows and macOS for pull requests and pushes to `main`. |
| `rightkit-qa.toml`, `journeys.toml`, `tests/scenarios/`, `qa-e2e/` | QA: the engine black-box scenario, and the installed-app journeys in `qa-e2e/tests/` (app launch, first run, and `release.rs`, which runs both), driven hidden through `rightkit-control`'s owner door. |
| `docs/design/` | The UI design as built. |

## Build and check

Everything goes through the gate; direct `cargo` is refused on the Mac and the Dell.

```sh
pnpm install --frozen-lockfile --ignore-scripts    # the one install form the gate's door admits (or --lockfile-only)
gate preflight . --workspace <id>...               # every check, before any push
gate build . --workspace <id>...                   # compile, lint and tests
gate build . --workspace <id>... --to package      # the same, then the app in out/ (name every workspace)
```

Windows bundles mpv (`right-release stage-sidecar` stages the pinned build); macOS bundles the mpv project's own release as `Contents/Helpers/mpv.app` (`scripts/stage-mpv.mjs`; Apple silicon, macOS 15 or later). `right-release.config.json` stages no `mpv.app` for the Mac yet (its Mac `prepare` and dev build): that waits for right-release to unpack an app two archives deep, and then the script goes.

## Behaviour still to prove

1. **Service shell:** the page exactly over the content area at 100% and 150% scaling; the old service closing after its timer; resetting one sign-in leaving the others.
2. **Player:** seek and track switching on screen, media keys, tray controls, and what sleep does.
3. **Mac player:** the bundled mpv plays in its own window, not inside Stream.
4. **Search and account:** TMDB provider chips, and Stremio sign-in syncing the library.

## Signing

On the Mac, `Contents/Helpers/mpv.app` needs the entitlements in `src-tauri/mpv.entitlements.plist`: its built-in scripts compile code as they run, and the hardened runtime ends the player without them.

Signing runs only in the `right-git` `release-candidate` lane, after the gate's package stage and a passing QA receipt. The `release` environment already holds the Apple secrets (`APPLE_CERTIFICATE_BASE64`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_KEYCHAIN_PASSWORD`, `APPLE_API_KEY_BASE64`, `APPLE_API_KEY`, `APPLE_API_ISSUER`), the Apple and Azure variables, and the Entra federated credential `github-playright-release-idbound`. A one-off run on 2026-12-04 (run 47286881169, since removed) proved the secrets: notarized app and DMG, Authenticode on the installer and every bundled exe. Two facts from it for the lane: Tauri notarizes the `.app` but not the DMG, and on Windows the exes to verify are the ones inside the NSIS installer.

## Known deviations and open items

**Deviations from the plan or repo rules:**
- **`kit/` crates:** path deps, not registry pins. RightKit has taken over `content-views`, `media-library`, `media-services` and `mpv`; switch to exact pins as they are published. `kit/content-views` equals RightKit's plus the permission and Mac frame fixes sent to it on 25 December.
- **stremio-core:** a git dep at rev `59be1830c26bb8a14ea11177a0a97930a2f44095`, with Stremio/local-search through it; both are allowed by name in `deny.toml`.
- **ringbuf advisory:** RUSTSEC-2026-0293 (ringbuf 0.4.8 through librqbit-utp) is recorded in `.rightkit/advisory-exceptions.json`, `deny.toml` and `.cargo/audit.toml`: librqbit-utp stores `u8`, which has no `Drop`. It needs the owner's approval.
- **G3 overlay:** simplified. Modals hide the native view instead of compositing over it.
- **Repo visibility:** the repo is public; R3 assumed private.

**Features not implemented:**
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
