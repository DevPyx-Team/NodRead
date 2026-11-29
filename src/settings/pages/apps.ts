// Apps: per-app profiles. For each, what "next page" and "previous page" do
// (a designated button, a key, a fixed position) and the sensitivity.

import { pageHeader, row, segmented, toggle } from "../../components/controls";
import { dialog, reportError, toast } from "../../components/feedback";
import { shortcutField } from "../../components/shortcut";
import { api } from "../../lib/api";
import { describeBinding } from "../../lib/describe";
import { h } from "../../lib/dom";
import { t } from "../../lib/i18n";
import { store } from "../../lib/store";
import type { AppInfo, AppProfile, Binding, Bindings, PageAction, Sensitivity } from "../../lib/types";
import { refresh } from "../main";
import type { Page } from "../page";

/** Selected profile id; `null` is "All apps". Kept across re-renders. */
let selected: string | null = null;

/** Selects an app's profile (creating it when needed), e.g. from Home. */
export function selectApp(id: string, name: string): void {
  selected = id;
  if (!store.settings.apps.some((a) => a.id === id)) {
    api.addApp(id, name).catch(reportError);
  }
}

type Kind = Binding["kind"];

function hasValue(binding: Binding): boolean {
  if (binding.kind === "button") return Boolean(binding.element.role || binding.element.label);
  return binding.kind !== "none";
}

async function saveBindings(appId: string | null, bindings: Bindings): Promise<void> {
  if (appId === null) {
    await store.update({ defaultBindings: bindings });
    return;
  }
  const apps = store.settings.apps.map((a) => (a.id === appId ? { ...a, bindings } : a));
  await store.update({ apps });
}

async function saveProfile(appId: string, change: Partial<AppProfile>): Promise<void> {
  const apps = store.settings.apps.map((a) => (a.id === appId ? { ...a, ...change } : a));
  await store.update({ apps });
}

/** Whether a profile is a website's (`site:host`) rather than an app's. */
function isSite(id: string): boolean {
  return id.startsWith("site:");
}

function startPicker(app: AppProfile | null, action: PageAction): void {
  api
    .startPicker(app?.id ?? null, action)
    .then(() => toast(t("pickerOpened", { app: app?.name ?? "" })))
    .catch((error: unknown) => {
      const code = String(error);
      if (code.includes("appNotRunning")) toast(t("appNotRunning", { app: app?.name ?? "" }));
      else if (code.includes("chooseApp")) toast(t("errChooseApp"));
      else reportError(error);
    });
}

function bindingEditor(app: AppProfile | null, action: PageAction, bindings: Bindings): HTMLElement[] {
  const binding = bindings[action];
  const title = action === "next" ? t("nextPage") : t("previousPage");
  const buttonsAllowed = app !== null && store.app.buttonsSupported;
  // Buttons and positions belong to one app: "All apps" only sends keys.
  const kinds: { value: Kind; label: string }[] = [
    ...(buttonsAllowed ? [{ value: "button" as const, label: t("kindButton") }] : []),
    { value: "keys", label: t("kindKeys") },
    ...(app ? [{ value: "position" as const, label: t("kindPosition") }] : []),
    { value: "none", label: t("kindNone") },
  ];
  const setBinding = (next: Binding) =>
    saveBindings(app?.id ?? null, { ...bindings, [action]: next }).catch(reportError);

  let detail: HTMLElement | null = null;
  if (binding.kind === "button") {
    detail = h(
      "div",
      { class: "binding-detail" },
      h(
        "span",
        {},
        hasValue(binding)
          ? t("buttonLabel", { label: binding.element.label || binding.element.role })
          : t("noButtonYet"),
      ),
      h(
        "button",
        { class: "btn small", onclick: () => startPicker(app, action) },
        hasValue(binding) ? t("chooseAgain") : t("chooseButton"),
      ),
    );
  } else if (binding.kind === "keys") {
    detail = h(
      "div",
      { class: "binding-detail" },
      h("span", {}, t("keyLabel")),
      shortcutField({
        name: title,
        value: binding.keys,
        allowPlain: true,
        onChange: (keys) => keys && setBinding({ kind: "keys", keys }),
      }),
    );
  } else if (binding.kind === "none") {
    detail = h("div", { class: "binding-detail" }, h("span", { class: "muted" }, t("noneDetail")));
  } else if (binding.kind === "position") {
    detail = h(
      "div",
      { class: "binding-detail" },
      h("span", {}, t("positionLabel", { x: Math.round(binding.x), y: Math.round(binding.y) })),
      h("button", { class: "btn small", onclick: () => startPicker(app, action) }, t("chooseAgain")),
    );
  }

  return [
    h(
      "div",
      { class: "row", "data-section": action },
      h("span", { class: "title" }, title),
      kinds.length < 2
        ? null
        : segmented({
            label: title,
            choices: kinds,
            value: binding.kind,
            // A button or a position is designated on screen: open the picker,
            // which saves the binding. A key starts from the arrow keys.
            onChange: (kind) => {
              if (kind === "none") {
                setBinding({ kind: "none" });
              } else if (kind === "keys") {
                setBinding({ kind: "keys", keys: action === "next" ? "ArrowRight" : "ArrowLeft" });
              } else {
                startPicker(app, action);
                // Nothing is saved until the picker is confirmed.
                refresh();
              }
            },
          }),
    ),
    ...(detail ? [detail] : []),
  ];
}

