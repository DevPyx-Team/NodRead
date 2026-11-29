// Icons, drawn on a 24-unit grid with a 2-unit stroke.

const icon = (paths: string, extra = "") =>
  `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" ${extra}>${paths}</svg>`;

export const icons = {
  home: icon('<path d="M4 11l8-6 8 6v9h-5v-5h-6v5H4z"/>'),
  down: icon('<path d="M12 5v14M6 13l6 6 6-6"/>'),
  right: icon('<path d="M5 12h14M13 6l6 6-6 6"/>'),
  left: icon('<path d="M19 12H5M11 6l-6 6 6 6"/>'),
  apps: icon('<path d="M4 5h16v11H4zM9 20h6"/>'),
  display: icon('<path d="M4 4h7v7H4zM13 13h7v7h-7z"/>'),
  calibration: icon('<path d="M12 3v3M12 18v3M3 12h3M18 12h3M12 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6"/>'),
  keyboard: icon('<path d="M3 7h18v10H3zM7 11h1M11 11h2M16 11h1M8 14h8"/>'),
  lock: icon('<path d="M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3"/>'),
  info: icon('<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.5v.5"/>'),
  sun: icon(
    '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  ),
  moon: icon('<path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z"/>'),
  check: icon('<path d="M5 12l4 4 10-10"/>'),
  chevronDown: icon('<path d="M6 9l6 6 6-6"/>'),
  chevronUp: icon('<path d="M6 15l6-6 6 6"/>'),
  close: icon('<path d="M6 6l12 12M18 6L6 18"/>'),
  cursor: icon('<path d="M5 3l14 7-6 2-2 6z"/>'),
  logo: `<svg class="logo" viewBox="0 0 32 32" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 9V6h3M22 6h3v3M7 15v3h3M25 15v3h-3"/><circle cx="16" cy="11.5" r="4.6"/><path d="M4 23.5c4-1.8 8-1.8 12 .4c4-2.2 8-2.2 12-.4v4.6c-4-1.8-8-1.8-12 .4c-4-2.2-8-2.2-12-.4z"/><path d="M16 23.9v4.6"/></svg>`,
  /** Calibration step pictograms: head straight, lowered, turned right. */
  headStraight: icon('<circle cx="12" cy="9" r="5"/><path d="M5 21c1.5-4 4-5.5 7-5.5s5.5 1.5 7 5.5"/>'),
  headDown: icon('<circle cx="12" cy="9" r="5"/><path d="M9 10.5h6M5 21c1.5-4 4-5.5 7-5.5s5.5 1.5 7 5.5"/>'),
  headRight: icon('<circle cx="12" cy="9" r="5"/><path d="M14.5 7.5v3M5 21c1.5-4 4-5.5 7-5.5s5.5 1.5 7 5.5"/>'),
};
