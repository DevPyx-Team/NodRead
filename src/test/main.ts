// The test page: a comic-like chapter that scrolls with the head and
// changes chapter with page-turn gestures, without touching other apps.

import "../styles/tokens.css";
import "../styles/base.css";
import "../styles/test.css";

import { api, inApp, on } from "../lib/api";
import { h, replace } from "../lib/dom";
import { t, translateDocument } from "../lib/i18n";
import { store } from "../lib/store";

const PAGES_PER_CHAPTER = 5;
/** A speed older than this is considered stale (no event received). */
const STALE_MS = 250;

const root = document.getElementById("test")!;
const reader = h("div", { class: "reader", tabindex: "0", "aria-label": t("testTitle") });
const chapterLabel = h("span", { class: "muted" });
let chapter = 1;
let speed = 0;
let speedAt = 0;
let position = 0;
let lastFrame = 0;
let atEnd = false;

function renderChapter(): void {
  chapterLabel.textContent = t("chapter", { n: chapter });
  const pages = [];
  for (let i = 1; i <= PAGES_PER_CHAPTER; i++) {
    const n = (chapter - 1) * PAGES_PER_CHAPTER + i;
    pages.push(
      h("div", { class: "page-label" }, t("pageTitle", { n })),
      h("div", { class: "panel tall" }, t("pageText")),
      h("div", { class: "panel-row" }, h("div", { class: "panel" }), h("div", { class: "panel" })),
    );
  }
  replace(
    reader,
    store.settings.calibration ? null : h("p", { class: "test-notice" }, t("testNeedsCalibration")),
    h("div", { class: "sheet" }, pages),
    h("p", { class: "end" }, t("endOfChapter", { n: chapter })),
  );
  reader.scrollTop = 0;
  position = 0;
}

function frame(now: number): void {
  const dt = lastFrame ? Math.min(0.1, (now - lastFrame) / 1000) : 0;
  lastFrame = now;
  const v = now - speedAt > STALE_MS ? 0 : speed;
  // Follow manual scrolling too.
  if (Math.abs(reader.scrollTop - position) > 2) position = reader.scrollTop;
  if (v !== 0) {
    const max = reader.scrollHeight - reader.clientHeight;
    position = Math.max(0, Math.min(max, position + v * dt));
    reader.scrollTop = position;
  }
  const end = reader.scrollTop + reader.clientHeight >= reader.scrollHeight - 4;
  if (end !== atEnd) {
    atEnd = end;
    if (inApp) api.setPageEnd(end).catch(() => undefined);
  }
  requestAnimationFrame(frame);
}

async function init(): Promise<void> {
  await store.init();
  translateDocument();
  document.title = `NodRead — ${t("testTitle")}`;
  replace(
    root,
    h(
      "div",
      { class: "test-bar" },
      h("span", { class: "title" }, t("testTitle")),
      chapterLabel,
      h("span", { class: "spacer" }),
      h("button", { class: "btn small", onclick: () => turn(-1) }, `‹ ${t("previousPage")}`),
      h("button", { class: "btn small primary", onclick: () => turn(1) }, `${t("nextPage")} ›`),
    ),
  );
  document.body.append(reader);
  renderChapter();
  requestAnimationFrame(frame);
  await on("pose", (pose) => {
    if (pose.gesture?.inApp) {
      speed = pose.gesture.scrollSpeed;
      speedAt = performance.now();
    }
  });
  await on("page-action", (event) => {
    if (event.inApp) turn(event.action === "next" ? 1 : -1);
  });
}

function turn(delta: number): void {
  chapter = Math.max(1, chapter + delta);
  renderChapter();
}

init().catch((error: unknown) => console.error(error));
