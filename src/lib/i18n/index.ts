import en from "./en.json";
import fr from "./fr.json";

/** French is the reference language: every key must exist in fr.json. */
export type MessageKey = keyof typeof fr;
type Messages = Record<MessageKey, string>;

const catalogs: Record<string, Messages> = { fr, en };
const fallback = "fr";

/** Where the chosen language is kept, so every window knows it as soon as it loads. */
const STORAGE_KEY = "nodread.language";

/** The first system language we have a translation for. */
function systemLocale(): string {
  for (const tag of navigator.languages ?? [navigator.language]) {
    const base = tag.toLowerCase().split("-")[0];
    if (base in catalogs) return base;
  }
  return fallback;
}

function storedChoice(): string | null {
  try {
    return localStorage.getItem(STORAGE_KEY);
  } catch {
    return null;
  }
}

/** The language for a setting: "system", or a language code. */
function resolve(choice: string | null): string {
  return choice && choice in catalogs ? choice : systemLocale();
}

/** `?lang=fr|en` in the address forces the language (design previews). */
const forced = new URLSearchParams(location.search).get("lang");

/**
 * The interface language. Texts are built as each window loads, so it is
 * known right away (kept in local storage), before the settings arrive.
 */
export const locale = resolve(forced ?? storedChoice());

/**
 * Remembers the language setting. Returns true when the window must be
 * reloaded to show it: only once it is stored, so the reloaded window
 * starts in the right language (never a reload loop).
 */
export function rememberLanguage(choice: string): boolean {
  if (forced) return false;
  try {
    localStorage.setItem(STORAGE_KEY, choice);
  } catch {
    return false;
  }
  return storedChoice() === choice && resolve(choice) !== locale;
}

/** Translates `key`, replacing `{name}` placeholders with `params.name`. */
export function t(key: MessageKey, params: Record<string, string | number> = {}): string {
  const text = catalogs[locale]?.[key] ?? catalogs[fallback][key];
  return text.replace(/\{(\w+)\}/g, (match, name: string) => (name in params ? String(params[name]) : match));
}

/** Formats a number with the user's locale conventions (decimal comma in French). */
export function formatNumber(value: number, fractionDigits = 1): string {
  return value.toLocaleString(locale, {
    minimumFractionDigits: fractionDigits,
    maximumFractionDigits: fractionDigits,
  });
}

/**
 * Fills every element carrying `data-i18n="key"` (text content) or
 * `data-i18n-label="key"` (accessible name).
 */
export function translateDocument(root: ParentNode = document): void {
  document.documentElement.lang = locale;
  for (const el of root.querySelectorAll<HTMLElement>("[data-i18n]")) {
    el.textContent = t(el.dataset.i18n as MessageKey);
  }
  for (const el of root.querySelectorAll<HTMLElement>("[data-i18n-label]")) {
    el.setAttribute("aria-label", t(el.dataset.i18nLabel as MessageKey));
  }
}
