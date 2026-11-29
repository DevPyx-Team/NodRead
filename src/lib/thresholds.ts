// Gesture thresholds moved by hand on the bars and gauges: their limits
// (same bounds as the settings sliders and `Settings::sanitize`), and the
// settings change that results. Kept apart from the DOM so it can be tested.

import type { Patch } from "./api";
import type { Settings } from "./types";

export const START_RANGE = { min: 2, max: 25 };
export const FULL_RANGE = { min: 4, max: 40 };
export const TURN_RANGE = { min: 3, max: 60 };
/** The full-speed threshold stays at least this far past the start one. */
export const MIN_GAP = 0.5;

/** `start`, `full`: scrolling (head tilt); `turn`: page turns (head turn). */
export type ThresholdKind = "start" | "full" | "turn";

export interface Thresholds {
  startDeg: number;
  fullSpeedDeg: number;
  turnDeg: number;
}

/** Rounds to the half degree, like the sliders. */
function half(value: number): number {
  return Math.round(value * 2) / 2;
}

const within = (range: { min: number; max: number }, v: number) => Math.min(range.max, Math.max(range.min, v));

/**
 * The thresholds once one of them is moved to `degrees` (either side of the
 * centre: both sides share the same value). Moving the start threshold past
 * the full-speed one pushes the latter.
 */
export function moveThreshold(kind: ThresholdKind, degrees: number, current: Thresholds): Thresholds {
  const value = half(Math.abs(degrees));
  switch (kind) {
    case "start": {
      const startDeg = within(START_RANGE, value);
      return { ...current, startDeg, fullSpeedDeg: Math.max(current.fullSpeedDeg, startDeg + MIN_GAP) };
    }
    case "full":
      return {
        ...current,
        fullSpeedDeg: within(FULL_RANGE, Math.max(current.startDeg + MIN_GAP, value)),
      };
    case "turn":
      return { ...current, turnDeg: within(TURN_RANGE, value) };
  }
}

/**
 * The settings change for a moved threshold: the matching preset becomes
 * "custom", starting from the values in effect so nothing else moves.
 */
export function thresholdPatch(kind: ThresholdKind, next: Thresholds): Patch<Settings> {
  if (kind === "turn") return { amplitude: "custom", gestures: { turnDeg: next.turnDeg } };
  return { sensitivity: "custom", gestures: { startDeg: next.startDeg, fullSpeedDeg: next.fullSpeedDeg } };
}

/** Degrees shown by a tilt bar: enough room past the full-speed threshold. */
export function tiltRange(fullSpeedDeg: number): number {
  return Math.max(12, fullSpeedDeg * 1.3);
}

/** Degrees shown by a turn bar: enough room past the turn threshold. */
export function turnRange(turnDeg: number): number {
  return Math.max(20, turnDeg * 1.6);
}
