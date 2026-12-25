#!/usr/bin/env node
// Assembles the gate-built app into <GATE_TARGET_DIR>/app: the app executable with the sidecars it starts from its own
// folder (src-tauri/binaries, staged by stage-sidecars and stage-mpv) under their plain names. Compiles nothing.
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const targetDir = process.env.GATE_TARGET_DIR || process.env.CARGO_TARGET_DIR || join(root, "target");
const host = /^host: (.+)$/m.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8", windowsHide: true }))?.[1]?.trim();
if (!host) throw new Error("stage-app: rustc -vV printed no host triple");
const ext = host.includes("windows") ? ".exe" : "";
const exe = [join(targetDir, host, "release"), join(targetDir, "release")].map((d) => join(d, `playright${ext}`)).find(existsSync);
if (!exe) throw new Error(`stage-app: no playright${ext} in ${targetDir}`);
const app = join(targetDir, "app");
rmSync(app, { recursive: true, force: true });
mkdirSync(app, { recursive: true });
copyFileSync(exe, join(app, `playright${ext}`));
const bins = join(root, "src-tauri", "binaries");
for (const file of readdirSync(bins)) {
  const plain = file.replace(`-${host}`, "");
  if (plain !== file) copyFileSync(join(bins, file), join(app, plain));
}
console.log(`stage-app: ${app}: ${readdirSync(app).join(", ")}`);
