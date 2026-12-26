#!/usr/bin/env node
// Stages the Mac's mpv for bundling: the mpv project's own release, verified against a pinned SHA-256 digest and unpacked
// as src-tauri/binaries/mpv.app, with mpv's licence text, which its makers leave out. right-release puts it in the app's
// Contents/Helpers and signs it (macPackage.helperApps). It runs as a separate process; its notices and source links are
// in legal/THIRD_PARTY_NOTICES.md.
//
// Windows mpv is a sidecar row in right-release.config.json. This file goes when right-release can unpack an .app that
// sits two archives deep. On any other system it does nothing.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ASSET = "mpv-v0.42.0-macos-15-arm.zip";
const SHA256 = "be1b8d2445e6880860869c080b8710dee189721f1fa4689840db6a2c10d7be69";
const URL = `https://github.com/mpv-player/mpv/releases/download/v0.42.0/${ASSET}`;

const run = (cmd, ...args) => execFileSync(cmd, args, { stdio: "inherit" });

if (process.platform === "darwin") {
  const bins = join(resolve(dirname(fileURLToPath(import.meta.url)), ".."), "src-tauri", "binaries");
  const app = join(bins, "mpv.app");
  const mark = join(bins, "mpv.app.pin");
  const licence = join(bins, "..", "..", "assets", "mpv", "LICENSE.GPL");
  if (existsSync(join(app, "Contents", "Resources", "LICENSE.GPL")) && existsSync(mark) && readFileSync(mark, "utf8") === SHA256) {
    console.log(`stage-mpv: ${app} is already the pinned build`);
  } else {
    const work = mkdtempSync(join(tmpdir(), "stage-mpv-"));
    try {
      const archive = join(work, ASSET);
      run("curl", "--fail", "--location", "--silent", "--show-error", "--retry", "3", "--connect-timeout", "30", "--output", archive, URL);
      const digest = createHash("sha256").update(readFileSync(archive)).digest("hex");
      if (digest !== SHA256) throw new Error(`archive digest ${digest} does not match the pin`);
      run("ditto", "-xk", archive, work);
      run("tar", "-xzf", join(work, "mpv.tar.gz"), "-C", work);
      mkdirSync(bins, { recursive: true });
      rmSync(mark, { force: true });
      rmSync(app, { recursive: true, force: true });
      run("ditto", join(work, "mpv.app"), app);
      copyFileSync(licence, join(app, "Contents", "Resources", "LICENSE.GPL"));
      writeFileSync(mark, SHA256);
      console.log(`stage-mpv: staged ${ASSET} as ${app}`);
    } finally {
      rmSync(work, { recursive: true, force: true });
    }
  }
  // mpv's archive leaves empty placeholders beside its program; codesign takes any file there for unsigned code.
  for (const dir of ["MacOS", "MacOS/lib"]) rmSync(join(app, "Contents", dir, ".gitkeep"), { force: true });
}
