import test from "node:test";
import assert from "node:assert/strict";
import { DEFAULT_RACK_ORDER, moveRackEffect, normalizeRackOrder } from "../src/rack.js";

test("rack order validates saved data and falls back for old presets", () => {
  assert.deepEqual(normalizeRackOrder(undefined), DEFAULT_RACK_ORDER);
  assert.deepEqual(normalizeRackOrder(Array(9).fill("gate")), DEFAULT_RACK_ORDER);
  assert.deepEqual(normalizeRackOrder([...DEFAULT_RACK_ORDER].reverse()), [...DEFAULT_RACK_ORDER].reverse());
});

test("rack effects can move in both directions without changing the original", () => {
  const original = [...DEFAULT_RACK_ORDER];
  const moved = moveRackEffect(original, "gate", 3);
  assert.deepEqual(moved.slice(0, 4), ["compressor", "overdrive", "distortion", "gate"]);
  assert.deepEqual(moveRackEffect(moved, "gate", 0), original);
  assert.deepEqual(original, DEFAULT_RACK_ORDER);
});