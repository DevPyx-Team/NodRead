// Display: theme, on-screen elements and accessibility options.

import { pageHeader, segmented, switchRow } from "../../components/controls";
import { reportError } from "../../components/feedback";
import { h } from "../../lib/dom";
import { t } from "../../lib/i18n";
import { keyText } from "../../lib/keys";
import { DEFAULT_LAYOUT } from "../../lib/layout";
import { store } from "../../lib/store";
import type { CloseAction, DisplaySettings, Language, TextSize, Theme } from "../../lib/types";
import type { Page } from "../page";

export function displayPage(): Page {
  const save = (display: Partial<DisplaySettings>) => store.update({ display }).catch(reportError);
  return {
    render() {
      const d = store.settings.display;
      return h(
        "div",
        { class: "page" },
        pageHeader(t("displayTitle"), t("displayIntro")),
        h(
          "div",
          { class: "cols" },
          h(
            "div",
            { class: "card" },
            h(
              "div",
              { class: "row", style: { flexDirection: "column", alignItems: "stretch", paddingTop: "16px" } },
              h("span", { class: "title" }, t("theme")),
              segmented<Theme>({
                label: t("theme"),
                wide: true,
                choices: [
                  { value: "light", label: t("themeLight") },
                  { value: "dark", label: t("themeDark") },
                  { value: "system", label: t("themeSystem") },
                ],
                value: d.theme,
                onChange: (theme) => save({ theme }),
              }),
            ),
            h(
              "div",
              { class: "row", style: { flexDirection: "column", alignItems: "stretch" } },
              h("span", { class: "title" }, t("language")),
              segmented<Language>({
                label: t("language"),
                wide: true,
                choices: [
                  { value: "system", label: t("languageSystem") },
                  { value: "fr", label: t("languageFr") },
                  { value: "en", label: t("languageEn") },
                ],
                value: d.language,
                onChange: (language) => save({ language }),
              }),
            ),
            switchRow({ title: t("indicator"), checked: d.indicator, onChange: (indicator) => save({ indicator }) }),
            switchRow({ title: t("scrollBar"), checked: d.scrollBar, onChange: (scrollBar) => save({ scrollBar }) }),
            switchRow({ title: t("turnBar"), checked: d.turnBar, onChange: (turnBar) => save({ turnBar }) }),
            switchRow({
              title: t("cameraPreview"),
              checked: d.cameraPreview,
              onChange: (cameraPreview) => save({ cameraPreview }),
            }),
            switchRow({
              title: t("hideAll"),
              sub: store.settings.shortcuts.hideElements
                ? t("hideAllSub", { keys: keyText(store.settings.shortcuts.hideElements) })
                : undefined,
              checked: d.elementsHidden,
              onChange: (elementsHidden) => save({ elementsHidden }),
            }),
            h(
              "div",
              { class: "row", style: { flexDirection: "column", alignItems: "stretch", gap: "10px" } },
              h("span", { class: "sub" }, t("moveHint")),
              h("button", { class: "btn", onclick: () => save({ layout: DEFAULT_LAYOUT }) }, t("resetPositions")),
            ),
          ),
          h(
            "div",
            { class: "col-stack" },
            h(
              "div",
              { class: "card" },
              h("h2", { class: "section-title" }, t("accessibilityHeading")),
              h(
                "div",
                { class: "row", style: { flexDirection: "column", alignItems: "stretch" } },
                h("span", { class: "title" }, t("textSize")),
                segmented<TextSize>({
                  label: t("textSize"),
                  wide: true,
                  choices: [
                    { value: "normal", label: t("sizeNormal") },
                    { value: "large", label: t("sizeLarge") },
                    { value: "extraLarge", label: t("sizeExtraLarge") },
                  ],
                  value: d.textSize,
                  onChange: (textSize) => save({ textSize }),
                }),
              ),
              switchRow({
                title: t("highContrast"),
                checked: d.highContrast,
                onChange: (highContrast) => save({ highContrast }),
              }),
              switchRow({
                title: t("reduceMotion"),
                sub: t("reduceMotionSub"),
                checked: d.reduceMotion,
                onChange: (reduceMotion) => save({ reduceMotion }),
              }),
              switchRow({
                title: t("sounds"),
                sub: t("soundsSub"),
                checked: d.sounds,
                onChange: (sounds) => save({ sounds }),
              }),
            ),
            h(
              "div",
              { class: "card" },
              h("h2", { class: "section-title" }, t("windowHeading")),
              h(
                "div",
                { class: "row", style: { flexDirection: "column", alignItems: "stretch" } },
                h("span", { class: "title" }, t("closeTitle")),
                h("span", { class: "sub" }, t("closeSub")),
                segmented<CloseAction>({
                  label: t("closeTitle"),
                  wide: true,
                  choices: [
                    { value: "background", label: t("closeBackground") },
                    { value: "quit", label: t("closeQuit") },
                    { value: "ask", label: t("closeAsk") },
                  ],
                  value: store.settings.closeAction,
                  onChange: (closeAction) => store.update({ closeAction }).catch(reportError),
                }),
              ),
            ),
          ),
        ),
      );
    },
  };
}
