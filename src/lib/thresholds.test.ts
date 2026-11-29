import assert from "node:assert/strict";
import { test } from "node:test";

import { moveThreshold, thresholdPatch, tiltRange, turnRange } from "./thresholds.ts";

const current = { startDeg: 6, fullSpeedDeg: 14, turnDeg: 14 };

test("a threshold moves to the half degree", () => {
  assert.deepEqual(moveThreshold("start", 7.3, current), { ...current, startDeg: 7.5 });
  assert.deepEqual(moveThreshold("full", 18.8, current), { ...current, fullSpeedDeg: 19 });
  assert.deepEqual(moveThreshold("turn", 20.2, current), { ...current, turnDeg: 20 });
});

test("both sides of the centre give the same thresholds", () => {
  assert.deepEqual(moveThreshold("start", -7.3, current), moveThreshold("start", 7.3, current));
  assert.deepEqual(moveThreshold("turn", -20.2, current), moveThreshold("turn", 20.2, current));
});

test("moving the start past the full speed pushes it", () => {
  assert.deepEqual(moveThreshold("start", 20, current), { ...current, startDeg: 20, fullSpeedDeg: 20.5 });
});

test("the full speed cannot go below the start", () => {
  assert.deepEqual(moveThreshold("full", 3, current), { ...current, fullSpeedDeg: 6.5 });
});

test("thresholds stay within the slider bounds", () => {
  assert.equal(moveThreshold("start", 0.2, current).startDeg, 2);
  assert.equal(moveThreshold("full", 90, current).fullSpeedDeg, 40);
  assert.equal(moveThreshold("turn", 1, current).turnDeg, 3);
  assert.equal(moveThreshold("turn", 90, current).turnDeg, 60);
});

test("a moved threshold makes its preset custom", () => {
  assert.deepEqual(thresholdPatch("turn", { ...current, turnDeg: 20 }), {
    amplitude: "custom",
    gestures: { turnDeg: 20 },
  });
  assert.deepEqual(thresholdPatch("start", { ...current, startDeg: 8 }), {
    sensitivity: "custom",
    gestures: { startDeg: 8, fullSpeedDeg: 14 },
  });
});

test("the bars leave room past the thresholds", () => {
  assert.equal(tiltRange(5), 12);
  assert.ok(tiltRange(20) > 20);
  assert.equal(turnRange(10), 20);
  assert.ok(turnRange(30) > 30);
});
