// About: version, project links, reset (undoable) and uninstall.

import { pageHeader, row } from "../../components/controls";
import { dialog, reportError, toast } from "../../components/feedback";
import { api } from "../../lib/api";
import { h, svg } from "../../lib/dom";
import { icons } from "../../lib/icons";
import { t } from "../../lib/i18n";
import { store } from "../../lib/store";
import type { Page } from "../page";

async function reset(): Promise<void> {
  await api.resetSettings();
  toast(t("resetDone"), { label: t("undo"), run: () => api.undoReset().catch(reportError) }, 8000);
}

async function uninstall(): Promise<void> {
  const choice = await dialog({
    title: t("uninstallConfirmTitle"),
    body: t("uninstallConfirm"),
    actions: [
      { value: "keep", label: t("keepApp") },
      { value: "uninstall", label: t("uninstall"), kind: "danger" },
    ],
    cancel: "keep",
  });
  if (choice !== "uninstall") return;
  try {
    const outcome = await api.uninstall();
    if (outcome === "manual") toast(t("uninstallManual"), undefined, 10000);
    else if (outcome === "notRemoved") toast(t("uninstallNotRemoved"), undefined, 10000);
  } catch (error) {
    toast(t("uninstallFailed", { error: String(error) }));
  }
}

export function aboutPage(): Page {
  return {
    render() {
      return h(
        "div",
        { class: "page", style: { maxWidth: "640px" } },
        pageHeader(t("aboutTitle")),
        h(
          "div",
          { class: "card about-card" },
          h("span", { class: "app-icon" }, svg(icons.logo)),
          h("div", {}, h("h2", {}, t("appName")), h("p", { class: "muted" }, t("version", { v: store.app.version }))),
        ),
        h(
          "div",
          { class: "links" },
          h("button", { class: "btn", onclick: () => api.openProjectPage("source").catch(reportError) }, t("source")),
          h(
            "button",
            { class: "btn", onclick: () => api.openProjectPage("issues").catch(reportError) },
            t("reportIssue"),
          ),
          h(
            "button",
            { class: "btn", onclick: () => api.openProjectPage("ideas").catch(reportError) },
            t("suggestIdea"),
          ),
        ),
        h(
          "div",
          { class: "card" },
          row(
            t("resetTitle"),
            h("button", { class: "btn", onclick: () => reset().catch(reportError) }, t("resetButton")),
            t("resetSub"),
          ),
          row(
            t("uninstallTitle"),
            h("button", { class: "btn danger", onclick: () => uninstall().catch(reportError) }, t("uninstallButton")),
            t("uninstallSub"),
          ),
        ),
      );
    },
  };
}
