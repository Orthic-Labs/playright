# Stream Third-Party Notices

Build provenance: Stream {{version}}, effective {{effectiveDate}}.
inputs: pnpm-lock.yaml sha256 {{lock}}; Cargo.lock sha256 {{cargoLock}}; legal/THIRD_PARTY_NPM_LICENSES.html sha256 {{npmAppendix}}.
generated-by=@rightkit/legal legal-snapshot from legal/NOTICES.template.md

Stream's own source code is licensed under the Apache License 2.0. Stream includes third-party software that stays under its own licences. This notice does not reduce any permission those licences grant.

## npm packages

The production npm packages bundled into the Stream interface, with their licence texts, are in the appendix THIRD_PARTY_NPM_LICENSES.html (sha256 above). RightKit packages (`@rightkit/*`) are not listed there; each declares its licence in its own package manifest.

## Rust crates

The Rust crates linked into the Stream program are exactly those locked by Cargo.lock (sha256 above); each crate's licence is declared in its manifest on crates.io.

## mpv and FFmpeg

Stream bundles a build of mpv (https://mpv.io) with FFmpeg (https://ffmpeg.org) and other libraries:
`mpv.exe` on Windows, `mpv.app` on macOS. Those builds are distributed under the GNU General Public License,
version 3 or later (parts of it under GPLv2+/LGPLv2.1+). The Apache License does not apply to them.
Stream runs mpv as a separate helper process and does not link it.

- Windows x64: `mpv-x86_64-20261108-git-55d3feb45c.7z`, a GPL build made with shinchiro's mpv-winbuild-cmake
  (https://github.com/shinchiro/mpv-winbuild-cmake), downloaded from
  https://sourceforge.net/projects/mpv-player-windows/files/64bit/.
  Archive SHA-256 `465faafbf90527421ccc304870f02e59f3f47d3361a6f526ef95f40f8f2c2459`;
  `mpv.exe` SHA-256 `4339290369818126ff221b40c32b59ea768678418ca66e9cfce9ff4c478b3571`.
  mpv source, at the commit named in the archive file name: https://github.com/mpv-player/mpv/tree/55d3feb45c.
- macOS (Apple silicon): `mpv-v0.42.0-macos-15-arm.zip`, the mpv project's own release, downloaded from
  https://github.com/mpv-player/mpv/releases/tag/v0.42.0.
  Archive SHA-256 `be1b8d2445e6880860869c080b8710dee189721f1fa4689840db6a2c10d7be69`.
  mpv source: https://github.com/mpv-player/mpv/tree/v0.42.0.

These pins are set in `scripts/stage-mpv.mjs`. It does not record the FFmpeg version or the configure options
of either build. The corresponding source code is available from the mpv and FFmpeg projects, and on request
from the publisher for three years from distribution.

## librqbit (stream server sidecar)

`playright-stream-server` uses librqbit (Apache-2.0) and its dependencies under their respective licences.
