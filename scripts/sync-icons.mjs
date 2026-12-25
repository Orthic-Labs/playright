import { copyFileSync } from "node:fs";
import { resolve } from "node:path";

const kit = resolve("assets/brand/Stream");
const desktop = resolve("src-tauri/icons");
for (const file of ["32x32.png", "128x128.png", "128x128@2x.png", "icon.png"]) {
  copyFileSync(resolve(kit, "Windows", file), resolve(desktop, file));
}
copyFileSync(resolve(kit, "Windows/Stream.ico"), resolve(desktop, "icon.ico"));
copyFileSync(resolve(kit, "macOS/Stream.icns"), resolve(desktop, "icon.icns"));
copyFileSync(resolve(kit, "macOS/Stream.png"), resolve("assets/brand/icon-mac.png"));
