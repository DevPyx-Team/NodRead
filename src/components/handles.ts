// Draggable threshold handles on a centred track (the bars of the overlay,
// the gauges of the settings). The centre of the track is the neutral head
// position; a handle at `sign × value` degrees marks a threshold. Handles
// are dragged with the mouse or moved with the arrow keys (half a degree,
// 2 degrees with Page Up/Down), and the settings change once released.

import "../styles/handles.css";

import type { Patch } from "../lib/api";
import { h } from "../lib/dom";
import { formatNumber, t, type MessageKey } from "../lib/i18n";
import {
  FULL_RANGE,
  moveThreshold,
  START_RANGE,
  thresholdPatch,
  TURN_RANGE,
  type ThresholdKind,
  type Thresholds,
} from "../lib/thresholds";
import type { Settings } from "../lib/types";

export interface HandleSpec {
  kind: ThresholdKind;
  /** 1: head down / right; -1: head up / left. */
  sign: 1 | -1;
}

export type Orientation = "vertical" | "horizontal";

export interface HandleOptions {
  /** The settings change once a handle is released or moved with a key. */
  onChange: (patch: Patch<Settings>) => void;
  /** Drag start and end, for windows that must keep the mouse meanwhile. */
  onDrag?: (dragging: boolean) => void;
  /** Values always written next to the handles (otherwise while hovered or dragged). */
  showValues?: boolean;
}

const NAMES: Record<string, MessageKey> = {
  "start:1": "tbStartDown",
  "full:1": "tbFullDown",
  "start:-1": "tbStartUp",
  "full:-1": "tbFullUp",
  "turn:1": "tbTurnNext",
  "turn:-1": "tbTurnPrevious",
};

const degrees = (v: number) => `${formatNumber(v, 1).replace(/[,.]0$/, "")}°`;

interface Handle extends HandleSpec {
  element: HTMLElement;
  value: HTMLElement;
}

export class ThresholdHandles {
  private handles: Handle[] = [];
  private signature = "";
  private thresholds: Thresholds | null = null;
  private range = 1;
  /** Set while a handle is dragged: what is shown, before it is saved. */
  private draft: Thresholds | null = null;

  constructor(
    private readonly track: HTMLElement,
    private readonly orientation: Orientation,
    private readonly options: HandleOptions,
  ) {
    track.classList.add(orientation === "vertical" ? "handles-v" : "handles-h");
    if (options.showValues) track.classList.add("handles-values");
  }

  /** The thresholds in effect and the handles to show; `range`: degrees from centre to end. */
  set(thresholds: Thresholds | null, specs: HandleSpec[], range: number): void {
    if (this.draft) return;
    this.thresholds = thresholds;
    this.range = range;
    // Rebuilding only when the set of handles changes keeps the keyboard
    // focus on a handle moved with the arrow keys.
    const signature = thresholds ? specs.map((s) => `${s.kind}:${s.sign}`).join(",") : "";
    if (signature !== this.signature) {
      this.signature = signature;
      this.build(thresholds ? specs : []);
    }
    this.place();
  }

  private build(specs: HandleSpec[]): void {
    for (const handle of this.handles) handle.element.remove();
    this.handles = specs.map((spec) => {
      const value = h("span", { class: "th-value" });
      const element = h(
        "div",
        {
          class: `th-handle ${spec.kind}`,
          role: "slider",
          tabindex: 0,
          "aria-orientation": this.orientation,
          "aria-label": t(NAMES[`${spec.kind}:${spec.sign}`]),
          "data-hit": "",
        },
        h("span", { class: "th-grip" }),
        value,
      );
      // Bounds announced by screen readers (same as the settings sliders).
      const bounds = spec.kind === "start" ? START_RANGE : spec.kind === "full" ? FULL_RANGE : TURN_RANGE;
      element.setAttribute("aria-valuemin", String(bounds.min));
      element.setAttribute("aria-valuemax", String(bounds.max));
      const handle = { ...spec, element, value };
      this.listen(handle);
      this.track.append(element);
      return handle;
    });
  }

