// Draws the face points on a canvas, mirrored like a mirror. The camera
// image itself is never shown. The view is framed on the face (not on the
// whole camera image, where the face is small), with the framing smoothed
// so the face does not shake.

import { Smoothed } from "../lib/smooth";

/** Share of the canvas the face's height fills. */
const FILL = 0.8;

export class FacePoints {
  readonly element: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D | null;
  // Framing: face centre and size, in camera pixels (smoothed).
  private readonly cx = new Smoothed(0.25);
  private readonly cy = new Smoothed(0.25);
  private readonly size = new Smoothed(0.4);

  constructor() {
    this.element = document.createElement("canvas");
    this.element.setAttribute("aria-hidden", "true");
    this.ctx = this.element.getContext("2d");
  }

  /** `points` are scaled to 0..1000; `aspect` is the camera width / height. */
  draw(points: [number, number][], aspect: number, color: string): void {
    const ctx = this.ctx;
    if (!ctx) return;
    const ratio = window.devicePixelRatio || 1;
    const w = this.element.clientWidth;
    const h = this.element.clientHeight;
    if (this.element.width !== Math.round(w * ratio) || this.element.height !== Math.round(h * ratio)) {
      this.element.width = Math.round(w * ratio);
      this.element.height = Math.round(h * ratio);
    }
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.clearRect(0, 0, w, h);
    if (points.length === 0) {
      this.cx.reset();
      this.cy.reset();
      this.size.reset();
      return;
    }
    // In camera pixels where the height is 1000: x spans 0..1000 × aspect.
    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    for (const [x, y] of points) {
      const px = x * aspect;
      if (px < minX) minX = px;
      if (px > maxX) maxX = px;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    }
    const cx = this.cx.update((minX + maxX) / 2);
    const cy = this.cy.update((minY + maxY) / 2);
    const size = this.size.update(Math.max(maxY - minY, (maxX - minX) * (h / w), 1));
    const scale = (FILL * h) / size;
    const pointSize = Math.max(1.5, Math.min(3, h / 60));
    ctx.fillStyle = color;
    for (const [x, y] of points) {
      // Mirrored: the face moves like in a mirror.
      const sx = w / 2 - (x * aspect - cx) * scale;
      const sy = h / 2 + (y - cy) * scale;
      ctx.fillRect(sx - pointSize / 2, sy - pointSize / 2, pointSize, pointSize);
    }
  }
}
