// Home: the bust mirroring the head, the master switch, the live gauges,
// quick actions and what "next page" does in the reading app.

import { Bust } from "../../components/bust";
import { toggle } from "../../components/controls";
import { reportError } from "../../components/feedback";
import { Gauge } from "../../components/gauge";
import { api } from "../../lib/api";
import { describeBinding, describePitch, describeYaw, readingProfile } from "../../lib/describe";
import { h } from "../../lib/dom";
import { t, type MessageKey } from "../../lib/i18n";
import { keyText } from "../../lib/keys";
import { store } from "../../lib/store";
import type { GestureEvent, PoseEvent } from "../../lib/types";
import { navigate } from "../main";
import type { Page } from "../page";
import { selectApp } from "./apps";

function message(): { key: MessageKey; action?: { label: string; run: () => void } } {
  const { settings, status } = store;
  if (status.camera === "error") {
    return status.error === "cameraDenied"
      ? {
          key: "errCameraDenied",
          action: { label: t("openSystemSettings"), run: () => api.openSystemSettings("camera").catch(reportError) },
        }
      : {
          // The tracking engine failed, or the camera does not answer.
          key: status.error === "engineError" ? "errEngineError" : "homeCameraProblem",
          action: { label: t("retry"), run: () => api.startTracking().catch(reportError) },
        };
  }
  if (!settings.enabled) return { key: "homePaused" };
  if (!settings.calibration)
    return {
      key: "homeNeedsCalibration",
      action: { label: t("calibrate10"), run: () => api.startCalibration().catch(reportError) },
    };
  if (status.accessibility === "denied")
    return {
      key: "homeNeedsAccessibility",
      action: { label: t("askPermission"), run: () => api.requestAccessibility().catch(reportError) },
    };
  return { key: "homeAllGood" };
}

function faceText(): string {
  const { settings, status } = store;
  if (!settings.enabled || status.camera === "off") return t("cameraOff");
  if (status.camera === "starting") return t("cameraStarting");
  if (status.away) return t("faceAway");
  return status.face ? t("faceDetected") : t("faceLost");
}

export function homePage(): Page {
  const bust = new Bust();
  const save = (patch: Parameters<typeof store.update>[0]) => store.update(patch).catch(reportError);
  const pitch = new Gauge({
    title: t("axisUpDown"),
    range: 40,
    compact: true,
    adjust: { axis: "tilt", onChange: save },
  });
  const yaw = new Gauge({
    title: t("axisLeftRight"),
    range: 45,
    compact: true,
    adjust: { axis: "turn", onChange: save },
  });
  let lastGesture: GestureEvent | null = null;

  return {
    followsStatus: true,
    render() {
      const { settings, status } = store;
      const g = store.status.thresholds;
      pitch.setThresholds(settings.calibration ? g : null);
      yaw.setThresholds(settings.calibration ? g : null);
      const m = message();
      const reading = status.readingApp;
      const { bindings, name } = readingProfile(settings, status);

      return h(
        "div",
        { class: "page" },
        // A message with something to do is shown as a notice with its button.
        h(
          "header",
          { class: "page-header" },
          h("h1", {}, t("homeTitle")),
          m.action ? null : h("p", { class: "intro" }, t(m.key)),
        ),
        m.action
          ? h(
              "div",
              { class: "notice" },
              h("span", {}, t(m.key)),
              h("button", { class: "btn primary small", onclick: m.action.run }, m.action.label),
            )
          : null,
        h(
          "div",
          { class: "home-grid" },
          h("div", { class: "card bust-card" }, bust.element, h("p", { class: "muted small" }, t("bustCaption"))),
          h(
            "div",
            { class: "home-side" },
            h(
              "div",
              { class: "card follow-card" },
              h(
                "div",
                {},
                h("div", { class: "title" }, t("followTitle")),
                h("div", { class: "muted small", role: "status" }, faceText()),
              ),
              toggle({
                checked: settings.enabled,
                label: t("followTitle"),
                onChange: (enabled) => store.update({ enabled }).catch(reportError),
              }),
            ),
            h("div", { class: "card gauges-card" }, pitch.element, yaw.element),
            h(
              "div",
              { class: "quick-actions" },
              h(
                "button",
                { class: "quick", onclick: () => api.runShortcut("recenter").catch(reportError) },
                h("span", { class: "title" }, t("actionRecenter")),
                h("span", { class: "sub" }, keyText(settings.shortcuts.recenter)),
              ),
              h(
                "button",
                { class: "quick", onclick: () => api.startCalibration().catch(reportError) },
                h("span", { class: "title" }, t("actionRecalibrate")),
                h("span", { class: "sub" }, t("actionRecalibrateSub")),
              ),
              h(
                "button",
                {
                  class: "quick",
                  onclick: () =>
                    api
                      .startPicker(reading?.id ?? null, "next")
                      .catch((e) => reportError(t("errChooseApp") + ` (${e})`)),
                },
                h("span", { class: "title" }, t("actionPick")),
                h("span", { class: "sub" }, keyText(settings.shortcuts.pick)),
              ),
            ),
            reading
              ? h(
                  "div",
                  { class: "card soft app-summary" },
                  h(
                    "p",
                    { class: "small" },
                    t("inApp", { app: name ?? reading.name }),
                    " · ",
                    t("summaryNext", { what: describeBinding(bindings.next) }),
                    " · ",
                    t("summaryPrevious", { what: describeBinding(bindings.previous) }),
                  ),
                  h(
                    "button",
                    {
                      class: "link",
                      onclick: () => {
                        selectApp(reading.id, reading.name);
                        navigate("apps");
                      },
                    },
                    t("modify"),
                  ),
                )
              : null,
            h("button", { class: "link small", onclick: () => api.showWindow("test").catch(reportError) }, t("tryIt")),
          ),
        ),
      );
    },
    onPose(pose: PoseEvent) {
      lastGesture = pose.gesture;
      const rel = pose.gesture?.relative;
      const angles = pose.face ? (rel ?? { pitch: pose.pitch, yaw: pose.yaw, roll: pose.roll }) : null;
      bust.update(angles);
      pitch.update(angles ? angles.pitch : null, (d) =>
        store.settings.calibration ? describePitch(d, lastGesture) : `${d}°`,
      );
      yaw.update(angles ? angles.yaw : null, (d) =>
        store.settings.calibration ? describeYaw(d, lastGesture) : `${d}°`,
      );
    },
  };
}
