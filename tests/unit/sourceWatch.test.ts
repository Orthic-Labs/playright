import assert from "node:assert/strict";
import { test } from "node:test";
import { watch, type Watched } from "../../src/lib/sourceWatch.ts";

const playing: Watched = { active: true, state: { status: "playing", buffering: false } };
const dead: Watched = { active: true, state: { status: "error", buffering: false } };
const gone: Watched = { active: false };

test("a source that dies while it is being opened is still taken over", () => {
  let failed = watch(false, true, dead).failed;
  failed = watch(failed, true, gone).failed;
  assert.equal(failed, true);
  assert.equal(watch(failed, false, gone).move, "takeOver");
});

test("a source that dies later is taken over, and a closed player is not", () => {
  assert.equal(watch(false, false, playing).move, "healthy");
  const { failed } = watch(false, false, dead);
  assert.equal(watch(failed, false, gone).move, "takeOver");
  assert.equal(watch(false, false, gone).move, "close");
});

test("loading and buffering start the stall clock", () => {
  assert.equal(watch(false, false, { active: true, state: { status: "loading", buffering: false } }).move, "waiting");
  assert.equal(watch(false, false, { active: true, state: { status: "playing", buffering: true } }).move, "waiting");
});
