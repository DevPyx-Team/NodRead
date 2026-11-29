// Key combinations, in the text format shared with Rust (src-tauri/src/keys.rs):
// modifiers then a key, joined by "+" — "Alt+Super+P", "ArrowRight".

const MAC = navigator.platform.toLowerCase().includes("mac") || navigator.userAgent.includes("Mac");

const MODIFIER_ORDER = ["Control", "Alt", "Shift", "Super"] as const;

const MAC_SYMBOLS: Record<string, string> = {
  Control: "⌃",
  Alt: "⌥",
  Shift: "⇧",
  Super: "⌘",
};

const OTHER_NAMES: Record<string, string> = {
  Control: "Ctrl",
  Alt: "Alt",
  Shift: "Maj",
  Super: "Win",
};

const KEY_SYMBOLS: Record<string, string> = {
  ArrowRight: "→",
  ArrowLeft: "←",
  ArrowUp: "↑",
  ArrowDown: "↓",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Minus: "-",
  Equal: "=",
  Semicolon: ";",
  Quote: "'",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Backquote: "`",
  Space: "␣",
  Enter: "↵",
  Escape: "Esc",
  Backspace: "⌫",
  Delete: "⌦",
  PageDown: "Page ↓",
  PageUp: "Page ↑",
  Tab: "⇥",
};

/** Each part of a combination as shown on key caps (e.g. ["⌥", "⌘", "P"]). */
export function keyCaps(combo: string): string[] {
  const parts = combo.split("+").filter(Boolean);
  return parts.map((part) => {
    if (part in MAC_SYMBOLS) return MAC ? MAC_SYMBOLS[part] : OTHER_NAMES[part];
    return KEY_SYMBOLS[part] ?? part;
  });
}

/** Spoken/written form for screen readers and summaries ("Option Commande P"). */
export function keyText(combo: string): string {
  return keyCaps(combo).join(MAC ? "" : "+");
}

/** Converts a keyboard event into the shared format, or null for a lone modifier. */
export function comboFromEvent(event: KeyboardEvent): string | null {
  const key = keyFromCode(event.code);
  if (!key) return null;
  const modifiers: string[] = [];
  if (event.ctrlKey) modifiers.push("Control");
  if (event.altKey) modifiers.push("Alt");
  if (event.shiftKey) modifiers.push("Shift");
  if (event.metaKey) modifiers.push("Super");
  modifiers.sort((a, b) => MODIFIER_ORDER.indexOf(a as never) - MODIFIER_ORDER.indexOf(b as never));
  return [...modifiers, key].join("+");
}

function keyFromCode(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-2])$/.test(code)) return code;
  const named = [
    "ArrowRight",
    "ArrowLeft",
    "ArrowUp",
    "ArrowDown",
    "PageDown",
    "PageUp",
    "Home",
    "End",
    "Space",
    "Enter",
    "Tab",
    "Escape",
    "Backspace",
    "Delete",
    "Comma",
    "Period",
    "Slash",
    "Minus",
    "Equal",
    "Semicolon",
    "Quote",
    "BracketLeft",
    "BracketRight",
    "Backslash",
    "Backquote",
  ];
  return named.includes(code) ? code : null;
}

/** Whether a keyboard event matches a combination. */
export function matches(event: KeyboardEvent, combo: string): boolean {
  return combo !== "" && comboFromEvent(event) === combo;
}
