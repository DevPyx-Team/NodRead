// The on-screen elements can be moved at any time: the overlay lets clicks
// through, except over its elements (Rust follows the pointer and says which
// element it is over). Hovering an element shows its tools (S/M/L size, ×
// to hide it); dragging it moves it. A shortcut hides or shows them all.

import { reportError } from "../components/feedback";
import { api, inApp, on } from "../lib/api";
import { h } from "../lib/dom";
import { t, type MessageKey } from "../lib/i18n";
import { store } from "../lib/store";
import type { DisplaySettings, ElementSize, HitArea, Layout } from "../lib/types";

type Key = keyof Layout;

const NAMES: Record<Key, MessageKey> = {
  indicator: "elIndicator",
  scrollBar: "elScrollBar",
  turnBar: "elTurnBar",
  cameraPreview: "elCamera",
};

const VISIBILITY: Record<Key, keyof DisplaySettings> = {
  indicator: "indicator",
  scrollBar: "scrollBar",
  turnBar: "turnBar",
  cameraPreview: "cameraPreview",
};

/** Extra room around each element where the pointer still counts as over it. */
const MARGIN = 6;

const clamp = (v: number) => Math.min(1, Math.max(0, v));

export class Arranger {
  private hovered: Key | null = null;
  private dragging = false;
  private lastReport = "";

  constructor(
    private readonly elements: Record<Key, HTMLElement>,
    private readonly visible: Record<Key, () => boolean>,
  ) {
    const observer = new ResizeObserver(() => this.report());
    for (const key of Object.keys(elements) as Key[]) {
      this.makeDraggable(key);
      observer.observe(elements[key]);
      // Outside the app (design preview), the browser says what is hovered.
      if (!inApp) {
        elements[key].addEventListener("mouseenter", () => this.setHovered(key));
        elements[key].addEventListener("mouseleave", () => this.setHovered(null));
      }
    }
    window.addEventListener("resize", () => this.report());
    on("overlay-hover", (key) => this.setHovered(key as Key | null)).catch(reportError);
  }

  /** After a settings change: positions, sizes or visibility may differ. */
  refresh(): void {
    if (this.hovered && !this.visible[this.hovered]()) this.hovered = null;
    this.renderTools();
    this.report();
  }

  /** Shows an element's tools, as when hovered (design preview). */
  preview(key: Key): void {
    this.setHovered(key);
  }

  private setHovered(key: Key | null): void {
    if (this.dragging || key === this.hovered) return;
    this.hovered = key;
    this.renderTools();
    this.report();
  }

  /** Tells Rust where the elements (and the tools shown) are. */
  private report(): void {
    const areas: HitArea[] = [];
    for (const key of Object.keys(this.elements) as Key[]) {
      const el = this.elements[key];
      if (el.hidden) continue;
      const parts = [el, ...el.querySelectorAll<HTMLElement>("[data-hit], .el-tools")];
      const rects = parts.map((p) => p.getBoundingClientRect()).filter((r) => r.width > 0 && r.height > 0);
      if (rects.length === 0) continue;
      const left = Math.min(...rects.map((r) => r.left)) - MARGIN;
      const top = Math.min(...rects.map((r) => r.top)) - MARGIN;
      const right = Math.max(...rects.map((r) => r.right)) + MARGIN;
      const bottom = Math.max(...rects.map((r) => r.bottom)) + MARGIN;
      areas.push({ key, x: left, y: top, width: right - left, height: bottom - top });
    }
    const text = JSON.stringify(areas);
    if (text === this.lastReport || !inApp) return;
    this.lastReport = text;
    api.overlayHitAreas(areas).catch(reportError);
  }

  /** Removed with ×: hidden, and remembered so the shortcut brings it back. */
  private dismiss(key: Key): void {
    const dismissed = [...store.settings.display.dismissed.filter((k) => k !== key), key];
    store.update({ display: { [VISIBILITY[key]]: false, dismissed } }).catch(reportError);
  }

  private renderTools(): void {
    for (const key of Object.keys(this.elements) as Key[]) {
      const el = this.elements[key];
      const hovered = key === this.hovered;
      el.classList.toggle("hovered", hovered);
      el.querySelector(".el-tools")?.remove();
      if (!hovered || el.hidden) continue;
      const size = store.settings.display.layout[key].size;
      const name = t(NAMES[key]);
      el.append(
        h(
          "div",
          { class: "el-tools", role: "group", "aria-label": t("sizeOf", { name }) },
          (["S", "M", "L"] as ElementSize[]).map((s) =>
            h(
              "button",
              {
                "aria-pressed": String(s === size),
                onclick: () => store.update({ display: { layout: { [key]: { size: s } } } }).catch(reportError),
              },
              s,
            ),
          ),
          h(
            "button",
            {
              "aria-label": t("hideElement", { name }),
              title: t("hideElement", { name }),
              onclick: () => this.dismiss(key),
            },
            "×",
          ),
        ),
      );
    }
  }

  private makeDraggable(key: Key): void {
    const el = this.elements[key];
    el.addEventListener("pointerdown", (event) => {
      const target = event.target as HTMLElement;
      if (event.button !== 0 || target.closest(".el-tools, .th-handle")) return;
      event.preventDefault();
      el.setPointerCapture(event.pointerId);
      el.classList.add("dragging");
      this.dragging = true;
      if (inApp) api.overlayDragging(true).catch(reportError);
      const start = { x: event.clientX, y: event.clientY };
      const origin = store.settings.display.layout[key];
      const at = (e: PointerEvent) => ({
        x: clamp(origin.x + (e.clientX - start.x) / window.innerWidth),
        y: clamp(origin.y + (e.clientY - start.y) / window.innerHeight),
      });
      const move = (e: PointerEvent) => {
        const p = at(e);
        el.style.left = `${p.x * 100}%`;
        el.style.top = `${p.y * 100}%`;
      };
      const up = (e: PointerEvent) => {
        el.removeEventListener("pointermove", move);
        el.removeEventListener("pointerup", up);
        el.removeEventListener("pointercancel", up);
        el.classList.remove("dragging");
        this.dragging = false;
        if (inApp) api.overlayDragging(false).catch(reportError);
        store.update({ display: { layout: { [key]: at(e) } } }).catch(reportError);
        this.report();
      };
      el.addEventListener("pointermove", move);
      el.addEventListener("pointerup", up);
      el.addEventListener("pointercancel", up);
    });
  }
}
