#!/usr/bin/env bash
# Dev build of the desktop app for the dev-build workflow (CI runners only): unsigned, no updater artifacts (a dev
# build never holds the suite updater key). Windows: the NSIS installer. macOS: PlayRight.app zipped. Staged in dist-dev/.
set -euo pipefail
cd "$(dirname "$0")/.."

host="$(rustc -vV | sed -n 's/^host: //p')"
test -n "$host"
ext=""
case "$host" in *windows*) ext=".exe" ;; esac

pnpm run build
TARGET_DIR="${CARGO_TARGET_DIR:-${GATE_TARGET_DIR:-target}}"
cargo build --locked --release -p playright-engine -p playright-stream-server
mkdir -p src-tauri/binaries
cp "$TARGET_DIR/release/playright-engine$ext" "src-tauri/binaries/playright-engine-$host$ext"
cp "$TARGET_DIR/release/playright-stream-server$ext" "src-tauri/binaries/playright-stream-server-$host$ext"
# Windows bundles mpv beside the app (tauri.windows.conf.json externalBin binaries/mpv): one pinned, hash-checked build.
case "$host" in *windows*) node scripts/stage-mpv.mjs --target "$host" ;; esac

overrides='{"build":{"beforeBuildCommand":""},"bundle":{"createUpdaterArtifacts":false}}'
rm -rf dist-dev && mkdir -p dist-dev
case "$host" in
  *apple-darwin)
    pnpm exec tauri build --ci --bundles app --config "$overrides"
    ditto -c -k --keepParent "$TARGET_DIR/release/bundle/macos/PlayRight.app" dist-dev/PlayRight-macos.zip
    ;;
  *windows*)
    pnpm exec tauri build --ci --bundles nsis --config "$overrides"
    cp "$TARGET_DIR/release/bundle/nsis/"*-setup.exe dist-dev/
    ;;
  *) echo "dev-app: no dev build for $host" >&2; exit 1 ;;
esac
git rev-parse HEAD > dist-dev/commit.txt
