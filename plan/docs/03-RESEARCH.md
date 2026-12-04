# 03 — Research and reuse map

> Historical R2 research/review retained for provenance. RightKit-specific ownership, dependency choices and build instructions are superseded by R3 files 02 and 05; no fresh upstream compatibility testing is claimed. Superseded rows of the dependency table: Tauri 2.13.0 (the suite's pinned graph applies), `tauri-plugin-opener` (`rightkit-tauri-shell`), `souvlaki` (`rightkit-now-playing`), `stremio-core` "consumed from git" (RightKit's `deny.toml` refuses git sources; see file 05 section 6), `tauri-plugin-libmpv` (in-process libmpv needs a ruling).

Checked 2026-12-04. The "Checked" column says how much weight each row can bear:

- **source** — the crate's source was downloaded and read for this pack.
- **page** — the project's own page was fetched on that date.
- **carried** — taken from the source packs without rechecking. Confirm before relying on it.

Whatever the column says, pin an exact commit and re-read the licence at that commit before you depend on or copy from any of these.

## 1. Dependencies to adopt

| Project | Use | Licence | Checked | Notes |
|---|---|---|---|---|
| [Tauri](https://github.com/tauri-apps/tauri) 2.13.0 | App shell | MIT / Apache-2.0 | source | Released 2026-11-28. Needs Rust 1.92+. Multi-webview is behind the `unstable` feature. Its build crate has a separate version line: `tauri-build` 2.8.0 pairs with `tauri` 2.13.0 |
| [tauri-plugin-opener](https://crates.io/crates/tauri-plugin-opener) 2.7 | Open the default browser for external services | MIT / Apache-2.0 | source | Called from Rust only; no JS permission granted |
| [Stremio/stremio-core](https://github.com/Stremio/stremio-core) | Stremio add-ons, models, account and library | MIT | carried | Consumed from git; API moves. Environment trait and model names must be read at the pinned commit |
| [stremio-native/stream-server](https://github.com/stremio-native/stream-server) | Local streaming server for torrent-backed streams | MIT | page | Rust. Default backend librqbit; optional libtorrent backend via `--features libtorrent`. Describes itself as an open replacement for Stremio's proprietary `server.js`. Formerly at `perpetus/stream-server` (its README still links there) |
| [mpv / libmpv](https://github.com/mpv-player/mpv) | Native playback | GPL or LGPL depending on build | carried | Use an LGPL build, link dynamically, and check the flags of the binary you actually ship |
| [nini22P/tauri-plugin-libmpv](https://github.com/nini22P/tauri-plugin-libmpv) 0.3.2 | libmpv in a Tauri window on Windows | MPL-2.0 | page | Windows tested (needs `libmpv-2.dll` and `libmpv-wrapper.dll`). macOS not tested. Linux embedding not working |
| [souvlaki](https://crates.io/crates/souvlaki) | Media keys and Now Playing for mpv | MIT | carried | |
| rusqlite (bundled SQLite) | Store | MIT | carried | |

## 2. Projects to read before writing the hard parts

| Project | Read it for | Licence | Checked | Notes |
|---|---|---|---|---|
| [Harbor](https://github.com/harborstremio/harbor) ([fork](https://github.com/AlinCGG/harbor)) | libmpv inside Tauri 2 on macOS and Windows; packaging; candidate foundation (guide, M0d) | MIT | page (upstream and fork) | Tauri 2, React 19, TypeScript, Tailwind. Version badge 0.9.21, 696 commits on `main`. Bundled libmpv with embedded and separate-window modes, HTML5 fallback. macOS 11+ and Windows; Linux builds in a separate repository. Its engine is its own `harbor-core` (Rust compiled to WebAssembly), **not** `stremio-core`, and it bundles a `stremio-server` sidecar. **Read first** for the player; not a reference for the stremio-core adapter |
| [Stremio/stremio-shell-ng](https://github.com/Stremio/stremio-shell-ng) | WebView2 + mpv by window handle in Rust | check repo | carried | Windows reference |
| [IINA](https://github.com/iina/iina) | mpv render API into a native macOS view; fullscreen, display changes | GPL-3.0 | carried | Learn from it; do not copy unless your app is GPL |
| Rillio ([pek100/rillio](https://github.com/pek100/rillio); R2 also lists `RillioApp/Rillio`) | stremio-core and a Rust streaming server in one workspace | not stated | carried | Windows only as described |
| [stremio-native/stremio-native](https://github.com/stremio-native/stremio-native) | A working `stremio-core` environment adapter in Rust | GPL-3.0 | carried | Slint UI, so a reference for the adapter only |
| [Stremio/stremio-web](https://github.com/Stremio/stremio-web) | How the official UI drives the core; screen flows | GPL-2.0 | carried | Reference only |
| [Stremio/stremio-addon-sdk](https://github.com/Stremio/stremio-addon-sdk) | Add-on protocol | MIT | carried | |
| [Loukious/stremio-runtime](https://github.com/Loukious/stremio-runtime), [M0Rf30/stremio-server-go](https://github.com/M0Rf30/stremio-server-go) | Alternative streaming servers | see repos | carried | Compare only if stream-server fails your fixtures |
| StremioX | Reported as using `stremio-core` directly with native libmpv on Apple platforms | unknown | carried | Raised in GPT's review of revision 1; not located or checked here. If real, it is the closest reference for the adapter on macOS |
| [Soia](https://github.com/FengZeng/soia), [Skrin](https://github.com/basswaves/skrin), [OpenPlayer](https://github.com/AreChen/OpenPlayer), [Stremiro](https://github.com/Stremiro/stremiro) | Other Tauri + mpv apps | see repos | carried | Skrin does not list macOS. Stremiro was surfaced by R2 and not inspected by anyone |
| [Pake](https://github.com/tw93/Pake), [Vane](https://github.com/notnaki/vane), [jellybeansoup/macos-netflix](https://github.com/jellybeansoup/macos-netflix) | Site wrappers; WKWebView hosting a streaming site | GPL-3.0 (Pake) | carried | Existence of a wrapper is not proof that your build plays every service |
| [ElectronPlayer](https://github.com/oscartbeaumont/ElectronPlayer), [StreamHub](https://github.com/pl0xuee/StreamHub) | Multi-service UX; JSON service registry idea | see repos | carried | Electron with the castLabs Widevine build; shows the cost of the other route |

Removed from the list: `xiaolai/uniplayer`. Pack A cited it as an MIT Tauri + React reference. Its page shows a macOS-only IINA fork with an Xcode project under GPL-3.0-or-later.

## 3. Tauri and wry facts this design relies on

All read in the 2.13.0 / 0.58.2 sources.

| Fact | Where | Consequence |
|---|---|---|
| `Window::add_child`, `Manager::get_window`, `get_webview`, `webviews` exist only with the `unstable` feature | `tauri/src/window/mod.rs`, `tauri/src/lib.rs` | Pin the version; one module |
| `add_child` deadlocks on Windows when called from a synchronous command or event handler | doc comment on `add_child` | Lifecycle commands are `async` |
| `WebviewBuilder::profile_identifier([u8; 16])`: `WKWebsiteDataStore` on macOS 14+, named WebView2 profile on Windows (Runtime 101+), profiles share one data directory and browser process. `data_store_identifier` is deprecated | `tauri/src/webview/mod.rs` | Per-service profiles with one call |
| `AppHandle::fetch_profile_identifiers` and `remove_profile` | `tauri/src/app.rs` | Per-service reset |
| App commands are open to every local web view unless the app declares them with `tauri_build::AppManifest::commands`; remote origins are always ACL-checked | `tauri/src/webview/mod.rs` (`on_message`), Tauri capabilities docs | Declare commands in `build.rs`; grant to `main` only |
| The IPC bootstrap script is added to every web view; there is no local/remote branch | `tauri/src/manager/webview.rs` (`prepare_pending_webview`) | Isolation is enforced in Rust. Test with a real `invoke`, not by looking for a global |
| Navigation handler on Windows is wired to `NavigationStarting` only | `wry/src/webview2/mod.rs` | Main frame only; same-document route changes are not reported (per WebView2 documentation; confirm in M1) |
| Navigation handler on macOS is called from the navigation policy delegate with no main-frame check | `wry/src/wkwebview/class/wry_navigation_delegate.rs` | Fires for iframes too |
| `on_new_window` can return `NewWindowResponse::Create { window }`; the new window must inherit the opener's configuration via `window_features` | `tauri/src/webview/mod.rs` | Sign-in popups |
| `on_document_title_changed`, `Webview::url()`, `Webview::eval_with_callback` exist | `tauri/src/webview/mod.rs` | History without page scripts. `eval_with_callback` is deliberately not used: it would be a data path out of service pages |
| wry enables element fullscreen on macOS itself; there is no `fullscreen` Cargo feature | `wry/src/wkwebview/mod.rs`, `wry/Cargo.toml` | Nothing to switch on |
| On Windows, custom-protocol URLs are `http://{protocol}.localhost` unless the web view is built with `use_https_scheme` | doc comments in `tauri/src/webview/mod.rs` | The CSP's `connect-src ipc: http://ipc.localhost` matches the starter's config |
| Tauri's default async runtime is a full tokio runtime | `tauri/src/async_runtime.rs` | tokio timers work inside `tauri::async_runtime::spawn` |

## 4. DRM and sign-in: what is known

- **Windows.** WebView2 is Edge's engine but a host app is not Edge. WebView2 feedback item [#4828](https://github.com/MicrosoftEdge/WebView2Feedback/issues/4828) requests Widevine and states PlayReady is already supported (page fetched). Which services accept a WebView2 host, and at what resolution, is unmeasured.
- **macOS.** Safari uses FairPlay. Pack B's argument that FairPlay works in an AppKit `WKWebView` (the known gap being Mac Catalyst, which Tauri does not use) is plausible and unverified here. Pack A asserted the opposite without evidence.
- **Google sign-in.** Reported by pack B, citing Google's developer blog, as blocked in embedded web views since 2021. Not rechecked. Assume signed-in YouTube is at risk.
- **Electron.** Stock Electron has no production Widevine; the castLabs build plus signing is the usual route. That is the main reason this design uses the OS web view (carried from B).
- **Linux.** Out of scope: no usable DRM path in WebKitGTK (carried).

Two platform points from general documentation rather than from anything fetched for this pack: mpv's manual warns that its JSON IPC has no authentication and is not a security boundary, and states that embedding by window id from another process is not possible on macOS. Both shape the player design in file 01 section 7; confirm them against the manual for the mpv version you ship.

None of this replaces M0. A web view that loads the site, or reports a key system on a demo page, has not shown that a subscription title plays.

## 5. Reference links

- Tauri 2.13.0 release notes: https://tauri.app/release/tauri/v2.13.0/
- Tauri capabilities: https://v2.tauri.app/security/capabilities/
- `WebviewBuilder` API: https://docs.rs/tauri/latest/tauri/webview/struct.WebviewBuilder.html
- Tauri prerequisites and distribution: https://v2.tauri.app/start/prerequisites/ , https://v2.tauri.app/distribute/
- mpv manual and render API headers: https://mpv.io/manual/stable/ , https://github.com/mpv-player/mpv/tree/master/include/mpv
- TMDB developer docs (watch providers, attribution terms): https://developer.themoviedb.org/
- Google on embedded web views (from pack B): https://developers.googleblog.com/en/upcoming-security-changes-to-googles-oauth-20-authorization-endpoint-in-embedded-webviews/
- Service requirements pages (from pack C): [Netflix](https://help.netflix.com/en/node/30081), [Apple TV on the web](https://support.apple.com/guide/tvplus/apdc0cb7ad64/web). Standard-browser support does not imply web view support.

## 6. Adopting an upstream project

For each one you depend on or borrow from, add a short note under `docs/` with: exact commit or version, licence at that commit, what you import (dependency or which files), native dependencies it brings, what you tested, and who updates it. Keep GPL projects as reading material unless you have decided the app is GPL.
