// Calibration: state, recalibrate, camera choice, frame rate, hands-free
// recentring.

import { pageHeader, row, segmented, slider, switchRow } from "../../components/controls";
import { reportError } from "../../components/feedback";
import { api, inApp } from "../../lib/api";
import { h, svg } from "../../lib/dom";
import { icons } from "../../lib/icons";
import { formatNumber, t } from "../../lib/i18n";
import { store } from "../../lib/store";
import type { CameraInfo } from "../../lib/types";
import { refresh } from "../main";
import type { Page } from "../page";

let cameras: CameraInfo[] | null = null;

function loadCameras(): void {
  if (cameras !== null || !inApp) return;
  cameras = [];
  api
    .listCameras()
    .then((list) => {
      cameras = list;
      refresh();
    })
    .catch(() => undefined);
}

function stepCard(icon: string, title: string, sub: string): HTMLElement {
  return h(
    "div",
    { class: "card step-card" },
    svg(icon),
    h("span", { class: "title" }, title),
    h("span", { class: "sub" }, sub),
  );
}

export function calibrationPage(): Page {
  loadCameras();
  const save = (patch: Parameters<typeof store.update>[0]) => store.update(patch).catch(reportError);
  return {
    render() {
      const s = store.settings;
      const c = s.calibration;
      const g = s.gestures;
      const list = cameras ?? [];
      const select = h(
        "select",
        {
          "aria-label": t("camera"),
          onchange: (e: Event) => save({ camera: { index: Number((e.target as HTMLSelectElement).value) } }),
        },
        list.length
          ? list.map((cam) => h("option", { value: cam.index, selected: cam.index === s.camera.index }, cam.name))
          : h(
              "option",
              { value: s.camera.index },
              inApp ? t("cameraNumber", { n: s.camera.index + 1 }) : t("noCamera"),
            ),
      );

      return h(
        "div",
        { class: "page" },
        pageHeader(t("calTitle"), t("calIntro")),
        h(
          "div",
          { class: "card calib-status" },
          h(
            "div",
            { class: "label" },
            h("span", { class: "title" }, c ? t("calibratedTitle") : t("notCalibratedTitle")),
            h(
              "span",
              { class: "sub" },
              c
                ? t("calibratedSub", {
                    pitch: formatNumber(c.pitchAmplitude, 0),
                    yaw: formatNumber(c.yawAmplitude, 0),
                  })
                : t("notCalibratedSub"),
            ),
          ),
          h(
            "button",
            { class: "btn primary", onclick: () => api.startCalibration().catch(reportError) },
            c ? t("recalibrate10") : t("calibrate10"),
          ),
        ),
        h(
          "div",
          { class: "steps" },
          stepCard(icons.headStraight, t("step1"), t("step1Sub")),
          stepCard(icons.headDown, t("step2"), t("step2Sub")),
          stepCard(icons.headRight, t("step3"), t("step3Sub")),
        ),
        h(
          "div",
          { class: "card" },
          row(t("camera"), select),
          row(
            t("fluidity"),
            segmented({
              label: t("fluidity"),
              choices: [
                { value: "15", label: t("economy") },
                { value: "30", label: t("fluid") },
              ],
              value: String(s.camera.fps),
              onChange: (fps) => save({ camera: { fps: Number(fps) } }),
            }),
            t("fluiditySub"),
          ),
        ),
        h(
          "div",
          { class: "card", "data-section": "recenter" },
          h("h2", { class: "section-title" }, t("recenterHeading")),
          switchRow({
            title: t("tiltRecenter"),
            sub: t("tiltRecenterSub"),
            checked: g.tiltRecenter,
            onChange: (tiltRecenter) => save({ gestures: { tiltRecenter } }),
          }),
          g.tiltRecenter
            ? row(
                t("tiltAngle"),
                slider({
                  label: t("tiltAngle"),
                  min: 8,
                  max: 35,
                  step: 1,
                  value: g.tiltDeg,
                  format: (v) => `${v}°`,
                  onChange: (tiltDeg) => save({ gestures: { tiltDeg } }),
                }),
              )
            : null,
          g.tiltRecenter
            ? row(
                t("tiltHold"),
                slider({
                  label: t("tiltHold"),
                  min: 400,
                  max: 3000,
                  step: 100,
                  value: g.tiltHoldMs,
                  format: (v) => t("unitSec", { v: formatNumber(v / 1000, 1) }),
                  onChange: (tiltHoldMs) => save({ gestures: { tiltHoldMs } }),
                }),
              )
            : null,
        ),
      );
    },
  };
}
