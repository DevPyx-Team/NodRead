// Shortcuts: every NodRead shortcut can be changed; system-wide or not.

import { pageHeader, row, switchRow } from "../../components/controls";
import { reportError } from "../../components/feedback";
import { shortcutField } from "../../components/shortcut";
import { h } from "../../lib/dom";
import { t, type MessageKey } from "../../lib/i18n";
import { store } from "../../lib/store";
import type { Shortcuts } from "../../lib/types";
import type { Page } from "../page";

const ENTRIES: [keyof Omit<Shortcuts, "global">, MessageKey][] = [
  ["toggle", "scToggle"],
  ["recenter", "scRecenter"],
  ["pick", "scPick"],
  ["hideElements", "scHideElements"],
  ["recalibrate", "scRecalibrate"],
  ["settings", "scSettings"],
];

export function shortcutsPage(): Page {
  return {
    render() {
      const s = store.settings.shortcuts;
      return h(
        "div",
        { class: "page" },
        pageHeader(t("shortcutsTitle"), t("shortcutsIntro")),
        h(
          "div",
          { class: "card" },
          ENTRIES.map(([key, label]) =>
            row(
              t(label),
              shortcutField({
                name: t(label),
                value: s[key],
                onChange: (combo) => store.update({ shortcuts: { [key]: combo } }).catch(reportError),
              }),
            ),
          ),
        ),
        h("p", { class: "hint small" }, t("shortcutsHint")),
        h(
          "div",
          { class: "card" },
          switchRow({
            title: t("shortcutsGlobal"),
            sub: t("shortcutsGlobalSub"),
            checked: s.global,
            onChange: (global) => store.update({ shortcuts: { global } }).catch(reportError),
          }),
        ),
      );
    },
  };
}
