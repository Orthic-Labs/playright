# 00 — Review of the source material and consolidation decisions

> Historical R2 research/review retained for provenance. RightKit-specific ownership, dependency choices and build instructions are superseded by R3 files 02 and 05; no fresh upstream compatibility testing is claimed.

Written 2026-12-04; revised the same day after two reviews of the first revision (section 8). This file explains what each input got right and wrong, what was checked, and why the consolidated pack decides what it decides. Read it once; build from files 01, 02 and 04.

## 1. Inputs

Five inputs were reviewed. The letters are used throughout this pack.

| Letter | Input | Form | Note on naming |
|---|---|---|---|
| A | `rust-tauri-media-hub-blueprint.zip` | 2 docs + starter code | The Gemini summary calls this "Pack 2" |
| B | `unified-media-player-architecture.zip` | 3 docs + example registry | The Gemini summary calls this "Pack 3" |
| C | `unified-media-hub-architecture.zip` | 4 docs | The Gemini summary calls this "Pack 1" |
| G | Gemini's consolidation | Text only, no files | Verdict table, architecture, milestone plan |
| R2 | GPT's consolidation, `consolidated-media-hub-architecture.zip` | 6 docs, no code | Pack C with a small diff plus a decision record |

## 2. Verdict on each input

**A, the blueprint.** The only input with code, and the right basic shape (rail, child web views, lazy creation). Its facts are the weakest of the five and its starter does not build as shipped. Use nothing from it without checking.

**B, the player docs.** The most practical. It is the one that noticed the real Tauri constraints: HTML cannot draw over a child web view, Google blocks sign-in in embedded web views, the multi-webview API is unstable and should live in one file. Its milestone order leaves you with something usable at every step. Two of its technical claims are out of date (section 3).

**C, the engineering pack.** The most rigorous on security, licensing, measurement and honesty about what is untested. Its verification matrix is the best single artefact in the set. It is over-built for a personal tool (14 crates and 2 worker binaries before a line of product code), written as dense paragraphs that are hard to act on, and it contains no code, registry or concrete first step.

**G, Gemini's consolidation.** A good one-page synthesis: B's structure with C's security model, a lean workspace, and a milestone table with exit gates. It produced no files, and it repeats two factual errors as "corrections" (the streaming server and the profile API) and one test that cannot fail (`window.__TAURI__`). See section 3.

**R2, GPT's consolidation.** Accurate where it makes checkable claims, and candid about not having compiled or tested anything. It is pack C re-issued: a line diff of its files 01 to 04 against C shows 6, 8, 15 and 0 changed lines, plus a new 5 KB decision record. So it inherits C's strengths and C's weight, and still has no code, no registry and no runnable first step. Its critique of A's starter is correct and is reflected in the starter here.

## 3. Fact check

"Read in source" means the Tauri 2.13.0 / wry 0.58.2 crate sources were downloaded and read on 2026-12-04. "Page fetched" means the project's own page was fetched that day. Everything else is marked as carried over.

