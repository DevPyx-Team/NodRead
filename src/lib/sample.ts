// Sample state used when a page is opened in a plain browser (outside the
// app), so the interface can be designed and reviewed without a camera.

import type { InitialState, Settings } from "./types";

const settings: Settings = {
  enabled: true,
  onboardingDone: true,
  calibration: {
    pitch0: 14,
    yaw0: 1,
    roll0: -2,
    pitchSign: 1,
    yawSign: 1,
    pitchAmplitude: 15,
    yawAmplitude: 22,
  },
  gestures: {
    scrollEnabled: true,
    startDeg: 7,
    fullSpeedDeg: 15,
    speedPxS: 900,
    dwellMs: 300,
    scrollUp: true,
    invert: false,
    turnDeg: 15,
    holdMs: 800,
    nextEnabled: true,
    previousEnabled: true,
    autoNext: false,
    endHoldMs: 1500,
    tiltRecenter: true,
    tiltDeg: 15,
    tiltHoldMs: 1000,
  },
  sensitivity: "normal",
  amplitude: "medium",
  smoothing: 0.6,
  camera: { index: 0, fps: 15 },
  display: {
    theme: "system",
    language: "system",
    indicator: true,
    scrollBar: true,
    turnBar: true,
    cameraPreview: false,
    textSize: "normal",
    highContrast: false,
    reduceMotion: false,
    sounds: false,
    layout: {
      indicator: { x: 0.88, y: 0.92, size: "M" },
      scrollBar: { x: 0.995, y: 0.5, size: "M" },
      turnBar: { x: 0.5, y: 0.99, size: "M" },
      cameraPreview: { x: 0.1, y: 0.12, size: "M" },
    },
    elementsHidden: false,
    dismissed: [],
  },
  privacy: { pauseWhenAbsent: true, stopOnLock: true },
  closeAction: "background",
  shortcuts: {
    global: true,
    toggle: "Alt+Super+P",
    recenter: "Alt+Super+R",
    pick: "Alt+Super+N",
    hideElements: "Alt+Super+E",
    recalibrate: "Alt+Super+C",
    settings: "Super+Comma",
  },
  defaultScroll: true,
  defaultBindings: {
    next: { kind: "keys", keys: "ArrowRight" },
    previous: { kind: "keys", keys: "ArrowLeft" },
  },
  apps: [
    {
      id: "com.apple.Preview",
      name: "Aperçu",
      enabled: true,
      bindings: {
        next: { kind: "keys", keys: "ArrowRight" },
        previous: { kind: "keys", keys: "ArrowLeft" },
      },
      scroll: true,
      sensitivity: null,
    },
    {
      id: "site:mangadex.org",
      name: "mangadex.org",
      enabled: true,
      bindings: {
        next: {
          kind: "button",
          element: {
            role: "AXLink",
            title: "",
            description: "",
            identifier: "",
            domId: "next",
            label: "Chapitre suivant",
            domClasses: "btn next",
          },
        },
        previous: { kind: "keys", keys: "ArrowLeft" },
      },
      scroll: true,
      sensitivity: null,
    },
  ],
};

export function sampleState(): InitialState {
  // Preview options: ?theme=light|dark.
  const params = new URLSearchParams(location.search);
  const theme = params.get("theme");
  if (theme === "light" || theme === "dark") settings.display.theme = theme;
  return {
    settings,
    status: {
      camera: "running",
      error: null,
      cameraName: "Caméra FaceTime HD · 640x480 @ 30 fps",
      face: true,
      away: false,
      calibrating: false,
      cameraPermission: "granted",
      accessibility: "granted",
      foreground: { id: "com.apple.Preview", name: "Aperçu", pid: 1 },
      foregroundIsSelf: false,
      readingApp: { id: "com.apple.Preview", name: "Aperçu", pid: 1 },
      readingSite: null,
      readingProfile: "com.apple.Preview",
      readingConfigured: true,
      thresholds: settings.gestures,
    },
    app: { version: "1.0.0", coreVersion: "1.0.0", platform: "macos", buttonsSupported: true },
  };
}
