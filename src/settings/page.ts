// What every settings page provides.

import type { PoseEvent } from "../lib/types";

export interface Page {
  /** Builds the page from the current store state. */
  render(): HTMLElement;
  /** Live data, at the camera rate. Must update in place (no re-render). */
  onPose?(pose: PoseEvent): void;
  /** Whether the page must be rebuilt when the status changes. */
  followsStatus?: boolean;
  /** Whether the page shows the face points (they cost bandwidth). */
  wantsPoints?: boolean;
}
