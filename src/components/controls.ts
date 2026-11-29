// Form controls with the right ARIA roles: switches (role="switch"),
// segmented controls (radio groups), sliders, and settings rows.

import { h, uid } from "../lib/dom";

/** An accessible on/off switch. */
export function toggle(options: {
  checked: boolean;
  label: string;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  describedBy?: string;
}): HTMLLabelElement {
  const input = h("input", {
    type: "checkbox",
    role: "switch",
    "aria-label": options.label,
    "aria-describedby": options.describedBy,
    disabled: options.disabled,
  });
  input.checked = options.checked;
  input.addEventListener("change", () => options.onChange(input.checked));
  return h("label", { class: "switch" }, input, h("span", { class: "track", "aria-hidden": "true" }));
}

export interface Choice<T extends string> {
  value: T;
  label: string;
}

/** A segmented control: one choice among a few, as a radio group. */
export function segmented<T extends string>(options: {
  label: string;
  choices: Choice<T>[];
  value: T | null;
  onChange: (value: T) => void;
  wide?: boolean;
}): HTMLFieldSetElement {
  const name = uid("seg");
  return h(
    "fieldset",
    { class: options.wide ? "segmented wide" : "segmented" },
    h("legend", { class: "visually-hidden" }, options.label),
    options.choices.map((choice) => {
      const input = h("input", { type: "radio", name, value: choice.value });
      input.checked = choice.value === options.value;
      input.addEventListener("change", () => {
        if (input.checked) options.onChange(choice.value);
      });
      return h("label", {}, input, h("span", {}, choice.label));
    }),
  );
}

/** A slider with its formatted value; `onChange` fires when the user lets go. */
export function slider(options: {
  label: string;
  min: number;
  max: number;
  step: number;
  value: number;
  format: (value: number) => string;
  onChange: (value: number) => void;
  before?: string;
  after?: string;
  showValue?: boolean;
}): HTMLDivElement {
  const id = uid("range");
  const input = h("input", {
    type: "range",
    id,
    min: options.min,
    max: options.max,
    step: options.step,
    "aria-label": options.label,
  });
  input.value = String(options.value);
  const output = h("output", { for: id }, options.format(options.value));
  const sync = () => {
    output.textContent = options.format(Number(input.value));
    input.setAttribute("aria-valuetext", output.textContent);
  };
  sync();
  input.addEventListener("input", sync);
  input.addEventListener("change", () => options.onChange(Number(input.value)));
  return h(
    "div",
    { class: "slider" },
    options.before ? h("span", { class: "muted small" }, options.before) : null,
    input,
    options.after ? h("span", { class: "muted small" }, options.after) : null,
    options.showValue === false ? null : output,
  );
}

/** A settings row: title and optional subtitle, then the control. */
export function row(title: string, control: Node | null, sub?: string, extra?: { id?: string }): HTMLDivElement {
  const subId = sub ? uid("sub") : undefined;
  return h(
    "div",
    { class: "row", id: extra?.id },
    h(
      "div",
      { class: "label" },
      h("span", { class: "title" }, title),
      sub ? h("span", { class: "sub", id: subId }, sub) : null,
    ),
    control ? h("div", { class: "control" }, control) : null,
  );
}

/** A row whose whole purpose is a switch: the title labels the switch. */
export function switchRow(options: {
  title: string;
  sub?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  icon?: Node;
  disabled?: boolean;
}): HTMLDivElement {
  const subId = options.sub ? uid("sub") : undefined;
  return h(
    "div",
    { class: "row" },
    h(
      "div",
      { class: "label with-icon" },
      options.icon ?? null,
      h(
        "div",
        { class: "label" },
        h("span", { class: "title" }, options.title),
        options.sub ? h("span", { class: "sub", id: subId }, options.sub) : null,
      ),
    ),
    h(
      "div",
      { class: "control" },
      toggle({
        checked: options.checked,
        label: options.title,
        onChange: options.onChange,
        describedBy: subId,
        disabled: options.disabled,
      }),
    ),
  );
}

/** A page header: title and introduction. */
export function pageHeader(title: string, intro?: string): HTMLElement {
  return h("header", { class: "page-header" }, h("h1", {}, title), intro ? h("p", { class: "intro" }, intro) : null);
}
