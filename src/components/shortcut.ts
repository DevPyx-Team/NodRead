// Key caps, and a button that records a new key combination when clicked.

import { h, replace } from "../lib/dom";
import { t } from "../lib/i18n";
import { comboFromEvent, keyCaps, keyText } from "../lib/keys";

export function caps(combo: string): HTMLElement {
  return h(
    "span",
    { class: "keycaps", "aria-hidden": "true" },
    combo ? keyCaps(combo).map((c) => h("kbd", {}, c)) : h("span", { class: "muted" }, t("noShortcut")),
  );
}

/**
 * A button showing a combination; click it, then press keys to change it.
 * Backspace clears, Escape cancels.
 */
export function shortcutField(options: {
  name: string;
  value: string;
  onChange: (combo: string) => void;
  /** Accept a single key without modifier (for keys sent to reading apps). */
  allowPlain?: boolean;
}): HTMLButtonElement {
  let value = options.value;
  let recording = false;
  const button = h("button", { class: "shortcut-field", type: "button" });
  const render = () => {
    button.setAttribute(
      "aria-label",
      recording
        ? t("recording")
        : t("changeShortcut", { name: options.name, keys: value ? keyText(value) : t("noShortcut") }),
    );
    button.classList.toggle("recording", recording);
    replace(button, recording ? h("span", { class: "muted" }, t("recording")) : caps(value));
  };
  const stop = () => {
    recording = false;
    render();
  };
  button.addEventListener("click", () => {
    recording = !recording;
    render();
  });
  button.addEventListener("blur", stop);
  button.addEventListener("keydown", (event) => {
    if (!recording) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return stop();
    if (event.key === "Backspace" && !event.metaKey && !event.ctrlKey && !event.altKey) {
      value = "";
      options.onChange(value);
      return stop();
    }
    const combo = comboFromEvent(event);
    if (!combo) return;
    const hasModifier = combo.includes("+");
    if (!hasModifier && !options.allowPlain && !/^F\d+$/.test(combo)) return;
    value = combo;
    options.onChange(value);
    stop();
  });
  render();
  return button;
}
