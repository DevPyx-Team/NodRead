// Human-readable descriptions shared by several windows.

import { t } from "./i18n";
import { keyText } from "./keys";
import type { Binding, GestureEvent, Settings, Status } from "./types";

export function describeBinding(binding: Binding): string {
  switch (binding.kind) {
    case "keys":
      return t("bindingKeys", { keys: keyText(binding.keys) });
    case "button":
      return binding.element.label ? t("bindingButton", { label: binding.element.label }) : t("bindingButtonUnnamed");
    case "position":
      return t("bindingPosition");
    default:
      return t("bindingNone");
  }
}

/**
 * The profile in effect for the reading app (its site's in a browser, as
 * decided by Rust), its bindings, and the name to show.
 */
export function readingProfile(settings: Settings, status: Status) {
  const id = status.readingProfile ?? status.readingApp?.id;
  const profile = id ? settings.apps.find((a) => a.id === id) : undefined;
  return {
    profile,
    bindings: profile?.bindings ?? settings.defaultBindings,
    name: profile?.name ?? status.readingSite ?? status.readingApp?.name ?? null,
  };
}

/** "12° · la page défile ↓" for the up/down gauge. */
export function describePitch(degrees: number, gesture: GestureEvent | null): string {
  if (Number.isNaN(degrees)) return "–";
  const a = gesture?.activity;
  let state = t("stateNeutral");
  if (a && typeof a === "object" && "scrolling" in a) {
    state = a.scrolling.down ? t("stateScrollDown") : t("stateScrollUp");
  }
  return `${degrees}° · ${state}`;
}

/** "1° · neutre" for the left/right gauge. */
export function describeYaw(degrees: number, gesture: GestureEvent | null): string {
  if (Number.isNaN(degrees)) return "–";
  const a = gesture?.activity;
  let state = t("stateNeutral");
  if (a && typeof a === "object" && "turning" in a) {
    state = a.turning.action === "next" ? t("stateNext") : t("statePrevious");
  }
  return `${degrees}° · ${state}`;
}
