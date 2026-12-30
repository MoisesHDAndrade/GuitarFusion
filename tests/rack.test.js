import test from "node:test";
import assert from "node:assert/strict";
import { DEFAULT_RACK_ORDER, moveRackEffect, normalizeRackOrder, normalizeRackSelection, normalizeVoiceSelection } from "../src/rack.js";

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

test("selected modules include active effects from old and inconsistent presets", () => {
  const settings = { eq: { enabled: true }, delay: { enabled: true }, gate: { enabled: false } };
  assert.deepEqual(normalizeRackSelection(undefined, settings), ["eq", "delay"]);
  assert.deepEqual(normalizeRackSelection(["gate", "unknown", "gate"], settings), ["gate", "eq", "delay"]);
  assert.deepEqual(normalizeRackSelection([], {}), []);
});

test("voice selection preserves enabled modules and optional bypassed modules", () => {
  const voice = { autotune: true, compressionEnabled: true, compression: 0.3, chorus: { enabled: false } };
  assert.deepEqual(normalizeVoiceSelection(undefined, voice), ["pitch", "compressor"]);
  assert.deepEqual(normalizeVoiceSelection(["chorus"], voice), ["pitch", "compressor", "chorus"]);
});