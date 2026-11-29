// Applies the display settings to the document: theme, text size, contrast
// and reduced motion are read by the CSS through attributes on <html>.

import type { DisplaySettings } from "./types";

const TEXT_SIZES = { normal: "15px", large: "17px", extraLarge: "19px" } as const;

export function applyAppearance(display: DisplaySettings): void {
  const root = document.documentElement;
  if (display.theme === "system") delete root.dataset.theme;
  else root.dataset.theme = display.theme;
  root.style.fontSize = TEXT_SIZES[display.textSize] ?? TEXT_SIZES.normal;
  root.toggleAttribute("data-high-contrast", display.highContrast);
  root.toggleAttribute("data-reduce-motion", display.reduceMotion);
}
