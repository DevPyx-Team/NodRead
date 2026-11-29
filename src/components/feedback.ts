// Dialogs and toasts.

import { h } from "../lib/dom";
import { t } from "../lib/i18n";

/** Opens a modal dialog; resolves with the chosen action. Escape cancels. */
export function dialog<T extends string>(options: {
  title: string;
  body: Node | string;
  actions: { value: T; label: string; kind?: "primary" | "danger" }[];
  cancel: T;
}): Promise<T> {
  return new Promise((resolve) => {
    const previous = document.activeElement as HTMLElement | null;
    const titleId = `dialog-${Date.now()}`;
    const close = (value: T) => {
      backdrop.remove();
      previous?.focus();
      resolve(value);
    };
    const buttons = options.actions.map((a) =>
      h(
        "button",
        {
          class: `btn ${a.kind === "primary" ? "primary" : a.kind === "danger" ? "danger solid" : ""}`,
          onclick: () => close(a.value),
        },
        a.label,
      ),
    );
    const modal = h(
      "div",
      { class: "modal", role: "dialog", "aria-modal": "true", "aria-labelledby": titleId },
      h("h2", { id: titleId }, options.title),
      typeof options.body === "string" ? h("p", {}, options.body) : options.body,
      h("div", { class: "actions" }, buttons),
    );
    const backdrop = h("div", { class: "modal-backdrop" }, modal);
    backdrop.addEventListener("keydown", (e) => {
      if (e.key === "Escape") close(options.cancel);
      if (e.key === "Tab") trapFocus(modal, e);
    });
    backdrop.addEventListener("click", (e) => {
      if (e.target === backdrop) close(options.cancel);
    });
    document.body.append(backdrop);
    buttons[0]?.focus();
  });
}

/** Keeps Tab navigation inside `container`. */
export function trapFocus(container: HTMLElement, event: KeyboardEvent): void {
  const focusable = [
    ...container.querySelectorAll<HTMLElement>(
      'button:not([disabled]), input:not([disabled]), select, [tabindex]:not([tabindex="-1"])',
    ),
  ];
  if (focusable.length === 0) return;
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}

let current: HTMLElement | null = null;

/** Shows a short message at the bottom, with an optional action (e.g. Undo). */
export function toast(message: string, action?: { label: string; run: () => void }, ms = 5000): void {
  current?.remove();
  const el = h(
    "div",
    { class: "toast", role: "status" },
    h("span", {}, message),
    action
      ? h(
          "button",
          {
            class: "link",
            onclick: () => {
              el.remove();
              action.run();
            },
          },
          action.label,
        )
      : null,
  );
  current = el;
  document.body.append(el);
  window.setTimeout(() => el.remove(), ms);
}

/** Reports an error from a backend call in a toast. */
export function reportError(error: unknown): void {
  toast(t("errGeneric", { error: String(error) }));
}
