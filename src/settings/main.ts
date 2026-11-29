// The settings window: sidebar navigation, one page at a time, plus the
// first-launch screen.

import "../styles/tokens.css";
import "../styles/base.css";
import "../styles/components.css";
import "../styles/settings.css";

import { toggle } from "../components/controls";
import { dialog, reportError } from "../components/feedback";
import { api, inApp, on } from "../lib/api";
import { h, replace, svg } from "../lib/dom";
import { icons } from "../lib/icons";
import { t, translateDocument, type MessageKey } from "../lib/i18n";
import { matches } from "../lib/keys";
import { store } from "../lib/store";
import type { PoseEvent, ShortcutAction } from "../lib/types";
import type { Page } from "./page";
import { aboutPage } from "./pages/about";
import { appsPage } from "./pages/apps";
import { calibrationPage } from "./pages/calibration";
import { displayPage } from "./pages/display";
import { homePage } from "./pages/home";
import { nextPage } from "./pages/next";
import { privacyPage } from "./pages/privacy";
import { scrollingPage } from "./pages/scrolling";
import { shortcutsPage } from "./pages/shortcuts";
import { welcomePage } from "./pages/welcome";

interface Route {
  id: string;
  label: MessageKey;
  icon: string;
  page: () => Page;
}

const ROUTES: Route[] = [
  { id: "home", label: "navHome", icon: icons.home, page: homePage },
  { id: "scrolling", label: "navScrolling", icon: icons.down, page: scrollingPage },
  { id: "next", label: "navNext", icon: icons.right, page: nextPage },
  { id: "apps", label: "navApps", icon: icons.apps, page: appsPage },
  { id: "display", label: "navDisplay", icon: icons.display, page: displayPage },
  { id: "calibration", label: "navCalibration", icon: icons.calibration, page: calibrationPage },
  { id: "shortcuts", label: "navShortcuts", icon: icons.keyboard, page: shortcutsPage },
  { id: "privacy", label: "navPrivacy", icon: icons.lock, page: privacyPage },
];
const ABOUT: Route = { id: "about", label: "navAbout", icon: icons.info, page: aboutPage };

const app = document.getElementById("app")!;
let current: { id: string; page: Page; main: HTMLElement } | null = null;

/** Navigates to a page by id ("home", "apps"...), or "welcome". */
export function navigate(id: string): void {
  location.hash = id;
}

function routeFromHash(): string {
  const id = location.hash.slice(1);
  if (id === "welcome" || [...ROUTES, ABOUT].some((r) => r.id === id)) return id;
  return store.settings.onboardingDone ? "home" : "welcome";
}

function statusLine(): HTMLElement {
  const s = store.status;
  const settings = store.settings;
  let dot = "ok";
  let text = t("statusActive");
  if (!settings.enabled) {
    dot = "";
    text = t("statusPaused");
  } else if (s.camera === "starting") {
    dot = "warn";
    text = t("statusStarting");
  } else if (s.camera === "locked") {
    dot = "warn";
    text = t("statusLocked");
  } else if (s.camera === "error") {
    dot = "bad";
    text = t("statusError");
  }
  // The state, then what always holds whatever the state (lengths differ
  // between languages: two short lines rather than one that may not fit).
  return h(
    "div",
    { class: "status-line" },
    h("p", { class: "status-state", role: "status" }, h("span", { class: `dot ${dot}` }), text),
    h("p", { class: "status-local" }, t("statusLocal")),
  );
}

function navLink(route: Route, active: string): HTMLElement {
  return h(
    "a",
    {
      class: "nav-link",
      href: `#${route.id}`,
      "aria-current": route.id === active ? "page" : undefined,
    },
    svg(route.icon),
    h("span", {}, t(route.label)),
  );
}

function render(): void {
  const id = routeFromHash();
  if (id === "welcome") {
    document.title = t("welcomeWindowTitle");
    const page = welcomePage();
    const main = h("main", { class: "welcome-main" }, page.render());
    replace(app, main);
    current = { id, page, main };
    syncPoints(page);
    return;
  }
  document.title = t("settingsTitle");
  const route = [...ROUTES, ABOUT].find((r) => r.id === id) ?? ROUTES[0];
  const page = route.page();
  const main = h("main", { class: "content", id: "content", tabindex: "-1" }, page.render());
  const sidebar = h(
    "nav",
    { class: "sidebar", "aria-label": t("settingsTitle") },
    h(
      "div",
      { class: "brand" },
      h("div", { class: "brand-name" }, svg(icons.logo), h("span", {}, t("appName"))),
      statusLine(),
    ),
    h(
      "ul",
      { class: "nav" },
      ROUTES.map((r) => h("li", {}, navLink(r, route.id))),
    ),
    h("div", { class: "nav-bottom" }, navLink(ABOUT, route.id)),
  );
  const changedPage = current?.id !== route.id;
  replace(app, h("div", { class: "shell" }, sidebar, main));
  current = { id: route.id, page, main };
  syncPoints(page);
  if (changedPage) main.focus({ preventScroll: true });
}

