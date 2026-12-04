# Historical R2 starter: reference harness and shell

> R3: This source and lockfiles are preserved unmodified for extraction, not a RightKit-compliant implementation. Do not execute the historical commands below in the Right Suite workspace. "Right-click, Inspect" does not apply to the real app: DevTools are denied in every RightKit build. Follow [the revised implementation guide](../docs/02-IMPLEMENTATION-GUIDE.md) and [RightKit ownership contract](../docs/05-RIGHTKIT-INTEGRATION.md).

A small Tauri 2 app: a rail of services, each opened as a child web view with its own profile, paused and released when you switch away. Use it as a behavior/source reference for the RK-integrated M0 harness.

## Historical R2 run instructions (superseded)

Needs Rust 1.92+, Node 22+, pnpm, and the platform build tools (Xcode command line tools on macOS; MSVC build tools and WebView2 on Windows).

```sh
pnpm install
pnpm tauri dev
```

In a debug build, right-click inside a service view and choose Inspect to open its devtools.

## What it does

- Rail and top bar; Home screen with one card per service showing its state.
- `Ctrl/Cmd+1..9` to switch, `Ctrl/Cmd+0` for Home, while the shell has focus.
- Back, forward, reload, start page, search the current service, open in the default browser, close.
- Per-service browser profile, so each service keeps its own sign-in and can be reset alone.
- On switch away: video services are asked to pause, hidden, and destroyed after `warmSeconds`. `keep-playing` services carry on while you are on Home and are paused when another service opens.
- Hard caps on every switch: one visible service, `maxWarm` paused ones (default 1), one playing in the background. Anything beyond that is destroyed, oldest first.
- No idle timer: eviction sleeps until the next deadline.
- The new service is shown before the old one is retired; a failed open changes nothing else. A failed close is shown on the card and retried.
- "Open in browser" hands the page to your default browser and destroys the embedded copy.
- Sign-in popups open as separate windows sharing the service's profile, at most three per service, closed with it.
- Remembered URLs are stripped of fragments, credentials and every query key not listed in `keepQuery`.
- Records hosts a service reached that are not on its allow-list and shows them on its card.
- Only the shell page can call Rust commands.

## What it does not do yet

App-wide shortcuts, command palette, persistence (last URLs are kept in memory), immersive mode, Stremio, mpv, unified search. See the guide for the order.

## Files

| File | Purpose |
|---|---|
| `src-tauri/resources/services.json` | The registry. Edit this to add, remove or reconfigure services |
| `src-tauri/src/registry.rs` | Loads and validates the registry; allow-list matching; unit tests |
| `src-tauri/src/webviews.rs` | Every use of the unstable multi-webview API, and the lifecycle |
| `src-tauri/build.rs` | Declares the app's commands so the permission system applies to them |
| `src-tauri/capabilities/main.json` | Grants those commands to the `main` web view only |
| `src/ipc.ts` | Typed wrappers; the only frontend file that calls Tauri |
| `src/App.tsx`, `src/styles.css` | The shell UI |

Adding a command means touching three places: `lib.rs`, `build.rs`, `capabilities/main.json`.

## Registry fields

| Field | Meaning |
|---|---|
| `id` | Lower-case letters, digits, hyphens. Also the default profile key |
| `kind` | `video`, `audio` or `test` |
| `home`, `search` | https URLs; `{q}` in `search` is the encoded query |
| `allow` | Bare domains the service may navigate to; subdomains included |
| `background` | `pause-then-close`, `keep-playing` or `close` |
| `backend` | `embedded`, or `external` to open in the default browser |
| `profile` | Optional. Give two services the same value to share a login |
| `warmSeconds` | Optional per-service override of `defaults.warmSeconds` |
| `keepQuery` | Optional. Query keys to keep when remembering a page (YouTube: `v`, `list`) |
| `userAgentMac` | Optional. Only if the default is rejected; a truthful Safari string |

Defaults:

| Field | Meaning |
|---|---|
| `warmSeconds` | How long a paused, hidden service is kept. 120 to start; tune after measuring |
| `maxWarm` | Hard cap on paused, hidden services. 1 |
| `exclusiveAudio` | What happens to background music when another service opens: `pause`, `close` or `off` |
| `navigationPolicy` | `log` (allow and record) or `enforce` (block off-list hosts). Leave it on `log` for M0 |

The pause is a request to the page, not a confirmation. If a service keeps sounding after you switch away, give it `"background": "close"`; for music that will not go quiet, set `"exclusiveAudio": "close"`.

Do not change `Service::profile_id` once anyone has signed in: a different id is a different, empty profile.

## What was checked, and what was not

Checked on 2026-12-04 in a Linux container:

- `pnpm build`: TypeScript strict type-check and Vite production build pass.
- `cargo check` and `cargo clippy -D warnings` pass against Tauri 2.13.0 with the lockfile in this folder. System libraries were stubbed, so this confirms the code compiles for a Linux target; it does not link or run.
- The build script accepted the app manifest and the capability file.
- The registry module's 8 unit tests pass.
- A deliberately planted lint violation was caught, confirming the lint run really covers this crate.

Not checked:

- The app has never been launched. No behaviour on Windows or macOS has been observed: not window layout, popups, profiles, pausing, caps, eviction, or any service.
- The lifecycle logic in `webviews.rs` has no automated tests; it needs a running window. Its rules are listed at the top of the file so they can be checked by hand in M0.
- Showing the new view before hiding the old one assumes the new one covers it for that instant. Unverified.
- The macOS-only user agent branch was not compiled.
- Search templates, allow-lists and TMDB ids in `services.json` are unverified starting values.

Expect to fix small things on first run. That is what M0 is for.
