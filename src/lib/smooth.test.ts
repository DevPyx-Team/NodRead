import assert from "node:assert/strict";
import { test } from "node:test";

import { AngleDisplay, Smoothed, StableInteger } from "./smooth.ts";

test("smoothing follows a step at its time constant", () => {
  const s = new Smoothed(0.1);
  s.update(0, 0);
  // After one time constant, about 63 % of the step.
  const v = s.update(10, 100);
  assert.ok(Math.abs(v - 6.32) < 0.05, `got ${v}`);
  // A few time constants later, the target is reached.
  let last = v;
  for (let t = 150; t <= 2000; t += 50) last = s.update(10, t);
  assert.ok(Math.abs(last - 10) < 1e-3, `got ${last}`);
});

test("smoothing does not depend on the frame rate", () => {
  const fast = new Smoothed(0.2);
  const slow = new Smoothed(0.2);
  fast.update(0, 0);
  slow.update(0, 0);
  let a = 0;
  for (let t = 16; t <= 320; t += 16) a = fast.update(5, t);
  let b = 0;
  for (let t = 64; t <= 320; t += 64) b = slow.update(5, t);
  assert.ok(Math.abs(a - b) < 0.05, `${a} vs ${b}`);
});

test("the shown integer ignores small wobbles", () => {
  const n = new StableInteger(0.7);
  assert.equal(n.update(7.4), 7);
  // Wobbling between 7.5 and 7.6 must not flicker to 8.
  assert.equal(n.update(7.6), 7);
  assert.equal(n.update(7.5), 7);
  // A real move is shown.
  assert.equal(n.update(8.2), 8);
  assert.equal(n.update(5), 5);
});

test("a noisy but still head gives a steady number, a real move shows quickly", () => {
  const d = new AngleDisplay();
  let seed = 7;
  const noise = () => {
    seed = (seed * 1103515245 + 12345) % 2147483648;
    return (seed / 2147483648) * 2 - 1;
  };
  // 4 s at 30 frames/s: 12.4 degrees with +/- 0.5 degree of jitter.
  let t = 0;
  let previous: number | null = null;
  let changes = 0;
  for (let i = 0; i < 120; i++) {
    t += 33;
    const label = d.update(12.4 + 0.5 * noise(), t).label;
    if (previous !== null && label !== previous) changes += 1;
    previous = label;
  }
  assert.ok(changes <= 1, `the number changed ${changes} times`);
  // The head really moves to 20 degrees: shown within half a second.
  let at = 0;
  for (let i = 0; i < 30; i++) {
    t += 33;
    if (d.update(20, t).label === 20) {
      at = i * 33;
      break;
    }
  }
  assert.ok(at > 0 && at <= 500, `took ${at} ms`);
});
