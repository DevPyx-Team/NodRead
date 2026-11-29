// The guided calibration dialog, shown on top of whatever app is in front.

import { trapFocus } from "../components/feedback";
import { api } from "../lib/api";
import { h, svg } from "../lib/dom";
import { icons } from "../lib/icons";
import { formatNumber, t, type MessageKey } from "../lib/i18n";
import { chime } from "../lib/sound";
import { store } from "../lib/store";
import type { CalibrationPhase, CalibrationStep } from "../lib/types";

// Must match crates/nodread-core/src/gestures/calibration.rs.
const PREPARE_SECONDS = 2.1;
const HOLD_SECONDS = 1.5;

const STEPS: CalibrationStep[] = ["neutral", "down", "right"];
const TEXT: Record<CalibrationStep, { name: MessageKey; title: MessageKey; sub: MessageKey; icon: string }> = {
  neutral: { name: "calStepNeutral", title: "calDoNeutral", sub: "calDoNeutralSub", icon: icons.headStraight },
  down: { name: "calStepDown", title: "calDoDown", sub: "calDoDownSub", icon: icons.headDown },
  right: { name: "calStepRight", title: "calDoRight", sub: "calDoRightSub", icon: icons.headRight },
};

export class CalibrationView {
  private backdrop: HTMLElement | null = null;
  private lastStep: CalibrationStep | null = null;
  private closeTimer = 0;

  constructor(private readonly root: HTMLElement) {
    document.addEventListener("keydown", (e) => {
      if (!this.backdrop) return;
      if (e.key === "Escape") this.cancel();
      if (e.key === "Tab") trapFocus(this.backdrop, e);
    });
  }

  private cancel(): void {
    api.cancelCalibration().catch(() => undefined);
    this.close();
  }

  close(): void {
    window.clearTimeout(this.closeTimer);
    if (this.backdrop) api.overlayNeedsMouse(false).catch(() => undefined);
    this.backdrop?.remove();
    this.backdrop = null;
    this.lastStep = null;
  }

  private show(card: HTMLElement): void {
    window.clearTimeout(this.closeTimer);
    const focused = this.backdrop?.contains(document.activeElement) ? document.activeElement?.textContent : null;
    const backdrop = h("div", { class: "calib-backdrop" }, card);
    if (this.backdrop) this.backdrop.replaceWith(backdrop);
    else this.root.append(backdrop);
    this.backdrop = backdrop;
    const buttons = [...card.querySelectorAll("button")];
    (buttons.find((b) => b.textContent === focused) ?? buttons[buttons.length - 1])?.focus();
  }

  update(phase: CalibrationPhase): void {
    if (phase.phase === "done") return this.result(phase);
    const index = STEPS.indexOf(phase.step);
    const text = TEXT[phase.step];
    if (phase.step !== this.lastStep && this.lastStep !== null && store.settings.display.sounds) chime("step");
    const stepChanged = phase.step !== this.lastStep;
    this.lastStep = phase.step;

    const within =
      phase.phase === "prepare" ? PREPARE_SECONDS - phase.remaining : PREPARE_SECONDS + phase.progress * HOLD_SECONDS;
    const progress = Math.min(1, within / (PREPARE_SECONDS + HOLD_SECONDS));
    const countdown =
      phase.phase === "prepare"
        ? t("calGetReady", { s: Math.max(1, Math.ceil(phase.remaining)) })
        : t("calHold", { s: Math.max(1, Math.ceil((1 - phase.progress) * HOLD_SECONDS)) });

    // Update in place when only the progress changed (keeps focus steady).
    if (!stepChanged && this.backdrop) {
      this.backdrop
        .querySelector<SVGCircleElement>(".fg")
        ?.style.setProperty("stroke-dasharray", `${progress * 100} 100`);
      const sub = this.backdrop.querySelector(".calib-sub");
      const subText = `${t(text.sub)} ${countdown}`;
      if (sub && sub.textContent !== subText) sub.textContent = subText;
      return;
    }

    const ring = svg(
      '<svg class="track" viewBox="0 0 160 160"><circle class="bg" cx="80" cy="80" r="72" pathLength="100"/><circle class="fg" cx="80" cy="80" r="72" pathLength="100"/></svg>',
    );
    ring.querySelector<SVGCircleElement>(".fg")!.style.strokeDasharray = `${progress * 100} 100`;
    const titleId = "calib-title";
    this.show(
      h(
        "div",
        { class: "calib-card", role: "dialog", "aria-modal": "true", "aria-labelledby": titleId },
        h(
          "ol",
          { class: "stepper", "aria-label": t("calProgress", { n: index + 1 }) },
          STEPS.map((step, i) =>
            h(
              "li",
              {
                class: i < index ? "done" : i === index ? "current" : "",
                "aria-current": i === index ? "step" : undefined,
              },
              h("span", { class: "num" }, i < index ? svg(icons.check) : String(i + 1)),
              t(TEXT[step].name),
            ),
          ),
        ),
        h("div", { class: "big-ring" }, ring, svg(text.icon)),
        h("h2", { id: titleId }, t(text.title)),
        h("p", { class: "calib-sub", "aria-live": "polite" }, `${t(text.sub)} ${countdown}`),
        h(
          "div",
          { class: "calib-actions" },
          h(
            "button",
            {
              class: "btn",
              onclick: () => {
                api.cancelCalibration().catch(() => undefined);
                this.lastStep = null;
                window.setTimeout(() => api.startCalibration().catch(() => undefined), 150);
              },
            },
            t("calRestart"),
          ),
          h(
            "button",
            { class: "btn", onclick: () => this.cancel() },
            t("cancel"),
            " ",
            h("span", { class: "muted small" }, t("escapeKey")),
          ),
        ),
        h("p", { class: "calib-foot" }, t("calFootnote")),
      ),
    );
  }

  private result(phase: Extract<CalibrationPhase, { phase: "done" }>): void {
    const ok = "Ok" in phase.result;
    let title: string;
    let sub: string;
    if ("Ok" in phase.result) {
      const c = phase.result.Ok;
      title = t("calDone");
      sub = t("calDoneSub", { pitch: formatNumber(c.pitchAmplitude, 0), yaw: formatNumber(c.yawAmplitude, 0) });
      if (store.settings.display.sounds) chime("done");
    } else {
      const e = phase.result.Err;
      if (e.kind === "noFace") {
        title = t("calNoFace", { step: t(TEXT[e.step].name) });
        sub = t("calNoFaceSub");
      } else {
        title = t("calTooSmall");
        sub = t("calTooSmallSub", { pitch: formatNumber(e.pitch, 1), yaw: formatNumber(e.yaw, 1) });
      }
    }
    this.lastStep = null;
    // The calibration is over but the result must stay clickable.
    api.overlayNeedsMouse(true).catch(() => undefined);
    this.show(
      h(
        "div",
        {
          class: `calib-card calib-result ${ok ? "ok" : "bad"}`,
          role: "alertdialog",
          "aria-labelledby": "calib-result",
        },
        svg(ok ? icons.check : icons.close),
        h("h2", { id: "calib-result" }, title),
        h("p", { class: "calib-sub" }, sub),
        h(
          "div",
          { class: "calib-actions" },
          ok
            ? null
            : h(
                "button",
                { class: "btn primary", onclick: () => api.startCalibration().catch(() => undefined) },
                t("calRestart"),
              ),
          h("button", { class: "btn", onclick: () => this.close() }, t("close")),
        ),
      ),
    );
    if (ok) this.closeTimer = window.setTimeout(() => this.close(), 2500);
  }
}