| # | Claim | Who | Finding | How checked |
|---|---|---|---|---|
| 1 | `tauri-plugin-libmpv` is MIT and embeds on Windows and macOS | A | Wrong. MPL-2.0. Windows tested, macOS "not tested", Linux embedding not working. Latest crate 0.3.2 (A pins 0.1) | Page fetched; crates.io |
| 2 | `xiaolai/uniplayer` is an MIT Tauri v2 + React reference for transparent UI over libmpv on macOS and Windows | A | Wrong on every count. It is a macOS-only IINA fork with an Xcode project, GPL-3.0-or-later | Page fetched |
| 3 | `stream-server` is pure Rust | A | True for the default build: the default backend is librqbit | Page fetched |
| 4 | `stream-server` "uses native libtorrent-rasterbar; do not call it pure Rust" | C, G | Misleading. libtorrent is an optional backend behind `--features libtorrent`. G repeats this as a correction of A and adds that only Rillio uses librqbit, which is also wrong | Page fetched |
| 5 | The server lives at `perpetus/stream-server` | B | Out of date. The repository is now `stremio-native/stream-server`; its README still links the old path | Page fetched |
| 6 | Use `data_directory` on Windows and `data_store_identifier` on macOS for per-service profiles | A, B, G | Out of date. Tauri 2.13.0 (released 2026-11-28) adds `WebviewBuilder::profile_identifier([u8; 16])` for both platforms and deprecates `data_store_identifier`. Windows named profiles share one data directory and one browser process. macOS needs 14+, WebView2 needs Runtime 101+ | Read in source |
| 7 | Element fullscreen on macOS needs wry's `fullscreen` feature flag | B | Out of date. wry 0.58.2 has no such feature; it calls `setElementFullscreenEnabled(true)` itself | Read in source |
| 8 | "The Rust side sees every navigation", so last-URL and Recently Opened can come from `on_navigation` | B, G | Not sufficient. On Windows wry hooks only `NavigationStarting`; route changes inside a single-page app (Netflix, YouTube, Prime) are same-document navigations and do not raise it. Read the URL with `webview.url()` when a view is hidden or closed, and use `on_document_title_changed` for titles | Hook list read in source; same-document behaviour is from platform documentation, confirm in M1 |
| 9 | Enforce the domain allow-list in `on_navigation` | B, C, G | Works on Windows (main frame only). On macOS wry calls the handler for every frame, so enforcing there also blocks third-party iframes such as payment and captcha frames | Read in source |
| 10 | Verify isolation by checking `window.__TAURI__` is undefined in a service view | B, G | This test cannot fail. `__TAURI__` only exists when `withGlobalTauri` is on. Tauri adds its IPC bootstrap to every web view it creates; isolation is enforced on the Rust side. The real test is an `invoke` from the service view's console that must be rejected | Read in source |
| 11 | With no capability files, remote pages could reach app commands | implied by A's starter | In 2.13.0 a remote origin is always checked against the ACL, so it cannot. But A depends on `tauri = "2"` unpinned, and with no app manifest every *local* web view can call every command. Declaring commands in `build.rs` closes both | Read in source |
| 12 | Creating a web view from a synchronous command is fine | A's starter | On Windows this deadlocks; `Window::add_child` documents it. Commands must be `async` | Read in source |
| 13 | WebView2 supports Widevine and PlayReady | A, B | Not established. WebView2 feedback item #4828 asks for Widevine and says PlayReady is already supported; the only Microsoft reply asks about workarounds. Treat Widevine as unknown and PlayReady as likely | Page fetched |
| 14 | Windows has "full support" for all six services; on macOS Netflix, Prime and Hotstar "frequently fail" | A | No evidence offered either way. B argues the opposite for macOS (FairPlay works in an AppKit WKWebView). Nobody has run it. This is what M0 is for | Not checkable here |
| 15 | Hub idles at 30 to 50 MB | A | Counts the Rust process only. The OS web view process tree is the real cost. C's whole-tree budget is the honest framing | Reasoning |
| 16 | Harbor is Tauri 2 + React 19 + libmpv, MIT, macOS and Windows | B, R2 | Confirmed from its page (macOS 11+, Windows; Linux in testing; embedded and separate-window mpv modes) | Page fetched |
| 17 | Google refuses sign-in in embedded web views | B | Carried over with B's sources (Google developer blog posts). Plausible and important; test in M0 | Not rechecked |
| 18 | Stremio's `server.js` is closed source | B | Consistent with `stream-server`'s own README, which calls `server.js` proprietary | Page fetched (indirect) |

Not rechecked at all: Rillio, Stremio Shell NG, Stremio Native, stremio-runtime, stremio-server-go, Soia, Skrin, Pake, StreamHub, Vane, OpenPlayer, Stremiro, IINA internals, and every search-URL template and TMDB provider id in the registry. Licence and platform claims about those are carried over from B, C and R2 and must be confirmed at the commit you pin.

## 4. Conflicts and decisions

