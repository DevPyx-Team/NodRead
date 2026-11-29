// The settings and status of the app, kept in sync with Rust. Every window
// loads them once, then follows the `settings` and `status` events.

import { api, inApp, on, type Patch } from "./api";
import { rememberLanguage } from "./i18n";
import { applyAppearance } from "./theme";
import type { AppDetails, Settings, Status } from "./types";

type Listener = () => void;

class Store {
  settings!: Settings;
  status!: Status;
  app!: AppDetails;
  private listeners = new Set<Listener>();

  async init(): Promise<void> {
    if (!inApp) {
      // Opened in a plain browser (design work): sample data.
      const sample = await import("./sample");
      Object.assign(this, sample.sampleState());
    } else {
      const state = await api.getState();
      this.settings = state.settings;
      this.status = state.status;
      this.app = state.app;
      await on("settings", (s) => this.set({ settings: s }));
      await on("status", (s) => this.set({ status: s }));
    }
    applyAppearance(this.settings.display);
    this.followLanguage();
  }

  /** Every window shows the language chosen in the settings. */
  private followLanguage(): void {
    if (rememberLanguage(this.settings.display.language)) location.reload();
  }

  private set(change: Partial<Pick<Store, "settings" | "status">>): void {
    Object.assign(this, change);
    if (change.settings) {
      applyAppearance(change.settings.display);
      this.followLanguage();
    }
    for (const listener of this.listeners) listener();
  }

  /** Calls `listener` after every change; returns the unsubscribe function. */
  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  /** Merges fresh values into the status (e.g. permissions checked on demand). */
  mergeStatus(change: Partial<Status>): void {
    this.set({ status: { ...this.status, ...change } });
  }

  /** Saves a partial change. The new settings come back through the event. */
  async update(patch: Patch<Settings>): Promise<void> {
    if (!inApp) {
      this.set({ settings: deepMerge(this.settings, patch) });
      return;
    }
    const settings = await api.updateSettings(patch);
    this.set({ settings });
  }
}

function deepMerge<T>(target: T, patch: unknown): T {
  if (typeof patch !== "object" || patch === null || Array.isArray(patch)) return patch as T;
  const out = { ...(target as Record<string, unknown>) };
  for (const [key, value] of Object.entries(patch)) {
    out[key] = deepMerge(out[key], value);
  }
  return out as T;
}

export const store = new Store();
