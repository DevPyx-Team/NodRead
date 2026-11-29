// Scrolling: the live tilt on a vertical bar whose thresholds can be
// dragged, sensitivity, speed, scrolling back up, advanced thresholds.

import { pageHeader, row, segmented, slider, switchRow } from "../../components/controls";
import { reportError } from "../../components/feedback";
import { ThresholdBar } from "../../components/threshold-bar";
import { h, svg } from "../../lib/dom";
import { icons } from "../../lib/icons";
import { formatNumber, t } from "../../lib/i18n";
import { AngleDisplay } from "../../lib/smooth";
import { store } from "../../lib/store";
import type { GestureEvent, PoseEvent, Sensitivity } from "../../lib/types";
import { refresh } from "../main";
import type { Page } from "../page";

let advancedOpen = false;

const SPEED = { min: 200, max: 2400 };

function liveState(gesture: GestureEvent | null, face: boolean): string {
  if (!store.settings.enabled) return t("livePaused");
  if (!face) return t("liveNoFace");
  if (!store.settings.calibration) return t("liveUncalibrated");
  const a = gesture?.activity;
  if (a && typeof a === "object" && "scrolling" in a)
    return a.scrolling.down ? t("liveScrolling") : t("liveScrollingUp");
  return t("liveNeutral");
}