| Topic | A | B | C / R2 | G | Decision here | Why |
|---|---|---|---|---|---|---|
| Is DRM playback assumed? | Yes on Windows | Likely, test first | No, qualify each | Qualify | **Nothing is assumed. M0 decides, per service and per OS** | No input has evidence |
| Profiles | Per service | Shared in v1 | Per service | Per service, maybe shared | **Per service via `profile_identifier`; a `profile` key lets two services share on purpose** | One API on both platforms now; one service can be reset alone |
| Warm time before a hidden video service is destroyed | 5 min | 5 min suspend, 15 min destroy | 30 s | 5 / 15 min | **Duration is a registry setting (default 120 s, tune from M1 measurements). The counts are hard caps: one visible, one warm, one background audio, nothing else loaded** | Nobody measured reload cost against memory, so the duration stays tunable. The caps are what bound memory, so they are not optional |
| Hidden video keeps playing | Not handled | Pause by script | No script; close if unsure | Pause, close if ignored | **Fixed one-line pause as a courtesy; destruction is the guarantee. `background: "close"` for any service where the pause fails** | Satisfies C's "do not rely on injection" without losing B's fast switch-back |
| Background audio | Exempt forever | Keep playing | Only when explicitly retained, one at most | Exempt | **`keep-playing` per service. It plays on Home; when another service opens it is paused and becomes an ordinary warm view (`exclusiveAudio`: `pause`, `close` or `off`)** | A paused music view is no longer a background audio session, so it should not be exempt from eviction |
| Windows suspend (`TrySuspend`) | No | Yes | No | Yes | **Optional M1 optimisation, only if measurements justify a longer warm time** | It needs platform code inside `with_webview`; not worth it before numbers exist |
| Page-to-app scripts | Inject watch tracking and MediaSession relay | Pause only | None | Pause only | **No data ever flows from a service page to the app** | A's design needs IPC from remote pages, which is the one thing the security model forbids |
| History source | Injected script | `on_navigation` | Do not infer | `on_navigation` | **`webview.url()` sampled at hide and close, `on_document_title_changed` for titles** | Fact 8 |
| Allow-list | None | Enforce | Enforce with boundary check | Enforce | **`log` during M0, `enforce` from M1, boundary-checked. macOS caveat documented** | Facts 8 and 9; a short allow-list must not fake a DRM failure |
| macOS user agent | Default | Set Safari agent | Never alter | Append Safari token | **Test the default first. Only if a service rejects it, set a truthful Safari string and record that in the result** | Keeps the M0 result honest about what was tested |
| Fallback for a service that fails | Chrome `--app` window or CEF | System browser | Ranked, needs approval | `--app` window | **Undecided until M0 results exist.** `backend: "external"` is the mechanism if you approve it; a licensed embedded runtime is evaluated only if core services fail; no bundled Chromium by default | Keeping a browser open is what the app is meant to end, so this is your call, with evidence |
| Native player | Plugin on both | Plugin on Windows, staged on macOS | Process-isolated worker | B's staging + C's typed contract | **Prefer an on-demand mpv helper process; the spike confirms per OS.** Windows: helper rendering into the app's window handle. macOS: helper in its own window first; in-process render API only if embedded video there is worth losing the isolation. One typed command set either way | Crash isolation and a clean way to give memory back. Fact 1; Harbor is the first thing to read |
| Stremio | Either | Thin protocol client, then stremio-core | stremio-core from the start; no second engine | B's ramp | **`stremio-core` is the engine. M0 spikes its adapter and audits existing ones. A thin protocol client may exist as a test fixture, never as a second shipped engine** | The app replaces Stremio, so account, library and progress sync are core, not extras |
| Streaming server | Start at launch | Lazy sidecar | Lazy worker, leases | Lazy | **Direct links never touch it. Lazy `stream-server` (librqbit build), loopback plus its own access control** | Facts 3 to 5. Loopback alone does not keep local web pages out |
| Workspace | One file | App + 1 crate | 14 crates, 2 workers | 4 crates | **Start as one Tauri crate with modules; split a crate out when it gains a second consumer or needs isolated tests** | Keep C's dependency direction, not its crate count |
| Local media library | No | No | Yes, indexed | Optional | **mpv opens local files from M3 at no cost. An indexed library is out of v1 unless you ask for it** | Owner decision |
| Time estimates | None | Days per milestone | Refuses to estimate | Days per milestone | **None given. Sizes are relative; re-estimate after M0** | The spikes change everything downstream |

## 5. Pack A's starter: what was wrong and what replaced it

