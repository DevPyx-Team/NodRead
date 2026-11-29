// The overlay: indicator, edge bars (with their threshold handles) and camera
// preview while reading, which can be moved at any time; and the guided
// calibration.

import "../styles/tokens.css";
import "../styles/base.css";
import "../styles/overlay.css";

import { FacePoints } from "../components/face";
import { reportError } from "../components/feedback";
import { ThresholdBar } from "../components/threshold-bar";
import { api, inApp, on } from "../lib/api";
import { h, replace, svg } from "../lib/dom";
import { t, translateDocument } from "../lib/i18n";
import { Smoothed } from "../lib/smooth";
import { chime } from "../lib/sound";
import { store } from "../lib/store";
import type { Layout, PoseEvent } from "../lib/types";
import { Arranger } from "./arrange";
import { CalibrationView } from "./calibration";

const root = document.getElementById("overlay")!;

// ---------------------------------------------------------------- indicator

class Indicator {
  readonly element: HTMLElement;
  private readonly fg: SVGCircleElement;
  private readonly glyph = h("span", { class: "glyph" });
  private readonly title = h("span", { class: "ind-title" });
  private readonly sub = h("span", { class: "ind-sub" });
  private readonly scrollLabel = h("span", {});
  private readonly scrollFill = h("div", {});
  private readonly speed = new Smoothed(0.15);
  private flashUntil = 0;

  constructor() {
    const ring = svg(
      '<svg viewBox="0 0 44 44"><circle class="bg" cx="22" cy="22" r="18" pathLength="100"/><circle class="fg" cx="22" cy="22" r="18" pathLength="100"/></svg>',
    );
    this.fg = ring.querySelector(".fg")!;
    this.element = h(
      "div",
      { class: "indicator", role: "status", "aria-live": "polite" },
      h("div", { class: "ring" }, ring, this.glyph),
      h("div", { class: "ind-text" }, this.title, this.sub),
      h("div", { class: "ind-scroll" }, this.scrollLabel, h("div", { class: "mini-bar" }, this.scrollFill)),
    );
    this.setText(t("ovReady"), "", "");
    this.setRing(0);
    this.scrollLabel.textContent = t("ovGestures");
  }

  private setText(title: string, sub: string, glyph: string): void {
    if (this.title.textContent !== title) this.title.textContent = title;
    if (this.sub.textContent !== sub) this.sub.textContent = sub;
    if (this.glyph.textContent !== glyph) this.glyph.textContent = glyph;
  }

  private setRing(progress: number): void {
    const p = Math.max(0, Math.min(1, progress));
    // A zero-length stroke with round caps would still draw a dot.
    this.fg.style.visibility = p < 0.01 ? "hidden" : "visible";
    this.fg.style.strokeDasharray = `${Math.round(p * 100)} 100`;
  }

  /** A short message (page turned, recentred...), kept for 1.6 s. */
  flash(title: string, sub = "", glyph = "✓"): void {
    this.flashUntil = performance.now() + 1600;
    this.setRing(1);
    this.setText(title, sub, glyph);
  }

  update(pose: PoseEvent): void {
    const { settings, status } = store;
    const g = pose.gesture;
    const maxSpeed = Math.max(1, settings.gestures.speedPxS);
    const speed = this.speed.update(g?.scrollSpeed ?? 0);
    this.scrollFill.style.width = `${Math.min(100, (Math.abs(speed) / maxSpeed) * 100)}%`;
    const scrollText =
      Math.abs(speed) > 5 ? (speed > 0 ? `${t("ovScrolling")} ↓` : `${t("ovScrollingUp")} ↑`) : t("ovGestures");
    if (this.scrollLabel.textContent !== scrollText) this.scrollLabel.textContent = scrollText;
    if (performance.now() < this.flashUntil) return;

    this.element.classList.toggle("muted-state", !settings.enabled || !pose.face);
    if (!settings.enabled) return this.idle(t("ovPaused"));
    if (!settings.calibration) return this.idle(t("ovUncalibrated"));
    if (status.away) return this.idle(t("ovAway"));
    if (!pose.face) return this.idle(t("ovNoFace"));
    if (status.accessibility === "denied" && !status.foregroundIsSelf) return this.idle(t("ovNeedAccess"));
    if (!g) return this.idle(t("ovReady"));

    const hold = g.hold;
    if (hold) {
      this.setRing(hold.progress);
      const texts = {
        next: [t("ovNext"), t("ovHoldRight"), "›"],
        previous: [t("ovPrevious"), t("ovHoldLeft"), "‹"],
        autoNext: [t("ovAutoNext"), t("ovHoldDown"), "»"],
        recenter: [t("ovRecenter"), t("ovHoldTilt"), "⟲"],
      } as const;
      const [title, sub, glyph] = texts[hold.kind];
      return this.setText(title, sub, glyph);
    }
    if (g.activity === "recentering") {
      this.setRing(1);
      return this.setText(t("ovRecenter"), t("ovStraighten"), "⟲");
    }
    this.setRing(0);
    const a = g.activity;
    if (typeof a === "object" && "scrolling" in a) {
      return this.setText(a.scrolling.down ? t("ovScrolling") : t("ovScrollingUp"), "", a.scrolling.down ? "↓" : "↑");
    }
    this.setText(g.active ? t("ovReady") : t("ovPaused"), "", "");
  }

