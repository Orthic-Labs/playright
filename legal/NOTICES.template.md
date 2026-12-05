# PlayRight Third-Party Notices

Build provenance: PlayRight {{version}}, effective {{effectiveDate}}.
inputs: pnpm-lock.yaml sha256 {{lock}}; Cargo.lock sha256 {{cargoLock}}; legal/THIRD_PARTY_NPM_LICENSES.html sha256 {{npmAppendix}}.
generated-by=@rightkit/legal legal-snapshot from legal/NOTICES.template.md

PlayRight includes third-party software that stays under its own licences. This notice does not reduce any permission those licences grant.

## npm packages

The production npm packages bundled into the PlayRight interface, with their licence texts, are in the appendix THIRD_PARTY_NPM_LICENSES.html (sha256 above). RightKit packages (`@rightkit/*`) are Damned Ventures LLC software under the Right Suite licence documents and are not listed there.

## Rust crates

The Rust crates linked into the PlayRight program are exactly those locked by Cargo.lock (sha256 above); each crate's licence is declared in its manifest on crates.io.

## mpv and FFmpeg (Windows builds only)

The Windows installer bundles `mpv.exe`, a build of mpv (https://mpv.io) that statically links FFmpeg
(https://ffmpeg.org) and other libraries. That build is distributed under the GNU General Public License,
version 3 or later (parts of it under GPLv2+/LGPLv2.1+). PlayRight runs it as a separate helper process.
The exact source of the bundled build is identified in `scripts/stage-mpv.mjs` (archive name and SHA-256);
the corresponding source code is available from the mpv and FFmpeg projects, and on request from the publisher
for three years from distribution. macOS builds do not bundle mpv; they use an mpv the user has installed.

## librqbit (stream server sidecar)

`playright-stream-server` uses librqbit (Apache-2.0) and its dependencies under their respective licences.