| Problem in A's starter | Effect | In this pack's starter |
|---|---|---|
| No `build.rs`, `index.html`, `main.tsx`, Vite or TypeScript config, icons | Does not build | All present; frontend builds, Rust type-checks |
| `switch_service` is a synchronous command that creates web views | Deadlock on Windows | All lifecycle commands are `async` |
| Hides a video service without pausing or closing it | Netflix audio keeps playing for five minutes | Pause, hide, then destroy on a timer; or close at once |
| Audio services are never released and nothing limits them | Two hidden services can play at once | Background audio is paused when another service opens |
| Marks a service active before its web view exists | UI shows a service that failed to open | State changes only after creation succeeds |
| Timer and click can race | Close during reopen, or duplicate label | One operation at a time through an async lock |
| `csp: null`, no capabilities, `tauri = "2"` | Every local web view can call every command; behaviour depends on resolved version | Strict CSP, app manifest, capability for `main` only, Tauri pinned to 2.13.0 |
| `data_directory` per service | Ignored on macOS | `profile_identifier` on both platforms |
| No navigation or popup handling | OAuth popups undefined; no record of where a service goes | Logged or enforced allow-list; popups open as separate windows that inherit the profile |
| Last URL promised but not kept | Reopens at home | Sampled from the web view at hide and close |
| `tokio` with `full`, `macos-private-api`, transparent window from day one | Larger build, private API before it is needed | `tokio` with `time` only; transparency arrives with the player in M3 |

## 6. Where this pack differs from the two other consolidations

Against **G**: same overall shape (B's build order, C's security rules, lean layout). Differences: corrected facts 4, 6, 8, 9 and 10; the warm time is a measured setting, not 5 and 15 minutes; history comes from `webview.url()`; there are files and a starter that compiles.

Against **R2**: same caution and the same gates, which are adopted in file 04 almost unchanged. Differences: one crate to start instead of fourteen; B's usable-at-every-milestone order instead of phase letters; a registry and starter you can run for M0 today; the navigation and isolation-test corrections, which R2 does not have; 120 s instead of 30 s as the starting warm time. R2 mentions a "RightKit" build broker that is yours and that this review has not seen; file 02 says where its gate would plug in.

## 7. What this review did not do (see also section 8)

- Nothing was run on Windows or macOS. No service was opened, no account was used, no video was played, no memory was measured.
- The starter's Rust was type-checked against Tauri 2.13.0 for a Linux target with stand-in system libraries. That proves the API calls are spelled correctly. It does not prove the app behaves correctly at run time, and the three macOS-only lines (the optional user agent) were not compiled.
- No upstream repository was cloned or built.

## 8. Revision 2: what two reviews of revision 1 changed

After revision 1, GPT and Gemini each reviewed it. Both recommended adopting it as the base. Their criticisms were checked against the code and the sources; most were right.

### Accepted and implemented in the starter

| Point | Raised by | What changed |
|---|---|---|
| No hard limit on warm views: switching quickly through five services kept all five loaded for 120 s | GPT | Hard caps enforced on every transition: one visible, `maxWarm` (default 1) paused, one background audio. Oldest goes first |
| A paused music service was exempt from eviction for ever | GPT | When another service opens, background audio is paused and becomes a warm view under the same timer and cap |
| A timer woke every 5 s even with nothing loaded | GPT, Gemini | Eviction now sleeps until the next deadline and is woken on change. With nothing warm it does not run |
| Opening a new service retired the old one first, so a failed open lost both; `active` could point at a hidden view | GPT, Gemini | The new view is shown first. If that fails, nothing else is touched and the error is shown on the service's card |
| `destroy()` marked a view released even if `close()` failed | GPT | State changes only after `close()` succeeds. A failure is recorded, shown, the view is hidden, and the close is retried |
| Pause and hide failures were ignored | GPT | A pause that cannot be issued or a hide that fails becomes a close |
| "Open in browser" left the embedded copy playing | GPT | The embedded view is destroyed once the browser has been asked to open the page |
| Popups were not tracked | GPT | Popups are recorded per service, capped at three, and closed with their service |
| Remembered URLs kept full query strings | GPT | URLs are stripped before being kept: no fragment, no user info, only query keys listed in `keepQuery` (YouTube: `v`, `list`). Unit-tested |
| `tauri-build` unpinned | Gemini | Pinned to `=2.8.0`. Gemini suggested `=2.13.0`, which does not exist: `tauri-build` has its own version line and 2.8.0 is what pairs with `tauri` 2.13.0 |