  private idle(text: string): void {
    this.setRing(0);
    this.setText(text, "", "");
  }
}

// ---------------------------------------------------------------- edge bars

// The tilt bar (scrolling) and the turn bar (page turns), with their
// thresholds as handles: moving one makes the matching preset "custom".
const barOptions = {
  onChange: (patch: Parameters<typeof store.update>[0]) => store.update(patch).catch(reportError),
  onDrag: (dragging: boolean) => {
    if (inApp) api.overlayDragging(dragging).catch(reportError);
  },
};
const tiltBar = new ThresholdBar("tilt", barOptions);
const turnBar = new ThresholdBar("turn", barOptions);

function updateBars(pose: PoseEvent | null): void {
  const thresholds = store.settings.calibration ? store.status.thresholds : null;
  tiltBar.setThresholds(thresholds);
  turnBar.setThresholds(thresholds);
  if (!pose) return;
  const rel = pose.face && pose.gesture ? pose.gesture.relative : null;
  tiltBar.update(rel ? rel.pitch : null);
  turnBar.update(rel ? rel.yaw : null);
}

// ------------------------------------------------------------------- layout

const indicator = new Indicator();
const face = new FacePoints();
const previewBox = h("div", { class: "preview" }, face.element);
const calibration = new CalibrationView(root);

type ElementKey = keyof Layout;
const elements: Record<ElementKey, HTMLElement> = {
  indicator: h("div", { class: "ov-el", dataset: { key: "indicator" } }, indicator.element),
  scrollBar: h("div", { class: "ov-el", dataset: { key: "scrollBar" } }, tiltBar.element),
  turnBar: h("div", { class: "ov-el", dataset: { key: "turnBar" } }, turnBar.element),
  cameraPreview: h("div", { class: "ov-el", dataset: { key: "cameraPreview" } }, previewBox),
};

const visible: Record<ElementKey, () => boolean> = {
  indicator: () => store.settings.display.indicator,
  scrollBar: () => store.settings.display.scrollBar,
  turnBar: () => store.settings.display.turnBar,
  cameraPreview: () => store.settings.display.cameraPreview,
};

const arranger = new Arranger(elements, visible);
const layer = h("div", { class: "layer" });

function place(): void {
  const layout = store.settings.display.layout;
  for (const key of Object.keys(elements) as ElementKey[]) {
    const el = elements[key];
    const p = layout[key];
    el.style.left = `${p.x * 100}%`;
    el.style.top = `${p.y * 100}%`;
    el.dataset.size = p.size;
    el.hidden = !visible[key]() || store.settings.display.elementsHidden;
  }
}

let wantsPoints = false;
function syncPoints(): void {
  const wanted = store.settings.display.cameraPreview && !store.settings.display.elementsHidden;
  if (wanted !== wantsPoints) {
    wantsPoints = wanted;
    api.wantFacePoints(wanted).catch(() => undefined);
  }
}

function render(): void {
  place();
  syncPoints();
  updateBars(null);
  arranger.refresh();
}

async function init(): Promise<void> {
  await store.init();
  translateDocument();
  replace(layer, elements.cameraPreview, elements.scrollBar, elements.turnBar, elements.indicator);
  root.append(layer);
  render();
  store.subscribe(render);

  const accent = () => getComputedStyle(document.documentElement).getPropertyValue("--accent").trim();
  await on("pose", (pose) => {
    indicator.update(pose);
    updateBars(pose);
    if (!elements.cameraPreview.hidden) face.draw(pose.points, pose.aspect, accent());
  });
  await on("calibration", (phase) => calibration.update(phase));
  await on("calibration-cancelled", () => calibration.close());
  await on("recentered", () => indicator.flash(t("ovRecentered"), "", "⟲"));
  await on("page-action", (event) => {
    if (store.settings.display.sounds) chime("page");
    indicator.flash(
      event.action === "next" ? t("ovTurnedNext") : t("ovTurnedPrevious"),
      "",
      event.action === "next" ? "›" : "‹",
    );
  });
  await on("page-turned", (result) => {
    if (result.ok) return;
    const message =
      result.error === "notFound" ? t("ovNotFound") : result.error === "noBinding" ? t("ovNoBinding") : t("ovFailed");
    indicator.flash(message, "", "!");
  });
}

init()
  .then(() => {
    // Outside the app, ?calibration=neutral|down|right previews the dialog
    // and ?hover=indicator|scrollBar|turnBar|cameraPreview an element's tools.
    const params = new URLSearchParams(location.search);
    const step = params.get("calibration");
    const hover = params.get("hover");
    if (!inApp && hover && hover in elements) arranger.preview(hover as ElementKey);
    if (!inApp && (step === "neutral" || step === "down" || step === "right")) {
      calibration.update({ phase: "hold", step, progress: 0.4 });
    }
  })
  .catch((error: unknown) => console.error(error));
