// Privacy: the promises, the permissions and the automatic pauses.

import { pageHeader, switchRow } from "../../components/controls";
import { reportError } from "../../components/feedback";
import { api } from "../../lib/api";
import { h, svg } from "../../lib/dom";
import { icons } from "../../lib/icons";
import { t, type MessageKey } from "../../lib/i18n";
import { store } from "../../lib/store";
import type { Permission } from "../../lib/types";
import type { Page } from "../page";

const LABELS: Record<Permission, MessageKey> = {
  granted: "permGranted",
  denied: "permDenied",
  unknown: "permUnknown",
  notNeeded: "permNotNeeded",
};

function pill(permission: Permission): HTMLElement {
  const kind = permission === "granted" || permission === "notNeeded" ? "ok" : permission === "denied" ? "bad" : "";
  return h("span", { class: `pill ${kind}` }, t(LABELS[permission]));
}

function permissionRow(title: string, sub: string, permission: Permission): HTMLElement {
  return h(
    "div",
    { class: "row" },
    h("div", { class: "label" }, h("span", { class: "title" }, title), h("span", { class: "sub" }, sub)),
    pill(permission),
  );
}

export function privacyPage(): Page {
  return {
    followsStatus: true,
    render() {
      const { settings, status, app } = store;
      const camera = status.camera === "running" ? "granted" : status.cameraPermission;
      const promise = (key: MessageKey) =>
        h("p", { class: "promise" }, h("span", { class: "check" }, svg(icons.check)), t(key));
      const systemSettings = app.platform === "macos" || app.platform === "windows";
      return h(
        "div",
        { class: "page" },
        pageHeader(t("privacyTitle"), t("privacyIntro")),
        h("div", { class: "card promises" }, promise("privacy1"), promise("privacy2"), promise("privacy3")),
        h(
          "div",
          { class: "card" },
          permissionRow(t("permCamera"), t("permCameraSub"), camera),
          permissionRow(t("permAccessibility"), t("permAccessibilitySub"), status.accessibility),
          systemSettings
            ? h(
                "div",
                { class: "row", style: { justifyContent: "flex-start", gap: "10px" } },
                status.accessibility === "denied"
                  ? h(
                      "button",
                      { class: "btn primary", onclick: () => api.requestAccessibility().catch(reportError) },
                      t("askPermission"),
                    )
                  : null,
                h(
                  "button",
                  {
                    class: "btn",
                    onclick: () =>
                      api
                        .openSystemSettings(status.accessibility === "denied" ? "accessibility" : "camera")
                        .catch(reportError),
                  },
                  t("openSystemSettings"),
                ),
              )
            : null,
        ),
        h(
          "div",
          { class: "card" },
          switchRow({
            title: t("pauseAbsent"),
            sub: t("pauseAbsentSub"),
            checked: settings.privacy.pauseWhenAbsent,
            onChange: (pauseWhenAbsent) => store.update({ privacy: { pauseWhenAbsent } }).catch(reportError),
          }),
          switchRow({
            title: t("stopOnLock"),
            checked: settings.privacy.stopOnLock,
            onChange: (stopOnLock) => store.update({ privacy: { stopOnLock } }).catch(reportError),
          }),
        ),
      );
    },
  };
}
