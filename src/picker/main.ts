// The picker: the element under the pointer
// is outlined; a click asks how to use it.

import "../styles/tokens.css";
import "../styles/base.css";
import "../styles/components.css";
import "../styles/picker.css";

import { trapFocus } from "../components/feedback";
import { api, inApp, on } from "../lib/api";
import { h, replace, svg } from "../lib/dom";
import { icons } from "../lib/icons";
import { t, translateDocument } from "../lib/i18n";
import { store } from "../lib/store";
import type { PageAction, PickerHover, PickerInfo } from "../lib/types";

const root = document.getElementById("picker")!;
let info: PickerInfo | null = null;
let hover: PickerHover | null = null;
let clicked: { x: number; y: number; hover: PickerHover | null } | null = null;

const outline = h("div", { class: "pick-outline", hidden: true });
const tag = h("div", { class: "pick-tag", hidden: true });

function banner(): HTMLElement {
  return h(
    "div",
    { class: "pick-banner", role: "status" },
    svg(icons.cursor),
    h("span", {}, h("strong", {}, t("pickMode")), ` · ${t("pickHint")}`),
    h("kbd", {}, t("escapeKey")),
  );
}

function showHover(): void {
  const frame = clicked ? clicked.hover?.frame : hover?.frame;
  outline.hidden = !frame;
  tag.hidden = !frame;
  if (!frame) return;
  Object.assign(outline.style, {
    left: `${frame.x - 4}px`,
    top: `${frame.y - 4}px`,
    width: `${frame.width + 8}px`,
    height: `${frame.height + 8}px`,
  });
  const label = (clicked ? clicked.hover : hover)?.label;
  tag.textContent = label ? t("quoted", { text: label }) : t("elementUnnamed");
  Object.assign(tag.style, { left: `${frame.x}px`, top: `${Math.max(4, frame.y - 30)}px` });
}

function cancel(): void {
  api.pickerCancel().catch(() => undefined);
}

function choose(x: number, y: number): void {
  if (!info) return;
  clicked = { x, y, hover };
  showHover();
  const buttonPossible = info.buttonsSupported && Boolean(clicked.hover?.frame);
  let kind: "button" | "position" = buttonPossible ? "button" : "position";
  let action: PageAction = info.action;

  const option = (value: "button" | "position", title: string, sub: string, disabled: boolean) =>
    h(
      "button",
      {
        class: "choice",
        role: "radio",
        "aria-checked": String(kind === value),
        disabled,
        onclick: () => {
          kind = value;
          for (const el of dialogEl.querySelectorAll<HTMLElement>("[role=radio]")) {
            el.setAttribute("aria-checked", String(el.dataset.value === value));
          }
        },
        dataset: { value },
      },
      h("span", { class: "title" }, title),
      h("span", { class: "sub" }, sub),
    );

  const select = h(
    "select",
    {
      "aria-label": t("actionLabel"),
      onchange: (e: Event) => (action = (e.target as HTMLSelectElement).value as PageAction),
    },
    h("option", { value: "next", selected: action === "next" }, t("nextPage")),
    h("option", { value: "previous", selected: action === "previous" }, t("previousPage")),
  );

  const dialogEl = h(
    "div",
    { class: "pick-dialog", role: "dialog", "aria-modal": "true", "aria-labelledby": "pick-title" },
    h(
      "header",
      {},
      h("h2", { id: "pick-title" }, t("useFor")),
      h("span", { class: "muted small" }, t("profileOf", { app: info.profileName })),
    ),
    h("div", { class: "title" }, h("strong", {}, t("clickOn"))),
    h(
      "div",
      { class: "pick-options", role: "radiogroup", "aria-label": t("clickOn") },
      option("button", t("thisButton"), buttonPossible ? t("thisButtonSub") : t("pickNoElement"), !buttonPossible),
      option("position", t("screenPosition"), t("screenPositionSub"), false),
    ),
    h(
      "div",
      { class: "pick-footer" },
      h("strong", {}, t("actionLabel")),
      select,
      h("span", { class: "spacer" }),
      h(
        "button",
        {
          class: "btn",
          onclick: () => {
            clicked = null;
            render();
          },
        },
        t("cancel"),
      ),
      h(
        "button",
        {
          class: "btn primary",
          onclick: () => api.pickerCommit(kind, action, x, y).catch((e: unknown) => console.error(e)),
        },
        t("pickSave"),
      ),
    ),
  );
  dialogEl.addEventListener("click", (e) => e.stopPropagation());
  dialogEl.addEventListener("keydown", (e) => {
    if (e.key === "Tab") trapFocus(dialogEl, e);
  });
  render(dialogEl);
  dialogEl.querySelector<HTMLButtonElement>(".btn.primary")?.focus();
}

function render(dialogEl?: HTMLElement): void {
  replace(root, h("div", { class: "pick-shade" }), outline, tag, banner(), dialogEl ?? null);
  showHover();
}

async function init(): Promise<void> {
  await store.init();
  translateDocument();
  render();
  await on("picker-start", (payload) => {
    info = payload;
    clicked = null;
    render();
  });
  await on("picker-hover", (payload) => {
    hover = payload;
    if (!clicked) showHover();
  });
  document.addEventListener("click", (e) => {
    if (clicked || (e.target as HTMLElement).closest(".pick-banner")) return;
    choose(e.clientX, e.clientY);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") cancel();
  });
}

init()
  .then(() => {
    // Outside the app, ?preview shows a hovered button.
    if (inApp || !new URLSearchParams(location.search).has("preview")) return;
    info = {
      app: { id: "com.google.Chrome", name: "Google Chrome", pid: 1 },
      profileName: "mangadex.org",
      action: "next",
      buttonsSupported: true,
    };
    hover = { frame: { x: 640, y: 420, width: 320, height: 52 }, label: "Chapitre suivant", role: "AXLink" };
    render();
    if (new URLSearchParams(location.search).has("dialog")) choose(800, 446);
  })
  .catch((error: unknown) => console.error(error));
