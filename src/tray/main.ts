// The menu bar popover: master switch, app in front, live head position,
// and the main actions with their shortcuts.

import "../styles/tokens.css";
import "../styles/base.css";
import "../styles/components.css";
import "../styles/tray.css";

import { toggle } from "../components/controls";
import { reportError } from "../components/feedback";
import { Gauge } from "../components/gauge";
import { api, inApp, on } from "../lib/api";
import { describeBinding, describePitch, describeYaw, readingProfile } from "../lib/describe";
import { h, replace, svg } from "../lib/dom";
import { icons } from "../lib/icons";
import { t, translateDocument } from "../lib/i18n";
import { keyText } from "../lib/keys";
import { Smoothed } from "../lib/smooth";
import { store } from "../lib/store";
import type { GestureEvent, ShortcutAction } from "../lib/types";

const root = document.getElementById("tray")!;
// Same gauges as the Home page: thresholds as handles that can be dragged,
// the range fitted to them.
const save = (patch: Parameters<typeof store.update>[0]) => store.update(patch).catch(() => undefined);
const pitch = new Gauge({ title: t("axisUpDown"), range: 40, compact: true, adjust: { axis: "tilt", onChange: save } });
const yaw = new Gauge({
  title: t("axisLeftRight"),
  range: 45,
  compact: true,
  adjust: { axis: "turn", onChange: save },
});
const puck = h("div", { class: "puck" });
const zone = h("div", { class: "zone" });
const px = new Smoothed(0.1);
const py = new Smoothed(0.1);

function hideThen(run: () => Promise<unknown>): void {
  api.hideWindow().catch(() => undefined);
  run().catch(reportError);
}

function item(label: string, combo: string | null, run: () => Promise<unknown>): HTMLElement {
  return h(
    "li",
    {},
    h(
      "button",
      { onclick: () => hideThen(run) },
      h("span", {}, label),
      combo ? h("span", { class: "hint" }, keyText(combo)) : null,
    ),
  );
}

function render(): void {
  const { settings, status } = store;
  const s = settings.shortcuts;
  const reading = status.readingApp;
  const { bindings, name } = readingProfile(settings, status);
  const eff = store.status.thresholds;
  pitch.setThresholds(settings.calibration ? eff : null);
  yaw.setThresholds(settings.calibration ? eff : null);
  // Dashed zone: where the head can rest without triggering anything.
  const zx = settings.calibration ? Math.min(45, eff.turnDeg) / 45 : 0.4;
  const zy = settings.calibration ? Math.min(40, eff.startDeg) / 40 : 0.4;
  Object.assign(zone.style, {
    left: `${50 - zx * 50}%`,
    right: `${50 - zx * 50}%`,
    top: `${50 - zy * 50}%`,
    bottom: `${50 - zy * 50}%`,
  });
  const run = (action: ShortcutAction) => () => api.runShortcut(action);

  replace(
    root,
    h(
      "div",
      { class: "tray" },
      h(
        "div",
        { class: "tray-head" },
        h("span", { class: "brand-name" }, svg(icons.logo), t("appName")),
        h(
          "span",
          { class: "toggle-zone" },
          h("span", {}, `${settings.enabled ? t("trayActive") : t("trayPaused")} ${keyText(s.toggle)}`),
          toggle({
            checked: settings.enabled,
            label: t("trayActive"),
            onChange: (enabled) => store.update({ enabled }).catch(reportError),
          }),
        ),
      ),
      h(
        "div",
        { class: "tray-app" },
        h("div", { class: "muted small" }, t("trayForeground")),
        h(
          "div",
          { class: "line" },
          h("span", { class: "name" }, name ?? t("trayNoApp")),
          reading
            ? h(
                "button",
                { class: "link small", onclick: () => hideThen(() => api.showWindow("main", "apps")) },
                t("trayAppSettings"),
              )
            : null,
        ),
        reading
          ? h(
              "div",
              { class: "small muted" },
              `${t("summaryNext", { what: describeBinding(bindings.next) })} · ${t("summaryPrevious", { what: describeBinding(bindings.previous) })}`,
            )
          : null,
      ),
      h(
        "div",
        { class: "tray-live" },
        h("div", { class: "pad", role: "img", "aria-label": t("trayPosition") }, zone, puck),
        h("div", { class: "tray-gauges" }, pitch.element, yaw.element),
      ),
      h(
        "ul",
        { class: "menu" },
        item(t("trayRecenter"), s.recenter, run("recenter")),
        item(t("trayPick"), s.pick, run("pick")),
        item(
          store.settings.display.elementsHidden ? t("trayShowElements") : t("trayHideElements"),
          s.hideElements,
          run("hideElements"),
        ),
        item(t("trayRecalibrate"), s.recalibrate, run("recalibrate")),
        item(t("trayTest"), null, () => api.showWindow("test")),
      ),
      h(
        "ul",
        { class: "menu" },
        item(t("traySettings"), s.settings, () => api.showWindow("main")),
        item(t("trayQuit"), null, () => api.runShortcut("quit")),
      ),
    ),
  );
}

let lastGesture: GestureEvent | null = null;

async function init(): Promise<void> {
  await store.init();
  translateDocument();
  render();
  store.subscribe(render);
  // The window takes the height of the card: nothing cut, nothing around it.
  if (inApp) {
    let fitted = 0;
    new ResizeObserver(() => {
      const card = root.firstElementChild as HTMLElement | null;
      const height = Math.ceil(card?.getBoundingClientRect().height ?? 0);
      if (height > 0 && height !== fitted) {
        fitted = height;
        api.fitTray(height).catch(() => undefined);
      }
    }).observe(root);
  }
  await on("pose", (pose) => {
    if (document.hidden) return;
    lastGesture = pose.gesture;
    const rel = pose.gesture?.relative;
    const angles = pose.face ? (rel ?? { pitch: pose.pitch, yaw: pose.yaw, roll: pose.roll }) : null;
    pitch.update(angles?.pitch ?? null, (d) => describePitch(d, lastGesture));
    yaw.update(angles?.yaw ?? null, (d) => describeYaw(d, lastGesture));
    if (angles) {
      const x = Math.max(-1, Math.min(1, px.update(angles.yaw) / 45));
      const y = Math.max(-1, Math.min(1, py.update(angles.pitch) / 40));
      puck.style.left = `${50 + x * 45}%`;
      puck.style.top = `${50 + y * 45}%`;
    }
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") api.hideWindow().catch(() => undefined);
  });
}

init().catch((error: unknown) => console.error(error));
