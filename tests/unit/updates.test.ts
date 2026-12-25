import assert from "node:assert/strict";
import { test } from "node:test";
import { createAutoUpdateClient } from "@rightkit/app-update";
import { updatePolicy } from "../../src/lib/updatePolicy.ts";

for (const tier of ["patch", "update"]) {
  test(`anyone may install a release of tier "${tier}"`, async () => {
    let installed = 0;
    const update = { version: "9.9.9", rawJson: { tier }, downloadAndInstall: async () => void installed++ };
    const client = createAutoUpdateClient({ check: async () => update, ...updatePolicy });
    const found = await client.checkOnce();
    assert.equal(found.kind === "available" && found.eligible, true);
    assert.equal(installed, 0, "a check installs nothing");
    assert.equal((await client.installAvailable()).kind, "ready");
    assert.equal(installed, 1);
  });
}
