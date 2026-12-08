#!/usr/bin/env node
// Stages the Windows mpv helper for bundling: downloads one pinned build, verifies the archive and the executable
// against pinned SHA-256 digests, and writes src-tauri/binaries/mpv-<target>.exe, which Tauri bundles as the
// externalBin `binaries/mpv` (installed next to the app as mpv.exe).
//
//   node scripts/stage-mpv.mjs [--target x86_64-pc-windows-msvc]
//
// The build is shinchiro's mpv-winbuild-cmake (https://github.com/shinchiro/mpv-winbuild-cmake), as mirrored on
// SourceForge (mpv-player-windows). It is a GPL build of mpv and FFmpeg shipped as a separate process; its notices and
// source offer belong in legal/THIRD_PARTY_NOTICES.md. To move the pin: change ASSET and both digests together, after
// downloading and hashing the new archive yourself.
//
// Needs Node 22 and `7z` on PATH (GitHub's Windows runners) or Windows' own tar.exe (bsdtar). No npm dependencies.

import { createHash } from "node:crypto";
import { createReadStream, existsSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { copyFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { pipeline } from "node:stream/promises";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const ASSET = "mpv-x86_64-20261108-git-55d3feb45c.7z";
const ARCHIVE_SHA256 = "465faafbf90527421ccc304870f02e59f3f47d3361a6f526ef95f40f8f2c2459";
const EXE_SHA256 = "4339290369818126ff221b40c32b59ea768678418ca66e9cfce9ff4c478b3571";
const MIRRORS = [
  `https://downloads.sourceforge.net/project/mpv-player-windows/64bit/${ASSET}`,
  `https://master.dl.sourceforge.net/project/mpv-player-windows/64bit/${ASSET}?viasf=1`,
  `https://sourceforge.net/projects/mpv-player-windows/files/64bit/${ASSET}/download`,
];
const SUPPORTED_TARGETS = new Set(["x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"]);

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

function arg(name, fallback) {
  const i = process.argv.indexOf(name);
  return i >= 0 && process.argv[i + 1] ? process.argv[i + 1] : fallback;
}

async function sha256(path) {
  const hash = createHash("sha256");
  await pipeline(createReadStream(path), hash);
  return hash.digest("hex");
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function download(dest) {
  let lastError;
  for (let attempt = 0; attempt < 4; attempt++) {
    for (const url of MIRRORS) {
      try {
        // curl, not fetch: Node's fetch has crashed mid-download on the Windows runners (undici assert).
        execFileSync("curl", ["--fail", "--location", "--silent", "--show-error", "--retry", "3", "--connect-timeout", "30", "--user-agent", "stage-mpv/1", "--output", dest, url], { stdio: "inherit" });
        const digest = await sha256(dest);
        if (digest === ARCHIVE_SHA256) return;
        throw new Error(`archive digest ${digest} does not match the pin`);
      } catch (e) {
        lastError = e;
        console.warn(`stage-mpv: ${new URL(url).host}: ${e.message}`);
      }
    }
    await sleep(2000 * 2 ** attempt);
  }
  throw new Error(`could not download ${ASSET}: ${lastError?.message}`);
}

async function main() {
  const target = arg("--target", "x86_64-pc-windows-msvc");
  if (!SUPPORTED_TARGETS.has(target)) {
    throw new Error(`no pinned mpv build for ${target}; mpv is staged for Windows x64 only`);
  }
  const out = join(root, "src-tauri", "binaries", `mpv-${target}.exe`);
  if (existsSync(out) && (await sha256(out)) === EXE_SHA256) {
    console.log(`stage-mpv: ${out} is already the pinned build`);
    return;
  }
  const work = mkdtempSync(join(tmpdir(), "stage-mpv-"));
  try {
    const archive = join(work, ASSET);
    await download(archive);
    const extracted = join(work, "x");
    // Only mpv.exe: the build is one static executable. d3dcompiler_43.dll is for Windows releases older than the
    // Windows 11 minimum, and the updater and installer scripts are not shipped.
    // 7z where it is installed (GitHub's Windows runners); otherwise Windows' own bsdtar, whose libarchive reads 7z.
    try {
      execFileSync("7z", ["x", "-y", `-o${extracted}`, archive, "mpv.exe"], { stdio: "ignore" });
    } catch (e) {
      if (e?.code !== "ENOENT") throw e;
      mkdirSync(extracted, { recursive: true });
      const tar = join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe");
      execFileSync(tar, ["-xf", archive, "-C", extracted, "mpv.exe"], { stdio: "ignore" });
    }
    const exe = join(extracted, "mpv.exe");
    const digest = await sha256(exe);
    if (digest !== EXE_SHA256) throw new Error(`mpv.exe digest ${digest} does not match the pin`);
    mkdirSync(dirname(out), { recursive: true });
    await copyFile(exe, out);
    console.log(`stage-mpv: staged ${ASSET} as ${out}`);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

main().catch((e) => {
  console.error(`stage-mpv: ${e.message}`);
  process.exit(1);
});