### Accepted in the design (not code yet)

| Point | Raised by | What changed |
|---|---|---|
| The architecture said a loopback-only server is unreachable from service pages. That is wrong: a page in a local web view can send requests to `127.0.0.1` | GPT | File 01 section 8 and test S14 rewritten: random port, per-session secret, `Origin`/`Host` checks. Whether the upstream server supports this is an M4 audit item |
| No single owner of "who may play" across web views and mpv | GPT | File 01 section 5.6 defines a playback coordinator; it is an M1 module that mpv plugs into in M3. The starter's retire logic is its web-view half |
| Pausing by script is unconfirmed | GPT, Gemini | Stated plainly everywhere. M0 now tests SoundCloud against Netflix explicitly; `exclusiveAudio: "close"` exists for a player that ignores the pause. Confirmation on Windows (WebView2 reports whether a document is playing audio) is M1 work |
| Do not build two Stremio engines | GPT | Adopted. See section 4 |
| Prefer mpv in a helper process | GPT | Adopted as the preference, subject to the M0 spike. mpv's JSON IPC has no authentication, so the control channel must be a private pipe or socket |
| Do not assume the external-browser fallback is acceptable | GPT | The default in the README is now "undecided until M0" |
| Make upstream reuse concrete; consider building on Harbor instead of the starter | GPT | New step M0d: a reuse audit with a written decision. One fact to carry into it, from Harbor's own page: its engine is its own `harbor-core`, not `stremio-core`, so it is a reference for the player and packaging, not for the Stremio adapter |
| Add battery, GPU decoder use, memory pressure and thermals to the measurements | GPT | Added to file 04 section 5 |
| Release-build CSP may need the https form of the IPC origin on Windows | Gemini | Tauri uses `http://ipc.localhost` unless `useHttpsScheme` is set, so the CSP is right for this config. Added a release-build check in M6 because `devCsp: null` hides CSP problems in development |

### Not adopted

| Point | Raised by | Why |
|---|---|---|
| "Resource management has regressed" versus R2 | GPT | R2 specified limits but implemented nothing, so there was no behaviour to regress from. The criticism of the missing caps was right and is fixed above |
| Commit now to a helper process on both platforms | GPT | On macOS a helper cannot draw inside another process's window, so it means a separate player window. Whether that is acceptable is decided by the spike and by you |
| Rank "alternative embedded runtimes" second in the fallback order now | GPT | Kept as an option to evaluate only if M0 shows core services failing. Qualifying a DRM-capable runtime is a project in itself |

### Still true after revision 2

The starter has not been launched. Everything added in this revision compiles and passes lint; none of it has been exercised. In particular the reordering (show the new view, then retire the old) assumes a newly shown view covers the old one for the instant both are visible; check that in M0.

## 9. Revision 3: two RightKit passes compared

Revision 2 had not seen RightKit. Claude and GPT each rebuilt the plan around it, independently, from the same commit (`f3bef21`). Claude worked from a clone; GPT read files through the GitHub connector. Both reached the same main conclusion: all logic moves to RightKit, the app starts from the mandatory packages, and the starter becomes a donor. Each claim below was checked against the clone before it was kept. Nothing was compiled or run by either.

### Taken from GPT

