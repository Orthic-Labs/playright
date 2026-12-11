#!/usr/bin/env node
// Copies the engine and stream-server release binaries into src-tauri/binaries under Tauri's externalBin names
// (<name>-<host triple>[.exe]). The gate's b and build steps run it after compiling the two crates, because the app
// crate's build script refuses a missing externalBin. Compiles nothing.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const targetDir = process.env.CARGO_TARGET_DIR || process.env.GATE_TARGET_DIR || join(root, "target");
const host = /^host: (.+)$/m.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8", windowsHide: true }))?.[1]?.trim();
if (!host) throw new Error("stage-sidecars: rustc -vV printed no host triple");
const ext = host.includes("windows") ? ".exe" : "";
const out = join(root, "src-tauri", "binaries");
mkdirSync(out, { recursive: true });
for (const name of ["playright-engine", "playright-stream-server"]) {
  copyFileSync(join(targetDir, "release", name + ext), join(out, `${name}-${host}${ext}`));
}
console.log(`stage-sidecars: ${host}`);
