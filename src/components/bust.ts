// The bust on the Home page: it mirrors the head in real time. Pitch moves
// the face up and down, yaw slides the features sideways, roll tilts the
// head.

import { svg } from "../lib/dom";
import { t } from "../lib/i18n";
import { Smoothed } from "../lib/smooth";

const MARKUP = `
<svg class="bust" viewBox="0 0 240 240" role="img">
  <circle cx="120" cy="124" r="108" class="bust-halo"/>
  <g class="bust-body">
    <path d="M50 232C50 196 68 170 98 160C108 157 113 154 120 154C127 154 132 157 142 160C172 170 190 196 190 232Z" class="bust-skin"/>
  </g>
  <g class="bust-head">
    <ellipse cx="77" cy="100" rx="6" ry="11" class="bust-skin"/>
    <ellipse cx="163" cy="100" rx="6" ry="11" class="bust-skin"/>
    <path d="M78 92c0-27 18-44 42-44s42 17 42 44c0 30-14 58-42 58s-42-28-42-58z" class="bust-skin"/>
    <path d="M81 82C79 66 82 52 92 45C102 39 114 38 124 38C136 38 148 40 155 47C162 55 162 68 160 82C156 72 148 65 138 62C128 59 112 59 102 62C92 65 85 72 81 82Z" class="bust-hair"/>
    <path d="M80 84C79 90 79 95 81 100L83 99C83 94 83 89 83 84Z M160 84C161 90 161 95 159 100L157 99C157 94 157 89 157 84Z" class="bust-hair"/>
    <path d="M104 55C107 50 111 46 116 44M118 56C121 51 126 47 132 45M132 58C135 53 140 50 146 49" class="bust-hair-strand"/>
    <g class="bust-face">
      <path d="M97 86q8-5 16 0M127 86q8-5 16 0" class="bust-line"/>
      <circle cx="105" cy="98" r="4.5" class="bust-eye"/><circle cx="135" cy="98" r="4.5" class="bust-eye"/>
      <path d="M120 104v12h-5" class="bust-line"/>
      <path d="M109 129q11 7 22 0" class="bust-line"/>
      <g class="bust-points">
        <circle cx="99" cy="94" r="2.6"/><circle cx="111" cy="94" r="2.6"/><circle cx="129" cy="94" r="2.6"/>
        <circle cx="141" cy="94" r="2.6"/><circle cx="120" cy="114" r="2.6"/><circle cx="107" cy="129" r="2.6"/>
        <circle cx="133" cy="129" r="2.6"/><circle cx="120" cy="146" r="2.6"/><circle cx="85" cy="104" r="2.6"/>
        <circle cx="155" cy="104" r="2.6"/>
      </g>
    </g>
  </g>
  <g class="bust-frame">
    <path d="M68 50V38h12M160 38h12v12M68 146v12h12M172 146v12h-12"/>
  </g>
</svg>`;

export class Bust {
  readonly element: SVGElement;
  private readonly head: SVGGElement;
  private readonly face: SVGGElement;
  private readonly body: SVGGElement;
  private readonly frame: SVGGElement;
  private readonly pitch = new Smoothed(0.12);
  private readonly yaw = new Smoothed(0.12);
  private readonly roll = new Smoothed(0.12);

  constructor() {
    this.element = svg(MARKUP);
    this.element.setAttribute("aria-label", t("bustLabel"));
    this.head = this.element.querySelector(".bust-head")!;
    this.face = this.element.querySelector(".bust-face")!;
    this.body = this.element.querySelector(".bust-body")!;
    this.frame = this.element.querySelector(".bust-frame")!;
  }

  /** Relative angles in degrees (positive: down, right), or null without a face. */
  update(pose: { pitch: number; yaw: number; roll: number } | null): void {
    this.element.classList.toggle("lost", pose === null);
    if (pose === null) return;
    const clamp = (v: number, m: number) => Math.max(-m, Math.min(m, v));
    const p = clamp(this.pitch.update(pose.pitch), 30);
    const y = clamp(this.yaw.update(pose.yaw), 40);
    const r = clamp(this.roll.update(pose.roll), 30);
    // The bust is seen as in a mirror: turning right moves it to the right.
    this.head.setAttribute("transform", `rotate(${r} 120 150) translate(${y * 0.15} ${p * 0.4})`);
    this.face.setAttribute("transform", `translate(${y * 0.45} ${p * 0.45})`);
    this.body.setAttribute("transform", `translate(${y * 0.08} 0)`);
    this.frame.setAttribute("transform", `translate(${y * 0.2} ${p * 0.3})`);
  }
}
