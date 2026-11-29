// A bar showing one head angle live, with its gesture thresholds as
// draggable handles (components/handles.ts):
// - vertical, the tilt: start and full-speed thresholds, head down and, if
//   scrolling back up is on, head up;
// - horizontal, the turn: next page on the right, previous on the left.
// Used on the screen edges (overlay) and in the settings.

import "../styles/threshold-bar.css";

import { h } from "../lib/dom";
import { t } from "../lib/i18n";
import { Smoothed } from "../lib/smooth";
import { tiltRange, turnRange } from "../lib/thresholds";
import type { GestureSettings } from "../lib/types";
import { type HandleOptions, ThresholdHandles, tiltHandles, turnHandles } from "./handles";

export type Axis = "tilt" | "turn";

export class ThresholdBar {
  readonly element: HTMLElement;
  private readonly track: HTMLElement;
  private readonly fill = h("div", { class: "tb-fill" });
  private readonly smoothed = new Smoothed(0.08);
  private readonly handles: ThresholdHandles;
  private range = 20;

  constructor(
    private readonly axis: Axis,
    options: HandleOptions,
  ) {
    const vertical = axis === "tilt";
    this.track = h("div", { class: "tb-track" }, h("div", { class: "tb-centre" }), this.fill);
    this.element = h(
      "div",
      {
        class: vertical ? "threshold-bar vertical" : "threshold-bar horizontal",
        role: "group",
        "aria-label": t(vertical ? "tbLabel" : "tbTurnLabel"),
      },
      this.track,
    );
    this.handles = new ThresholdHandles(this.track, vertical ? "vertical" : "horizontal", options);
  }

  /** The thresholds in effect, or `null` before calibration (no handles). */
  setThresholds(g: GestureSettings | null): void {
    if (this.axis === "tilt") {
      this.range = tiltRange(g?.fullSpeedDeg ?? 0);
      this.handles.set(g, g ? tiltHandles(g.scrollUp) : [], this.range);
    } else {
      this.range = turnRange(g?.turnDeg ?? 0);
      this.handles.set(g, g ? turnHandles(g.nextEnabled, g.previousEnabled) : [], this.range);
    }
  }

  /** The current angle (degrees; positive = head down / right), `null` without a face. */
  update(degrees: number | null): void {
    const value = this.smoothed.update(degrees ?? 0);
    const k = Math.max(-1, Math.min(1, value / this.range));
    const from = k >= 0 ? "50%" : `${50 + k * 50}%`;
    const size = `${Math.abs(k) * 50}%`;
    if (this.axis === "tilt") {
      this.fill.style.top = from;
      this.fill.style.height = size;
    } else {
      this.fill.style.left = from;
      this.fill.style.width = size;
    }
  }
}
