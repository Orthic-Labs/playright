# Stream

Formerly PlayRight; the internal id is still `playright`.

One desktop app instead of a browser full of streaming tabs: Netflix, Prime Video, JioHotstar, Apple TV, YouTube, YouTube Music and SoundCloud as signed-in web views that are released when you are not watching them, plus a Netflix-style home for Stremio add-ons with a native mpv player. The design targets Windows 11 and macOS 15+ and is built on RightKit.

**Status: in use by its owner; not released.** On Windows 11 and on an Apple silicon Mac, Prime Video, JioHotstar, Apple TV, YouTube and SoundCloud open and play; each result, and what it does not cover yet, is in [`docs/compatibility/`](docs/compatibility/). Netflix is untested. Stremio streams, direct and torrent, play inside the window on Windows (journey J-007); on the Mac they play in the player's own window. [`docs/HANDOFF.md`](docs/HANDOFF.md) has the details and the open items.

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
- `kit/`: the gap crates from the plan, not yet moved into RightKit.
- `src/`: the React user interface.

## Superseded

Revision 0.1 of 24 October 2026 is kept in [`docs/archive/`](docs/archive/). Items in it that the R3 plan does not carry forward:

- Spotify playback through `librespot` (R3 has music only as SoundCloud or YouTube web views).
- An indexed local media library (R3: out of v1; mpv opens local files).
- A typed local agent interface (R3 has the RightKit M22 headless CLI instead).
- Its idle targets (under 150 MiB Windows, 80 MiB macOS); R3 uses 180 MiB for the whole tree.

## Licence

Stream's source code is licensed under the [Apache License 2.0](LICENSE); see [NOTICE](NOTICE).
The Stream, PlayRight and Orthic Labs names and logos are not covered by that licence (Apache-2.0 section 6).

The app bundles mpv, with FFmpeg, as a separate program under the GPL, not under the Apache licence; see [`legal/NOTICES.template.md`](legal/NOTICES.template.md).

Maintained by Orthic Labs.
