# PlayRight

One desktop app instead of a browser full of streaming tabs: Netflix, Prime Video, JioHotstar, Apple TV, YouTube and SoundCloud as signed-in web views that are released when you are not watching them, plus a Netflix-style home for Stremio add-ons with a native mpv player. The design targets Windows 11 and macOS 14+ and is built on RightKit.

**Status: design, with code that has not yet been run end to end.** The repository holds the design pack in [`plan/`](plan/) and the code for it. According to [`docs/HANDOFF.md`](docs/HANDOFF.md) (updated 4 December 2026), milestones M−1 to M6 are implemented but only compiled, no feature has been seen working end to end, and the current pipeline has produced no signed builds or QA receipts. The repository has no release.

## Plan

The current plan is the Unified Media Hub pack, revision 3 final (2026-12-04), in [`plan/`](plan/):

- [`plan/README.md`](plan/README.md): overview and decisions.
- [`plan/docs/01-ARCHITECTURE.md`](plan/docs/01-ARCHITECTURE.md): the design.
- [`plan/docs/02-IMPLEMENTATION-GUIDE.md`](plan/docs/02-IMPLEMENTATION-GUIDE.md): milestones M−1 to M6.
- [`plan/docs/05-RIGHTKIT-INTEGRATION.md`](plan/docs/05-RIGHTKIT-INTEGRATION.md): RightKit ownership contract (normative).
- `plan/starter/`: historical R2 prototype, removed 2026-12-04 (still inside `plan/unified-media-hub-pack-r3-final.zip`).
- [`plan/unified-media-hub-pack-r3-final.zip`](plan/unified-media-hub-pack-r3-final.zip): the pack as received.

## Code

- `src-tauri/`: the Tauri shell.
- `crates/engine`, `crates/stream-server`, `crates/protocol`: the engine and stream-server sidecars and their shared protocol types.
- `kit/`: the gap crates from the plan not yet moved into RightKit (`stream-server`, `stremio`).
- `src/`: the React user interface.

## Superseded

Revision 0.1 of 24 October 2026 is kept in [`docs/archive/`](docs/archive/). Items in it that the R3 plan does not carry forward:

- Spotify playback through `librespot` (R3 has music only as SoundCloud or YouTube web views).
- An indexed local media library (R3: out of v1; mpv opens local files).
- A typed local agent interface (R3 has the RightKit M22 headless CLI instead).
- Its idle targets (under 150 MiB Windows, 80 MiB macOS); R3 uses 180 MiB for the whole tree.

Maintained by Orthic Labs.
