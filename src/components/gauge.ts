// A live, centred gauge for one head angle, with threshold marks, which can
// be draggable handles (see components/handles.ts). Values are smoothed for
// display (see lib/smooth.ts): the bar moves smoothly and the number stays
// readable.

import { h } from "../lib/dom";
import { AngleDisplay } from "../lib/smooth";
import { tiltRange, turnRange } from "../lib/thresholds";
import type { GestureSettings } from "../lib/types";
import { type HandleOptions, ThresholdHandles, tiltHandles, turnHandles } from "./handles";

export class Gauge {
  readonly element: HTMLElement;
  private readonly fill: HTMLElement;
  private readonly bar: HTMLElement;
  private readonly stateEl: HTMLElement;
  private readonly display = new AngleDisplay();

  private readonly handles: { axis: "tilt" | "turn"; handles: ThresholdHandles } | null = null;

  constructor(options: {
    title: string;
    range: number;
    scale?: [string, string, string];
    compact?: boolean;
    /**
     * Thresholds draggable on the gauge: those of the tilt or of the turn.
     * The gauge's range then fits the thresholds, so they are spread out
     * rather than bunched in the middle.
     */
    adjust?: { axis: "tilt" | "turn" } & HandleOptions;
  }) {
    this.range = options.range;
    this.fill = h("div", { class: "fill" });
    this.bar = h(
      "div",
      {
        class: "bar",
        role: "meter",
        "aria-label": options.title,
        "aria-valuemin": -options.range,
        "aria-valuemax": options.range,
        "aria-valuenow": 0,
      },
      this.fill,
    );
    if (options.adjust) {
      this.handles = {
        axis: options.adjust.axis,
        handles: new ThresholdHandles(this.bar, "horizontal", options.adjust),
      };
    }
    this.stateEl = h("span", { class: "gauge-state" });
    this.element = h(
      "div",
      { class: options.compact ? "gauge compact" : "gauge" },
      h("div", { class: "gauge-head" }, h("span", { class: "gauge-title" }, options.title), this.stateEl),
      this.bar,
      options.scale
        ? h(
            "div",
            { class: "scale", "aria-hidden": "true" },
            options.scale.map((s) => h("span", {}, s)),
          )
        : null,
    );
  }

  private range: number;

  /** Draggable thresholds (gauges built with `adjust`); `null` before calibration. */
  setThresholds(g: GestureSettings | null): void {
    if (!this.handles) return;
    if (g) {
      this.range = this.handles.axis === "tilt" ? tiltRange(g.fullSpeedDeg) : turnRange(g.turnDeg);
      this.bar.setAttribute("aria-valuemin", String(-Math.round(this.range)));
      this.bar.setAttribute("aria-valuemax", String(Math.round(this.range)));
    }
    const specs = !g
      ? []
      : this.handles.axis === "tilt"
        ? tiltHandles(g.scrollUp)
        : turnHandles(g.nextEnabled, g.previousEnabled);
    this.handles.handles.set(g, specs, this.range);
  }

  /**
   * Shows a new value (degrees) with a status text. Returns the whole
   * number displayed, so callers can build their own label.
   */
  update(value: number | null, describe: (degrees: number) => string): number | null {
    if (value === null) {
      this.display.reset();
      this.fill.style.width = "0";
      this.stateEl.textContent = describe(NaN);
      return null;
    }
    const { bar, label } = this.display.update(value);
    const clamped = Math.max(-this.range, Math.min(this.range, bar));
    const half = (Math.abs(clamped) / this.range) * 50;
    this.fill.style.left = `${clamped < 0 ? 50 - half : 50}%`;
    this.fill.style.width = `${half}%`;
    this.bar.setAttribute("aria-valuenow", String(label));
    const text = describe(label);
    if (this.stateEl.textContent !== text) this.stateEl.textContent = text;
    return label;
  }
}
