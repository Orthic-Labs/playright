# Stream Third-Party Notices

Build provenance: Stream 0.1.0, effective 2026-10-24.
inputs: pnpm-lock.yaml sha256 2315158b74e9fbde632974ec5c2c02e69c1f0a078f6ad9917764d0681f577ab8; Cargo.lock sha256 84a4e1574d5f2d91976bc9a1c3e2775cdd7ea08340afd2c2e2b1a3cc8814a81d; legal/THIRD_PARTY_NPM_LICENSES.html sha256 d236727a5308cad97ead3407aa9c2f62a91d6b9c1914baf7403b12a686649922.
generated-by=@rightkit/legal legal-snapshot from legal/NOTICES.template.md

Stream includes third-party software that stays under its own licences. This notice does not reduce any permission those licences grant.

## npm packages

The production npm packages bundled into the Stream interface, with their licence texts, are in the appendix THIRD_PARTY_NPM_LICENSES.html (sha256 above). RightKit packages (`@rightkit/*`) are Damned Ventures LLC software under the Right Suite licence documents and are not listed there.

## Rust crates

The Rust crates linked into the Stream program are exactly those locked by Cargo.lock (sha256 above); each crate's licence is declared in its manifest on crates.io.

## mpv and FFmpeg

Stream bundles a build of mpv (https://mpv.io) with FFmpeg (https://ffmpeg.org) and other libraries:
`mpv.exe` on Windows, `mpv.app` on macOS. Those builds are distributed under the GNU General Public License,
version 3 or later (parts of it under GPLv2+/LGPLv2.1+). Stream runs it as a separate helper process.
The exact source of each bundled build is identified in `scripts/stage-mpv.mjs` (archive name and SHA-256);
the corresponding source code is available from the mpv and FFmpeg projects, and on request from the publisher
for three years from distribution.

## librqbit (stream server sidecar)

`playright-stream-server` uses librqbit (Apache-2.0) and its dependencies under their respective licences.
