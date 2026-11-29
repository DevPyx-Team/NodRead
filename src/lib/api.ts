// Typed access to the Rust commands and events (src-tauri/src/commands.rs).

import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppInfo,
  CalibrationPhase,
  CameraInfo,
  HitArea,
  InitialState,
  PageAction,
  PageActionEvent,
  PageTurnResult,
  Permission,
  PickerHover,
  PickerInfo,
  PoseEvent,
  Settings,
  ShortcutAction,
  Status,
} from "./types";

/** A deep partial: any subset of an object, at any depth. */
export type Patch<T> = { [K in keyof T]?: T[K] extends object ? (T[K] extends unknown[] ? T[K] : Patch<T[K]>) : T[K] };

export const inApp = isTauri();

export const api = {
  getState: () => invoke<InitialState>("get_state"),
  updateSettings: (patch: Patch<Settings>) => invoke<Settings>("update_settings", { patch }),
  runShortcut: (action: ShortcutAction) => invoke<void>("run_shortcut", { action }),
  startTracking: () => invoke<void>("start_tracking"),
  startCalibration: () => invoke<void>("start_calibration"),
  cancelCalibration: () => invoke<void>("cancel_calibration"),
  wantFacePoints: (wanted: boolean) => invoke<void>("want_face_points", { wanted }),
  setPageEnd: (atEnd: boolean) => invoke<void>("set_page_end", { atEnd }),
  listCameras: () => invoke<CameraInfo[]>("list_cameras"),
  listRunningApps: () => invoke<AppInfo[]>("list_running_apps"),
  addApp: (id: string, name: string) => invoke<Settings>("add_app", { id, name }),
  startPicker: (appId: string | null, action: PageAction) => invoke<void>("start_picker", { appId, action }),
  pickerCommit: (kind: "button" | "position", action: PageAction, x: number, y: number) =>
    invoke<void>("picker_commit", { kind, action, x, y }),
  pickerCancel: () => invoke<void>("picker_cancel"),
  requestAccessibility: () => invoke<Permission>("request_accessibility"),
  checkPermissions: () => invoke<{ camera: Permission; accessibility: Permission }>("check_permissions"),
  openSystemSettings: (permission: "camera" | "accessibility") => invoke<void>("open_system_settings", { permission }),
  openProjectPage: (page: "source" | "issues" | "ideas") => invoke<void>("open_project_page", { page }),
  showWindow: (name: "main" | "test", page?: string) => invoke<void>("show_window", { name, page }),
  hideWindow: () => invoke<void>("hide_window"),
  /** The menu bar popover's content height (CSS pixels), to fit its window. */
  fitTray: (height: number) => invoke<void>("fit_tray", { height }),
  overlayNeedsMouse: (needed: boolean) => invoke<void>("overlay_needs_mouse", { needed }),
  /** Where the overlay's elements are, so it takes the mouse only over them. */
  overlayHitAreas: (areas: HitArea[]) => invoke<void>("overlay_hit_areas", { areas }),
  /** An overlay element is being dragged: keep the mouse until it is dropped. */
  overlayDragging: (dragging: boolean) => invoke<void>("overlay_dragging", { dragging }),
  resetSettings: () => invoke<Settings>("reset_settings"),
  undoReset: () => invoke<Settings | null>("undo_reset"),
  finishOnboarding: () => invoke<void>("finish_onboarding"),
  uninstall: () => invoke<"done" | "manual" | "notRemoved">("uninstall"),
};

interface Events {
  settings: Settings;
  status: Status;
  pose: PoseEvent;
  calibration: CalibrationPhase;
  "calibration-cancelled": null;
  recentered: null;
  "page-action": PageActionEvent;
  "page-turned": PageTurnResult;
  navigate: string;
  "picker-start": PickerInfo;
  "picker-hover": PickerHover;
  /** The settings window's close button was clicked, and the settings say to ask. */
  "close-asked": null;
  /** The overlay element under the pointer (its layout key), if any. */
  "overlay-hover": string | null;
  "picker-saved": AppInfo;
}

/** Listens to a backend event; resolves to the function that stops listening. */
export function on<K extends keyof Events>(name: K, handler: (payload: Events[K]) => void): Promise<UnlistenFn> {
  if (!inApp) return Promise.resolve(() => undefined);
  return listen<Events[K]>(name, (event) => handler(event.payload));
}
