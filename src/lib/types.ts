// Mirrors of the Rust types exchanged with src-tauri (serde, camelCase).
// Keep in sync with src-tauri/src/{settings,state,platform,tracking}.rs and
// crates/nodread-core/src/gestures.

export type PageAction = "next" | "previous";
export type Sensitivity = "gentle" | "normal" | "responsive" | "custom";
export type Amplitude = "small" | "medium" | "large" | "custom";
export type Theme = "system" | "light" | "dark";
export type TextSize = "normal" | "large" | "extraLarge";
export type ElementSize = "S" | "M" | "L";
export type Permission = "granted" | "denied" | "unknown" | "notNeeded";
export type CameraState = "off" | "starting" | "running" | "locked" | "error";

export interface GestureSettings {
  scrollEnabled: boolean;
  startDeg: number;
  fullSpeedDeg: number;
  speedPxS: number;
  dwellMs: number;
  scrollUp: boolean;
  invert: boolean;
  turnDeg: number;
  holdMs: number;
  nextEnabled: boolean;
  previousEnabled: boolean;
  autoNext: boolean;
  endHoldMs: number;
  tiltRecenter: boolean;
  tiltDeg: number;
  tiltHoldMs: number;
}

export interface Calibration {
  pitch0: number;
  yaw0: number;
  roll0: number;
  pitchSign: number;
  yawSign: number;
  pitchAmplitude: number;
  yawAmplitude: number;
}

export interface Placement {
  x: number;
  y: number;
  size: ElementSize;
}

export interface Layout {
  indicator: Placement;
  scrollBar: Placement;
  turnBar: Placement;
  cameraPreview: Placement;
}

/** An overlay element on screen, in window coordinates (CSS pixels). */
export interface HitArea {
  key: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Interface language; "system" follows the system language. */
export type Language = "system" | "fr" | "en";

/** What closing the settings window does. */
export type CloseAction = "background" | "quit" | "ask";

export interface DisplaySettings {
  theme: Theme;
  language: Language;
  indicator: boolean;
  scrollBar: boolean;
  turnBar: boolean;
  cameraPreview: boolean;
  textSize: TextSize;
  highContrast: boolean;
  reduceMotion: boolean;
  sounds: boolean;
  layout: Layout;
  /** Every element hidden at once (shortcut). */
  elementsHidden: boolean;
  /** Elements removed with × on screen (layout keys): the shortcut brings them back. */
  dismissed: string[];
}

export interface Shortcuts {
  global: boolean;
  toggle: string;
  recenter: string;
  pick: string;
  hideElements: string;
  recalibrate: string;
  settings: string;
}

export type ShortcutAction = "toggle" | "recenter" | "pick" | "hideElements" | "recalibrate" | "settings" | "quit";

export interface ElementDescriptor {
  role: string;
  title: string;
  description: string;
  identifier: string;
  domId: string;
  label: string;
  domClasses: string;
}

export type Binding =
  | { kind: "none" }
  | { kind: "keys"; keys: string }
  | { kind: "button"; element: ElementDescriptor }
  | { kind: "position"; x: number; y: number };

export interface Bindings {
  next: Binding;
  previous: Binding;
}

/** A reading app, or a website (id `site:host`). */
export interface AppProfile {
  id: string;
  name: string;
  enabled: boolean;
  bindings: Bindings;
  /** Tilting the head scrolls (off: only page turns). */
  scroll: boolean;
  sensitivity: Sensitivity | null;
}

export interface Settings {
  enabled: boolean;
  onboardingDone: boolean;
  calibration: Calibration | null;
  gestures: GestureSettings;
  sensitivity: Sensitivity;
  amplitude: Amplitude;
  smoothing: number;
  camera: { index: number; fps: number };
  display: DisplaySettings;
  privacy: { pauseWhenAbsent: boolean; stopOnLock: boolean };
  shortcuts: Shortcuts;
  defaultBindings: Bindings;
  /** Tilting the head scrolls in apps without a profile. */
  defaultScroll: boolean;
  apps: AppProfile[];
  closeAction: CloseAction;
}

export interface AppInfo {
  id: string;
  name: string;
  pid: number;
}

export interface Status {
  camera: CameraState;
  error: "cameraDenied" | "cameraError" | "engineError" | null;
  cameraName: string | null;
  face: boolean;
  away: boolean;
  calibrating: boolean;
  cameraPermission: Permission;
  accessibility: Permission;
  foreground: AppInfo | null;
  foregroundIsSelf: boolean;
  /** Last app other than NodRead in front. */
  readingApp: AppInfo | null;
  /** The site shown when the reading app is a browser. */
  readingSite: string | null;
  /** The profile in effect for the reading app (a site's or the app's id). */
  readingProfile: string | null;
  /** The reading app (or its site) was added in Apps: the overlay shows. */
  readingConfigured: boolean;
  /** Thresholds in effect (presets applied), computed by Rust. */
  thresholds: GestureSettings;
}

export interface AppDetails {
  version: string;
  coreVersion: string;
  platform: "macos" | "windows" | "linux" | string;
  buttonsSupported: boolean;
}

export interface InitialState {
  settings: Settings;
  status: Status;
  app: AppDetails;
}

export type Activity =
  "idle" | "noFace" | "recentering" | { scrolling: { down: boolean } } | { turning: { action: PageAction } };

export interface HoldProgress {
  kind: "next" | "previous" | "autoNext" | "recenter";
  progress: number;
}

export interface GestureEvent {
  relative: { pitch: number; yaw: number; roll: number };
  active: boolean;
  inApp: boolean;
  scrollSpeed: number;
  activity: Activity;
  hold: HoldProgress | null;
  action: PageAction | null;
  neutralShift: { pitch: number; yaw: number; roll: number } | null;
  recentered: boolean;
}

export interface PoseEvent {
  face: boolean;
  pitch: number;
  yaw: number;
  roll: number;
  presence: number;
  fps: number;
  processingMs: number;
  aspect: number;
  /** Face points scaled to 0..1000. */
  points: [number, number][];
  gesture: GestureEvent | null;
}

export type CalibrationStep = "neutral" | "down" | "right";

export type CalibrationError =
  { kind: "noFace"; step: CalibrationStep } | { kind: "tooSmall"; pitch: number; yaw: number };

export type CalibrationPhase =
  | { phase: "prepare"; step: CalibrationStep; remaining: number }
  | { phase: "hold"; step: CalibrationStep; progress: number }
  | { phase: "done"; result: { Ok: Calibration } | { Err: CalibrationError } };

export interface PageActionEvent {
  action: PageAction;
  inApp: boolean;
}

export interface PageTurnResult {
  action: PageAction;
  ok: boolean;
  error: string | null;
}

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface PickerInfo {
  app: AppInfo;
  /** Where the choice is saved: the site shown in a browser, or the app. */
  profileName: string;
  action: PageAction;
  buttonsSupported: boolean;
}

export interface PickerHover {
  frame: Rect | null;
  label: string;
  role: string;
}

export interface CameraInfo {
  index: number;
  name: string;
}
