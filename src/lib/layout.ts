// Default places of the on-screen elements (same as `Layout::default` in
// src-tauri/src/settings.rs): centres, as fractions of the screen.

import type { Layout } from "./types";

export const DEFAULT_LAYOUT: Layout = {
  indicator: { x: 0.88, y: 0.92, size: "M" },
  scrollBar: { x: 0.995, y: 0.5, size: "M" },
  turnBar: { x: 0.5, y: 0.99, size: "M" },
  cameraPreview: { x: 0.1, y: 0.12, size: "M" },
};
