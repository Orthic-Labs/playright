# PlayRight Third-Party Notices

Build provenance: PlayRight 0.1.0, effective 2026-10-24.
inputs: pnpm-lock.yaml sha256 dd42afc8a64ffb520e455f6f8de5b7e3ac7b21ace4c32591ebcfb832cc61e622; Cargo.lock sha256 51fdca671ea0b7d5e21df92466eb46f07ab0d885736aeed5a925046e4171fd28; legal/THIRD_PARTY_NPM_LICENSES.html sha256 ad84ce9c68b737bf3f71c5ebe87e1e8195f0fc1989ba102f71853099d8e92e3d.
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