| Point | What changed |
|---|---|
| A separate ownership contract, so the guide stays an order of work | File 05 |
| Catalogue minimum beside published version for every mandatory row | File 05 section 3 |
| The mpv backend belongs in `rightkit-playback`, the existing `media-playback` owner, not in a new crate | G4. Claude had proposed a new `rightkit-mpv`; one owner per capability decides it |
| `rightkit-playback`'s `SourceRegistry` and `SourceId` as the file grant | File 02 M3, command surface |
| `rightkit-engine-host` as the engine framework, not an option | File 02 M−1 |
| A domain crate for history, watchlist, progress and unified search. Claude's draft left that logic without a home | G8 |
| A separate streaming-server crate | G6 |
| Extend `@rightkit/media-ui` and evaluate `@rightkit/library-ui` before any new UI package | G7 |
| Generation-fenced grants that fail closed, `GUI_REQUIRED` for window-bound commands, lease rules for the streaming server, protocol limits for mpv | File 05 section 7 |
| Starter extraction map by function | File 05 section 8 |
| An explicit do-not-adopt list (`rightkit-web-session`, `rightkit-browser`, the fetch and generation crates) | File 05 section 4.2 |
| The gate ends at package; QA is `right-release qa --stage installed`. Claude's draft named `right-release dev` for the M0 build | Files 02 and 04 |
| A foundation phase before M0, named M−1 | File 02 section 3 |
| No low-level hooks or global key capture for shortcuts | File 05 section 4.2 |
| Supersession notes on files 00, 01, 03 and the starter README; README says private, GitHub says public | Kept |

### Taken from Claude

| Point | What changed |
|---|---|
| `rightkit-now-playing` already owns media keys and Now Playing, and `rightkit-power` owns sleep and resume | GPT's pack missed both and proposed extending `rightkit-media-control` with `souvlaki` |
| `deny.toml` refuses git sources, so `stremio-core` from git cannot ship; vendor and publish if there is no crates.io release | File 05 section 6. GPT raised provenance in general terms |
| `deny.toml` fails LGPL and ships LGPL ffmpeg only as a separate process, so in-process libmpv needs a ruling | GPT's pack kept the in-process fallback and `brew install mpv` |
| `ContentProfile` uses a data directory per slot, which on Windows is a separate WebView2 environment | M0a step 6 |
| `allowed_origins` is exact origins, with no log mode and no user agent setting | GPT's M0a still relied on off-list host cards and `userAgentMac`, which do not exist yet |
| Only ViewRight is on the DevTools allow-list; the isolation check is a hosted test page | M0a step 8 |
| DRM and sign-in are tested on the content windows that exist today, before G1 and G2 are built | GPT's order ported the lifecycle into RightKit first, which spends that work before knowing whether any service plays |
| The app is created from `desktop-app-template` with `right-release init`; the engine entry point stays in the app as the template has it | GPT placed the engine binary in RightKit |
| The hub is probably the PlayRight that RightKit already names | File 05 section 1 |
| Tests are journeys only; hostile-input cases are proved in the owning RightKit crate | File 04 |

### Not adopted

| Point | From | Why |
|---|---|---|
| "Version drift must be reconciled before dependency locking" | GPT | The checker reads the catalogue minimum as a floor (`ownership-mandatory-set.mjs:190-204`), so published pins above it pass. Worth knowing, not a blocker |
| `rightkit-media-control` as the OS media-session owner | GPT | It pauses other apps' players while a host records. `rightkit-now-playing` is the owner |
| The playback coordinator inside the domain crate, in the engine | GPT | Every confirmation it waits for arrives in the shell process, and switching between two services must not need the engine running. It stays with the service lifecycle (G2) |
| Port registry and lifecycle into RightKit before M0a | GPT | See above. Offered to Adrian as a decision in file 05 section 10 |
| New crates `rightkit-media-hub` and `rightkit-mpv`, new package `@rightkit/media-hub-ui` | Claude | Replaced by `rightkit-media-services`, a backend in `rightkit-playback`, and extensions of `@rightkit/media-ui` |
| `right-release dev` as the M0 build route | Claude | Step 1C of the gate contract moved dev outside the gate; the sealed package route is the one both documents now use |
| The streaming server inside the Stremio crate "until a second consumer" | Claude | That is the second-consumer rule APP-BOUNDARY retired |

### After both passes: reuse from CutRight, GenRight and ScrapeRight

Asked by the owner after the two passes. Neither pass had set this out. File 05 section 4.1 now does: `MediaPlayer` is already the one player inside `library-ui`, `media-gen-ui` and `video-ui`; `rightkit-playback` came out of ScrapeRight; `rightkit-engine-host` came out of GenRight; CutRight's `NativePlayer` has a host-driven session contract. The hub extends those. The one thing it does not take is CutRight's frame path (RGBA frames over IPC to a canvas), which suits an editor preview and not 4K playback. The three app repositories themselves were not readable, so anything still inside them and not yet in RightKit is unseen.