export function scrollingPage(): Page {
  const save = (patch: Parameters<typeof store.update>[0]) => store.update(patch).catch(reportError);
  // Thresholds can be dragged on the bar: moving one by hand switches the
  // sensitivity to "custom".
  const bar = new ThresholdBar("tilt", { showValues: true, onChange: save });
  // The tilt in whole degrees, readable (see lib/smooth.ts), and what it does.
  const display = new AngleDisplay();
  const degreesEl = h("span", { class: "live-degrees" }, "–");
  const stateEl = h("span", { class: "live-state" });

  return {
    render() {
      const s = store.settings;
      const g = s.gestures;
      const eff = store.status.thresholds;
      bar.setThresholds(s.calibration ? eff : null);

      // Moving a threshold by hand switches to "custom", starting from the
      // values in effect so nothing jumps.
      const custom = (change: Partial<typeof g>) =>
        save({
          sensitivity: "custom",
          gestures: { startDeg: eff.startDeg, fullSpeedDeg: eff.fullSpeedDeg, ...change },
        });

      const sensitivities: { value: Sensitivity; label: string }[] = [
        { value: "gentle", label: t("gentle") },
        { value: "normal", label: t("normal") },
        { value: "responsive", label: t("responsive") },
      ];
      if (s.sensitivity === "custom") sensitivities.push({ value: "custom", label: t("custom") });

      const summary = t("advancedSummary", {
        start: formatNumber(eff.startDeg, 1).replace(/[,.]0$/, ""),
        full: formatNumber(eff.fullSpeedDeg, 1).replace(/[,.]0$/, ""),
        dwell: g.dwellMs,
        smoothing: formatNumber(s.smoothing, 1),
        direction: g.invert ? t("directionInverted") : t("directionNormal"),
      });

      const advanced = advancedOpen
        ? h(
            "div",
            { id: "advanced", "data-section": "advanced" },
            row(
              t("startThreshold"),
              slider({
                label: t("startThreshold"),
                min: 2,
                max: 25,
                step: 0.5,
                value: eff.startDeg,
                format: (v) => `${formatNumber(v, 1).replace(/[,.]0$/, "")}°`,
                onChange: (v) => custom({ startDeg: v, fullSpeedDeg: Math.max(eff.fullSpeedDeg, v + 2) }),
              }),
              t("startThresholdSub"),
            ),
            row(
              t("fullSpeedAt"),
              slider({
                label: t("fullSpeedAt"),
                min: 4,
                max: 40,
                step: 0.5,
                value: eff.fullSpeedDeg,
                format: (v) => `${formatNumber(v, 1).replace(/[,.]0$/, "")}°`,
                onChange: (v) => custom({ fullSpeedDeg: Math.max(v, eff.startDeg + 0.5) }),
              }),
              t("fullSpeedAtSub"),
            ),
            row(
              t("dwell"),
              slider({
                label: t("dwell"),
                min: 0,
                max: 1500,
                step: 50,
                value: g.dwellMs,
                format: (v) => t("unitMs", { v }),
                onChange: (v) => save({ gestures: { dwellMs: v } }),
              }),
              t("dwellSub"),
            ),
            row(
              t("smoothing"),
              slider({
                label: t("smoothing"),
                min: 0,
                max: 0.95,
                step: 0.05,
                value: s.smoothing,
                format: (v) => formatNumber(v, 2).replace(/0$/, ""),
                onChange: (v) => save({ smoothing: v }),
              }),
              t("smoothingSub"),
            ),
            switchRow({
              title: t("invert"),
              checked: g.invert,
              onChange: (invert) => save({ gestures: { invert } }),
            }),
            h(
              "div",
              { class: "reset-link" },
              h(
                "button",
                {
                  class: "link small",
                  onclick: () =>
                    save({
                      sensitivity: "normal",
                      smoothing: 0.6,
                      gestures: { dwellMs: 300, invert: false, speedPxS: 900, scrollUp: true },
                    }),
                },
                t("resetDefaults"),
              ),
            ),
          )
        : null;

      return h(
        "div",
        { class: "page" },
        pageHeader(t("scrollTitle"), t("scrollIntro")),
        h(
          "div",
          { class: "card live-card live-split" },
          h(
            "div",
            { class: "live-main" },
            h("span", { class: "live-title" }, t("liveTilt")),
            h("div", { class: "live-readout" }, degreesEl, stateEl),
            s.calibration
              ? h(
                  "div",
                  { class: "tb-help" },
                  h("p", { class: "sub" }, t("tbHint")),
                  h(
                    "div",
                    { class: "tb-legend", "aria-hidden": "true" },
                    h("span", {}, h("i", { class: "tb-key start" }), t("tbLegendStart")),
                    h("span", {}, h("i", { class: "tb-key full" }), t("tbLegendFull")),
                  ),
                )
              : null,
          ),
          h(
            "div",
            { class: "live-bar" },
            bar.element,
            h(
              "div",
              { class: "live-scale", "aria-hidden": "true" },
              h("span", {}, t("gaugeUp")),
              h("span", {}, t("gaugeNeutral")),
              h("span", {}, t("gaugeDown")),
            ),
          ),
        ),
        h(
          "div",
          { class: "card" },
          row(
            t("sensitivity"),
            segmented({
              label: t("sensitivity"),
              choices: sensitivities,
              value: s.sensitivity,
              onChange: (sensitivity) => save({ sensitivity }),
            }),
            t("sensitivitySub"),
          ),
          row(
            t("speed"),
            slider({
              label: t("speed"),
              min: SPEED.min,
              max: SPEED.max,
              step: 50,
              value: g.speedPxS,
              format: (v) => `${v} px/s`,
              onChange: (speedPxS) => save({ gestures: { speedPxS } }),
              before: t("slow"),
              after: t("fast"),
              showValue: false,
            }),
          ),
          switchRow({
            title: t("scrollUpOption"),
            checked: g.scrollUp,
            onChange: (scrollUp) => save({ gestures: { scrollUp } }),
          }),
          h(
            "button",
            {
              class: "disclosure-button",
              "aria-expanded": String(advancedOpen),
              "aria-controls": "advanced",
              onclick: () => {
                advancedOpen = !advancedOpen;
                refresh();
              },
            },
            h(
              "span",
              {},
              h("span", { class: "title" }, t("advanced")),
              advancedOpen ? null : h("span", { class: "sub" }, summary),
            ),
            svg(advancedOpen ? icons.chevronUp : icons.chevronDown),
          ),
          advanced,
        ),
      );
    },
    onPose(pose: PoseEvent) {
      const rel = pose.gesture?.relative;
      const value = pose.face ? (rel ? rel.pitch : pose.pitch) : null;
      if (value === null) {
        display.reset();
        degreesEl.textContent = "–";
      } else {
        const text = `${display.update(value).label}°`;
        if (degreesEl.textContent !== text) degreesEl.textContent = text;
      }
      const state = liveState(pose.gesture, pose.face);
      if (stateEl.textContent !== state) stateEl.textContent = state;
      bar.update(pose.face && rel ? rel.pitch : null);
    },
  };
}
