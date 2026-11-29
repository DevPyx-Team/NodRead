// First launch: camera, accessibility, calibration. Each step can be done
// now or later from the settings.

import { reportError } from "../../components/feedback";
import { api, inApp } from "../../lib/api";
import { h, svg } from "../../lib/dom";
import { icons } from "../../lib/icons";
import { t } from "../../lib/i18n";
import { store } from "../../lib/store";
import { navigate } from "../main";
import type { Page } from "../page";

let polling = 0;

/** macOS only reports the accessibility permission when asked: check now and then. */
function watchPermissions(): void {
  if (polling || !inApp) return;
  polling = window.setInterval(() => {
    api
      .checkPermissions()
      .then((p) => {
        if (p.accessibility !== store.status.accessibility || p.camera !== store.status.cameraPermission) {
          store.mergeStatus({ accessibility: p.accessibility, cameraPermission: p.camera });
        }
      })
      .catch(() => undefined);
  }, 1500);
}

async function finish(): Promise<void> {
  window.clearInterval(polling);
  polling = 0;
  await api.finishOnboarding();
  navigate("home");
}

export function welcomePage(): Page {
  watchPermissions();
  return {
    followsStatus: true,
    render() {
      const { settings, status, app } = store;
      const cameraDone = status.camera === "running" || status.cameraPermission === "granted";
      const accessDone = status.accessibility === "granted" || status.accessibility === "notNeeded";
      const calibrated = settings.calibration !== null;
      const steps = [
        {
          title: t("wCamera"),
          sub: t("wCameraSub"),
          done: cameraDone,
          ok: t("wGranted"),
          action: h(
            "button",
            {
              class: "btn primary",
              onclick: () => api.startTracking().catch(reportError),
            },
            t("wCameraButton"),
          ),
        },
        {
          title: t("wAccess"),
          sub: t("wAccessSub"),
          done: accessDone,
          ok: t("wGranted"),
          action: h(
            "button",
            {
              class: "btn primary",
              onclick: () =>
                api
                  .requestAccessibility()
                  .then(() => (app.platform === "macos" ? api.openSystemSettings("accessibility") : undefined))
                  .catch(reportError),
            },
            t("wAccessButton"),
          ),
        },
        {
          title: t("wCalib"),
          sub: t("wCalibSub"),
          done: calibrated,
          ok: t("wCalibrated"),
          action: h(
            "button",
            { class: "btn", onclick: () => api.startCalibration().catch(reportError) },
            t("wCalibButton"),
          ),
        },
      ];
      const currentIndex = steps.findIndex((s) => !s.done);

      return h(
        "div",
        { class: "welcome" },
        h("div", { class: "welcome-title" }, svg(icons.logo), h("h1", {}, t("welcomeTitle"))),
        h("p", { class: "intro" }, t("welcomeIntro")),
        h(
          "ol",
          { class: "w-steps", style: { listStyle: "none", margin: 0, padding: 0 } },
          steps.map((step, i) =>
            h(
              "li",
              { class: `w-step ${step.done ? "done" : i === currentIndex ? "current" : ""}` },
              h("span", { class: "w-num", "aria-hidden": "true" }, step.done ? svg(icons.check) : String(i + 1)),
              h(
                "div",
                { class: "label" },
                h("div", { class: "title" }, step.title),
                h("div", { class: "sub" }, step.sub),
              ),
              step.done ? h("span", { class: "w-ok" }, step.ok) : step.action,
            ),
          ),
        ),
        h(
          "div",
          { class: "w-footer" },
          h("span", {}, t("wFooter")),
          currentIndex === -1
            ? h("button", { class: "btn primary", onclick: () => finish().catch(reportError) }, t("wFinish"))
            : h("button", { class: "link", onclick: () => finish().catch(reportError) }, t("wSkip")),
        ),
      );
    },
  };
}
