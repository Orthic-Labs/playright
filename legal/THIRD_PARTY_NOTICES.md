# Stream Third-Party Notices

Build provenance: Stream 0.1.3, effective 2026-10-24.
inputs: pnpm-lock.yaml sha256 3223a987243ec24299faf0cc99cb6c42a06ea67448ea9f04cf926a6f3ba2d907; Cargo.lock sha256 a8117e3732776b2f807878c48b2bc1e910adb3a4105fa800c51d5b81b555eeed; legal/THIRD_PARTY_NPM_LICENSES.html sha256 01fee81182d11d7d8e7af36cc8b1bd7b7047adae3b5ffcc614123d0f1c016f75.
generated-by=@rightkit/legal legal-snapshot from legal/NOTICES.template.md

Stream's own source code is licensed under the Apache License 2.0. Stream includes third-party software that stays under its own licences. This notice does not reduce any permission those licences grant.

## npm packages

The production npm packages bundled into the Stream interface, with their licence texts, are in the appendix THIRD_PARTY_NPM_LICENSES.html (sha256 above). RightKit packages (`@rightkit/*`) are not listed there; each declares its licence in its own package manifest.

## Fonts

The interface bundles Inter and Instrument Serif, each under the SIL Open Font License 1.1. Their copyright notices and the licence text are in THIRD_PARTY_NPM_LICENSES.html.

## Service names and icons

The names and icons of the streaming services and of Stremio belong to their owners. The app loads the icons from each service's own site; they are not part of this repository, and the Apache License does not cover them.

## Rust crates

The Rust crates linked into the Stream program are exactly those locked by Cargo.lock (sha256 above); each crate's licence is declared in its manifest on crates.io.

## mpv and FFmpeg

Stream bundles a build of mpv (https://mpv.io) with FFmpeg (https://ffmpeg.org) and other libraries:
`mpv.exe` on Windows, `mpv.app` on macOS. Those builds are distributed under the GNU General Public License,
version 3 or later (parts of it under GPLv2+/LGPLv2.1+). The Apache License does not apply to them.
Stream runs mpv as a separate helper process and does not link it.

- Windows x64: mpv git build `55d3feb45c`, `mpv-x86_64-20261108-git-55d3feb45c.7z`, a GPL build made with
  shinchiro's mpv-winbuild-cmake, release https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261108,
  downloaded from the SourceForge mirror https://sourceforge.net/projects/mpv-player-windows/files/64bit/.
  Archive SHA-256 `465faafbf90527421ccc304870f02e59f3f47d3361a6f526ef95f40f8f2c2459`;
  `mpv.exe` SHA-256 `4339290369818126ff221b40c32b59ea768678418ca66e9cfce9ff4c478b3571`.
  mpv source: https://github.com/mpv-player/mpv/tree/55d3feb45c3dda1afd02b3087d3463c57d6514f7.
  The same release publishes FFmpeg builds of FFmpeg commit `1ddef7d76`:
  https://github.com/FFmpeg/FFmpeg/commit/1ddef7d76.
- macOS (Apple silicon): mpv 0.42.0, `mpv-v0.42.0-macos-15-arm.zip`, the mpv project's own release
  https://github.com/mpv-player/mpv/releases/tag/v0.42.0.
  Archive SHA-256 `be1b8d2445e6880860869c080b8710dee189721f1fa4689840db6a2c10d7be69`.
  mpv source: https://github.com/mpv-player/mpv/tree/b0841e8c4d156b8403dc1876c4cbd9011eb583f3.

The Windows pins are set in `right-release.config.json`, the macOS pin in `scripts/stage-mpv.mjs`. The corresponding source code is available from the mpv and
FFmpeg projects, and on request from the publisher for three years from distribution.

Open point: the FFmpeg configure options of both builds, and the FFmpeg revision linked into each `mpv`
program, are not recorded here.

## librqbit (stream server sidecar)

`playright-stream-server` uses librqbit (Apache-2.0) and its dependencies under their respective licences.