  private current(): Thresholds | null {
    return this.draft ?? this.thresholds;
  }

  private valueOf(kind: ThresholdKind, c: Thresholds): number {
    return kind === "start" ? c.startDeg : kind === "full" ? c.fullSpeedDeg : c.turnDeg;
  }

  private place(): void {
    const c = this.current();
    if (!c) return;
    for (const handle of this.handles) {
      const v = this.valueOf(handle.kind, c);
      const k = Math.max(-1, Math.min(1, (v / this.range) * handle.sign));
      const at = `${50 + k * 50}%`;
      if (this.orientation === "vertical") handle.element.style.top = at;
      else handle.element.style.left = at;
      handle.element.setAttribute("aria-valuenow", String(v));
      handle.element.setAttribute("aria-valuetext", degrees(v));
      handle.value.textContent = degrees(v);
    }
  }

  /** Degrees under a pointer position, measured from the track's centre. */
  private degreesAt(e: PointerEvent): number {
    const r = this.track.getBoundingClientRect();
    const k =
      this.orientation === "vertical"
        ? (e.clientY - (r.top + r.height / 2)) / (r.height / 2)
        : (e.clientX - (r.left + r.width / 2)) / (r.width / 2);
    return k * this.range;
  }

  private listen(handle: Handle): void {
    const el = handle.element;
    el.addEventListener("pointerdown", (event) => {
      const start = this.current();
      if (event.button !== 0 || !start) return;
      event.preventDefault();
      event.stopPropagation();
      el.setPointerCapture(event.pointerId);
      this.draft = start;
      el.classList.add("active");
      this.options.onDrag?.(true);
      const move = (e: PointerEvent) => {
        this.draft = moveThreshold(handle.kind, this.degreesAt(e), this.draft!);
        this.place();
      };
      const up = () => {
        el.removeEventListener("pointermove", move);
        el.removeEventListener("pointerup", up);
        el.removeEventListener("pointercancel", up);
        el.classList.remove("active");
        const result = this.draft!;
        this.draft = null;
        this.options.onDrag?.(false);
        this.options.onChange(thresholdPatch(handle.kind, result));
      };
      el.addEventListener("pointermove", move);
      el.addEventListener("pointerup", up);
      el.addEventListener("pointercancel", up);
    });
    // Arrow keys move the handle on screen the way they point; Page Up and
    // Page Down move it away from or towards the centre.
    el.addEventListener("keydown", (e) => {
      const c = this.current();
      if (!c) return;
      const screen: Record<string, number> =
        this.orientation === "vertical" ? { ArrowDown: 0.5, ArrowUp: -0.5 } : { ArrowRight: 0.5, ArrowLeft: -0.5 };
      const away: Record<string, number> = { PageUp: 2, PageDown: -2 };
      let step: number | undefined;
      if (e.key in screen) step = screen[e.key] * handle.sign;
      else if (e.key in away) step = away[e.key];
      if (step === undefined) return;
      e.preventDefault();
      const next = moveThreshold(handle.kind, this.valueOf(handle.kind, c) + step, c);
      this.options.onChange(thresholdPatch(handle.kind, next));
    });
  }
}

/** The handles of the tilt (scrolling) thresholds. */
export function tiltHandles(scrollUp: boolean): HandleSpec[] {
  const signs: (1 | -1)[] = scrollUp ? [1, -1] : [1];
  return signs.flatMap((sign) => [
    { kind: "start", sign },
    { kind: "full", sign },
  ]);
}

/** The handles of the turn (page) thresholds. */
export function turnHandles(next: boolean, previous: boolean): HandleSpec[] {
  return [
    ...(next ? [{ kind: "turn", sign: 1 } as const] : []),
    ...(previous ? [{ kind: "turn", sign: -1 } as const] : []),
  ];
}
