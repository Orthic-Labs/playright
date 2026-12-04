# Unified Media Hub — consolidated pack

2026-12-04 · revision 3 final · Windows 11 and macOS 14+ · Rust, Tauri 2, React, built on RightKit

One desktop app instead of a browser full of streaming tabs: Netflix, Prime Video, JioHotstar, Apple TV, YouTube and SoundCloud as signed-in web views that are released when you are not watching them, plus a Netflix-style home for Stremio with a native mpv player.

This pack merges three earlier design packs and two later consolidations of them (one from Gemini, one from GPT). Revision 2 folds in both models' reviews of revision 1; what was accepted and what was not is in `docs/00-REVIEW.md` section 8. Revision 3 moves the plan onto RightKit, read at `bogusyogi/rightkit` commit `f3bef21`: all logic goes into RightKit, the app starts from its mandatory packages, and the playback pieces CutRight, GenRight and ScrapeRight already put there are reused. It merges two independent RightKit passes (Claude's and GPT's); `docs/00-REVIEW.md` section 9 records what was taken from each. The starter is kept as a donor and reference, not a runnable base. **Nothing here has been run on Windows or macOS, and no service has been tested.**

## Contents

| Path | What it is | Read it when |
|---|---|---|
| `docs/00-REVIEW.md` | What each source got right and wrong, an 18-point fact check, every conflict with the decision taken, the revision 2 changes, and the comparison of the two revision 3 passes | Once, to trust or challenge the decisions |
| `docs/01-ARCHITECTURE.md` | The design (revision 2), with a revision 3 note at the top listing what file 05 changes | First |
| `docs/02-IMPLEMENTATION-GUIDE.md` | The order of work: foundation M−1, then M0 to M6, with steps, acceptance and the command surface | When building |
| `docs/03-RESEARCH.md` | Dependencies, projects to read, and the Tauri facts the design relies on, each marked by how it was checked | When checking a claim or borrowing code |
| `docs/04-VERIFICATION.md` | The blank M0 matrix, functional and security tests, test media, performance protocol, the gate order and 15 RightKit journeys | During every milestone |
| `docs/05-RIGHTKIT-INTEGRATION.md` | The ownership contract: the boundary, every mandatory row, what is reused from CutRight, GenRight and ScrapeRight, the gaps G1 to G8, process model, extraction map, blockers and the owner's decisions | Before implementation; it wins any conflict |
| `templates/compatibility-result.json` | One result file per platform and service | During M0 |
| `starter/` | Historical R2 Tauri prototype for extracting behavior into RK; not the production base | During extraction |

## Seven things to know

1. **Nobody knows yet which services will play.** The three source packs disagreed (one claimed all six work on Windows and that macOS mostly fails, one argued macOS is fine, one said it was unknown) and none had tested. M0 answers it on your machines with your accounts before any UI is built.
2. **Two playback paths, permanently separate.** Paid services play in the OS web view with its DRM; nothing can be extracted or improved. Stremio streams and local files play in mpv, which is where native quality is real.
3. **The saving is one live site instead of six.** A playing service costs what a browser tab costs. The hub never holds more than one visible service, one paused one and one playing music; everything else has no web view at all, and sign-ins stay on disk.
4. **Google will probably refuse sign-in inside the app.** Plan for YouTube signed out, or opened in your browser.
5. **Several "facts" in the source material were wrong or out of date,** including in the two consolidations. The important ones: the libmpv plugin's licence and macOS status, one cited reference project that is something else entirely, the streaming server's backend, the profile API, how navigation tracking works, and an isolation test that cannot fail. Details in `docs/00-REVIEW.md`.
6. **The starter compiled in revision 2; it has never been run. Nothing in revision 3 is implemented, compiled or run.** Every RightKit name, version and path cited was checked against a clone at `f3bef21`.
7. **RightKit has no mpv, Stremio or embedded web view code yet.** Eight gaps (G1 to G8) are built there first, as extensions of existing owners where one exists.

## Decisions that are yours

| Decision | Default taken here |
|---|---|
| If a service will not embed, what then? | **Undecided until M0.** Options in order: a licensed embedded runtime if core services fail, your browser with a visible badge, or unsupported. Nothing is applied for you |
| Foundation and Harbor reuse | RightKit's mandatory packages and `desktop-app-template`. Harbor is a reuse audit for the player backend (M0d) |
| mpv in a helper process, even if that means a separate player window on macOS? | Helper only. In-process libmpv links LGPL code, which RightKit's licence policy fails, so it needs your ruling |
| Is an indexed local media library in scope? | No. mpv opens local files from M3; a library is extra |
| TMDB key for "which service has this title"? | Optional, off until you add one |
| Is torrent-backed streaming wanted at all? | Optional, off until first use, with a warning |
| Minimum OS | Windows 11, macOS 14 (per-service profiles need 14) |
| Name, repository, visibility, distribution, paid or free | Assumed: the hub is the PlayRight RightKit already names, private, R2, licence wired and disabled. Yours to confirm (`docs/05` section 10) |
| New RightKit crate names, `stremio-core` vendoring, Tauri 2.13, test DRM before building the lifecycle | See `docs/05` section 10 for each default |

## Start

1. Read `docs/01-ARCHITECTURE.md` and the normative `docs/05-RIGHTKIT-INTEGRATION.md`.
2. Settle the decisions in `docs/05` section 10.
3. Do M−1 in `docs/02-IMPLEMENTATION-GUIDE.md`: create the app from `desktop-app-template`, move the pins, Class A green. No starter build.
4. Do M0 on the installed package, filling in `docs/04-VERIFICATION.md`.

The product design stands. What is missing is the RightKit work and evidence from your two machines. No RightKit change, build or publication was made for this pack.