async function addAppDialog(): Promise<void> {
  const running = await api.listRunningApps().catch(() => [] as AppInfo[]);
  const known = new Set(store.settings.apps.map((a) => a.id));
  // The site open in the browser comes first: its profile applies only to it.
  const site = store.status.readingSite;
  const siteEntry: AppInfo[] = site ? [{ id: `site:${site}`, name: site, pid: 0 }] : [];
  const candidates = [...siteEntry, ...running].filter((a) => !known.has(a.id));
  let choice: AppInfo | null = candidates[0] ?? null;
  const list = h(
    "div",
    { class: "app-choices", role: "radiogroup", "aria-label": t("openApps") },
    candidates.map((app) => {
      const item = h(
        "button",
        {
          class: "choice app-choice",
          role: "radio",
          "aria-checked": String(app === choice),
          onclick: () => {
            choice = app;
            list.querySelectorAll("[role=radio]").forEach((el) => el.setAttribute("aria-checked", String(el === item)));
          },
        },
        h("span", { class: "title" }, app.name),
        h(
          "span",
          { class: "sub" },
          isSite(app.id) ? t("siteIn", { browser: store.status.readingApp?.name ?? "" }) : app.id,
        ),
      );
      return item;
    }),
  );
  const body = h(
    "div",
    {},
    h("p", { class: "muted", style: { marginBottom: "12px" } }, candidates.length ? t("openApps") : t("noOpenApps")),
    candidates.length ? list : null,
  );
  const result = await dialog({
    title: t("addAppTitle"),
    body,
    actions: [
      { value: "cancel", label: t("cancel") },
      ...(candidates.length ? [{ value: "add" as const, label: t("add"), kind: "primary" as const }] : []),
    ],
    cancel: "cancel",
  });
  if (result === "add" && choice) {
    const app: AppInfo = choice;
    selected = app.id;
    await api.addApp(app.id, app.name);
  }
}

export function appsPage(): Page {
  return {
    render() {
      const s = store.settings;
      // `selected` may name an app being added (from Home): it shows up
      // with the next settings update.
      const app = s.apps.find((a) => a.id === selected) ?? null;
      const shown = app ? app.id : null;
      const bindings = app?.bindings ?? s.defaultBindings;

      const entry = (id: string | null, title: string, sub: string) =>
        h(
          "button",
          {
            class: "choice",
            "aria-pressed": String(shown === id),
            onclick: () => {
              selected = id;
              refresh();
            },
          },
          h("span", { class: "title" }, title),
          h("span", { class: "sub" }, sub),
        );

      const summary = (b: Bindings) =>
        t("appSummary", { next: describeBinding(b.next), previous: describeBinding(b.previous) });

      const sensitivities: { value: Sensitivity | "default"; label: string }[] = [
        { value: "default", label: t("byDefault") },
        { value: "gentle", label: t("gentle") },
        { value: "normal", label: t("normal") },
        { value: "responsive", label: t("responsive") },
      ];

      const detail = h(
        "div",
        { class: "card" },
        app
          ? h(
              "div",
              { class: "row" },
              h("span", { class: "title" }, t("activeIn", { app: app.name })),
              toggle({
                checked: app.enabled,
                label: t("activeIn", { app: app.name }),
                onChange: (enabled) => saveProfile(app.id, { enabled }).catch(reportError),
              }),
            )
          : null,
        row(
          t("scrollInApp"),
          toggle({
            checked: app ? app.scroll : s.defaultScroll,
            label: t("scrollInApp"),
            onChange: (scroll) =>
              (app ? saveProfile(app.id, { scroll }) : store.update({ defaultScroll: scroll })).catch(reportError),
          }),
          t("scrollInAppSub"),
        ),
        h("div", { class: "row-sep" }),
        ...bindingEditor(app, "next", bindings),
        h("div", { class: "row-sep" }),
        ...bindingEditor(app, "previous", bindings),
        !store.app.buttonsSupported
          ? h("p", { class: "hint small", style: { padding: "0 20px 12px" } }, t("buttonsUnsupported"))
          : null,
        !app ? h("p", { class: "hint small", style: { padding: "0 20px 12px" } }, t("allAppsNoButton")) : null,
        app
          ? row(
              t("sensitivityInApp"),
              segmented({
                label: t("sensitivityInApp"),
                choices: sensitivities,
                value: app.sensitivity ?? "default",
                onChange: (value) =>
                  saveProfile(app.id, { sensitivity: value === "default" ? null : (value as Sensitivity) }).catch(
                    reportError,
                  ),
              }),
              t("sensitivityInAppSub"),
            )
          : null,
        app
          ? h(
              "div",
              { class: "remove-app" },
              h(
                "button",
                {
                  class: "link",
                  style: { color: "var(--danger)" },
                  onclick: () => {
                    selected = null;
                    store.update({ apps: s.apps.filter((a) => a.id !== app.id) }).catch(reportError);
                  },
                },
                t("removeApp"),
              ),
            )
          : null,
      );

      return h(
        "div",
        { class: "page" },
        pageHeader(t("appsTitle"), t("appsIntro")),
        h(
          "div",
          { class: "apps-layout" },
          h(
            "div",
            { class: "apps-list" },
            entry(null, t("allApps"), t("allAppsSub")),
            s.apps.map((a) =>
              entry(a.id, a.name, isSite(a.id) ? `${t("siteLabel")} · ${summary(a.bindings)}` : summary(a.bindings)),
            ),
            h("button", { class: "add-app", onclick: () => addAppDialog().catch(reportError) }, t("addApp")),
          ),
          detail,
        ),
      );
    },
  };
}