let pointsWanted = false;
function syncPoints(page: Page): void {
  const wanted = Boolean(page.wantsPoints);
  if (wanted !== pointsWanted && inApp) {
    pointsWanted = wanted;
    api.wantFacePoints(wanted).catch(() => undefined);
  }
}

/**
 * Rebuilds the current page after a change, keeping the keyboard focus on
 * the same control (matched by role, label and value).
 */
export function refresh(): void {
  if (!current) return;
  const active = document.activeElement as HTMLElement | null;
  const key = active && current.main.contains(active) ? focusKey(active) : null;
  const scroll = current.main.scrollTop;
  render();
  if (!current) return;
  current.main.scrollTop = scroll;
  if (key) {
    const match = [...current.main.querySelectorAll<HTMLElement>(key.tag)].find((el) => focusKey(el)?.id === key.id);
    match?.focus({ preventScroll: true });
  }
}

function focusKey(el: HTMLElement): { tag: string; id: string } {
  const tag = el.tagName.toLowerCase();
  const input = el as HTMLInputElement;
  const id = [
    el.getAttribute("aria-label") ?? "",
    tag === "input" ? `${input.type}:${input.value}` : "",
    tag === "button" || tag === "a" ? (el.textContent ?? "") : "",
    el.closest("[data-section]")?.getAttribute("data-section") ?? "",
  ].join("|");
  return { tag, id };
}

/** Shortcuts handled by the window itself when they are not system-wide. */
function onKeyDown(event: KeyboardEvent): void {
  const s = store.settings.shortcuts;
  if (s.global) return;
  const target = event.target as HTMLElement;
  if (target.closest(".shortcut-field.recording")) return;
  const actions: [string, ShortcutAction][] = [
    [s.toggle, "toggle"],
    [s.recenter, "recenter"],
    [s.pick, "pick"],
    [s.hideElements, "hideElements"],
    [s.recalibrate, "recalibrate"],
    [s.settings, "settings"],
  ];
  for (const [combo, action] of actions) {
    if (matches(event, combo)) {
      event.preventDefault();
      api.runShortcut(action).catch(reportError);
      return;
    }
  }
}

/** Closing the window, set to "ask": keep NodRead in the background, or quit. */
async function askHowToClose(): Promise<void> {
  let remember = false;
  const body = h(
    "div",
    {},
    h("p", {}, t("closeAskBody")),
    h(
      "div",
      { class: "row remember-row" },
      h("span", { class: "title" }, t("closeRemember")),
      toggle({ checked: false, label: t("closeRemember"), onChange: (on) => (remember = on) }),
    ),
  );
  const choice = await dialog<"background" | "quit" | "cancel">({
    title: t("closeAskTitle"),
    body,
    actions: [
      { value: "background", label: t("closeKeep"), kind: "primary" },
      { value: "quit", label: t("closeQuitApp") },
      { value: "cancel", label: t("cancel") },
    ],
    cancel: "cancel",
  });
  if (choice === "cancel") return;
  if (remember) await store.update({ closeAction: choice });
  if (choice === "quit") await api.runShortcut("quit");
  else await api.hideWindow();
}

async function init(): Promise<void> {
  await store.init();
  translateDocument();
  let lastSettings = store.settings;
  let lastStatus = store.status;
  store.subscribe(() => {
    const settingsChanged = store.settings !== lastSettings;
    const statusChanged = store.status !== lastStatus;
    lastSettings = store.settings;
    lastStatus = store.status;
    if (settingsChanged || (statusChanged && current?.page.followsStatus)) refresh();
    else if (statusChanged) {
      const line = document.querySelector(".status-line");
      line?.replaceWith(statusLine());
    }
  });
  window.addEventListener("hashchange", render);
  document.addEventListener("keydown", onKeyDown);
  await on("navigate", (page) => navigate(page));
  await on("close-asked", () => askHowToClose().catch(reportError));
  // A hidden window has nothing to redraw.
  await on("pose", (pose: PoseEvent) => {
    if (!document.hidden) current?.page.onPose?.(pose);
  });
  render();
}

init().catch((error: unknown) => {
  app.textContent = String(error);
});
