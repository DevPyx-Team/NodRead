// Next page: the live head turn on a horizontal bar whose thresholds can be
// dragged (as on the Scrolling page), which turns turn the page, how far and
// how long.

import { pageHeader, row, segmented, slider, switchRow } from "../../components/controls";
import { reportError } from "../../components/feedback";
import { ThresholdBar } from "../../components/threshold-bar";
import { h, svg } from "../../lib/dom";
import { icons } from "../../lib/icons";
import { formatNumber, t } from "../../lib/i18n";
import { AngleDisplay } from "../../lib/smooth";
import { store } from "../../lib/store";
import type { Amplitude, GestureEvent, PoseEvent } from "../../lib/types";
import { navigate } from "../main";
import type { Page } from "../page";

function liveState(gesture: GestureEvent | null, face: boolean): string {
  if (!store.settings.enabled) return t("livePaused");
  if (!face) return t("liveNoFace");
  if (!store.settings.calibration) return t("liveUncalibrated");
  const a = gesture?.activity;
  if (a && typeof a === "object" && "turning" in a)
    return a.turning.action === "next" ? t("liveNext") : t("livePrevious");
  return t("liveNeutral");
}

function tile(icon: string, muted = false): HTMLElement {
  return h("span", { class: muted ? "icon-tile muted" : "icon-tile" }, svg(icon));
}

export function nextPage(): Page {
  const save = (patch: Parameters<typeof store.update>[0]) => store.update(patch).catch(reportError);
  // The turn threshold can be dragged on the bar: moving it by hand
  // switches the amplitude to "custom".
  const bar = new ThresholdBar("turn", { showValues: true, onChange: save });
  // The turn in whole degrees, readable (see lib/smooth.ts), and what it does.
  const display = new AngleDisplay();
  const degreesEl = h("span", { class: "live-degrees" }, "–");
  const stateEl = h("span", { class: "live-state" });

  return {
    render() {
      const s = store.settings;
      const g = s.gestures;
      bar.setThresholds(s.calibration ? store.status.thresholds : null);
      const amplitudes: { value: Amplitude; label: string }[] = [
        { value: "small", label: t("small") },
        { value: "medium", label: t("medium") },
        { value: "large", label: t("large") },
      ];
      if (s.amplitude === "custom") amplitudes.push({ value: "custom", label: t("custom") });

      return h(
        "div",
        { class: "page" },
        pageHeader(t("nextTitle"), t("nextIntro")),
        h(
          "div",
          { class: "card live-card live-turn" },
          h("span", { class: "live-title" }, t("liveTurn")),
          h("div", { class: "live-readout" }, degreesEl, stateEl),
          h("div", { class: "live-hbar" }, bar.element),
          h(
            "div",
            { class: "live-hscale", "aria-hidden": "true" },
            h("span", {}, t("gaugePrevious")),
            h("span", {}, t("gaugeNeutral")),
            h("span", {}, t("gaugeNext")),
          ),
          s.calibration ? h("p", { class: "sub tb-help" }, t("tbTurnHint")) : null,
        ),
        h(
          "div",
          { class: "card" },
          switchRow({
            title: t("turnRight"),
            sub: t("nextPage"),
            icon: tile(icons.right),
            checked: g.nextEnabled,
            onChange: (nextEnabled) => save({ gestures: { nextEnabled } }),
          }),
          switchRow({
            title: t("turnLeft"),
            sub: t("previousPage"),
            icon: tile(icons.left),
            checked: g.previousEnabled,
            onChange: (previousEnabled) => save({ gestures: { previousEnabled } }),
          }),
          switchRow({
            title: t("keepDown"),
            sub: t("autoNext"),
            icon: tile(icons.down, true),
            checked: g.autoNext,
            onChange: (autoNext) => save({ gestures: { autoNext } }),
          }),
        ),
        h(
          "div",
          { class: "card" },
          row(
            t("amplitude"),
            segmented({
              label: t("amplitude"),
              choices: amplitudes,
              value: s.amplitude,
              onChange: (amplitude) => save({ amplitude }),
            }),
          ),
          row(
            t("holdFor"),
            slider({
              label: t("holdFor"),
              min: 200,
              max: 2500,
              step: 100,
              value: g.holdMs,
              format: (v) => t("unitSec", { v: formatNumber(v / 1000, 1) }),
              onChange: (holdMs) => save({ gestures: { holdMs } }),
            }),
          ),
        ),
        h(
          "p",
          { class: "hint small" },
          t("perAppHint"),
          " ",
          h("button", { class: "link", onclick: () => navigate("apps") }, t("perAppLink")),
          ".",
        ),
      );
    },
    onPose(pose: PoseEvent) {
      const rel = pose.gesture?.relative;
      const value = pose.face ? (rel ? rel.yaw : pose.yaw) : null;
      if (value === null) {
        display.reset();
        degreesEl.textContent = "–";
      } else {
        const text = `${display.update(value).label}°`;
        if (degreesEl.textContent !== text) degreesEl.textContent = text;
      }
      const state = liveState(pose.gesture, pose.face);
      if (stateEl.textContent !== state) stateEl.textContent = state;
      bar.update(pose.face && rel ? rel.yaw : null);
    },
  };
}
