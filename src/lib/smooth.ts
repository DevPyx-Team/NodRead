// Display smoothing. The angles from Rust are already filtered for the
// gestures; what is shown on screen is smoothed once more so numbers stay
// readable, without hiding real movements:
// - bars follow quickly (about 80 ms) so they still feel live;
// - numbers are smoothed a little more (150 ms), rounded to whole degrees and
//   only change when the value has really moved (hysteresis), so they do not
//   flicker between two values; a real movement still shows within 0.5 s.

/** Exponential smoothing with a time constant, frame-rate independent. */
export class Smoothed {
  private value: number | null = null;
  private last = 0;
  private readonly tau: number;

  /** `tau`: time constant in seconds. */
  constructor(tau: number) {
    this.tau = tau;
  }

  update(target: number, now = performance.now()): number {
    if (this.value === null || !Number.isFinite(this.value)) {
      this.value = target;
    } else {
      const dt = Math.min(0.5, (now - this.last) / 1000);
      const k = 1 - Math.exp(-dt / this.tau);
      this.value += (target - this.value) * k;
    }
    this.last = now;
    return this.value;
  }

  reset(): void {
    this.value = null;
  }
}

/** A whole number that changes only when the value moves by more than `band`. */
export class StableInteger {
  private shown: number | null = null;
  private readonly band: number;

  constructor(band = 0.7) {
    this.band = band;
  }

  update(value: number): number {
    if (this.shown === null || Math.abs(value - this.shown) > this.band) {
      this.shown = Math.round(value);
    }
    return this.shown;
  }

  reset(): void {
    this.shown = null;
  }
}

/** Smoothed bar value plus a readable whole number, for one angle. */
export class AngleDisplay {
  private readonly bar = new Smoothed(0.08);
  private readonly number = new Smoothed(0.15);
  private readonly integer = new StableInteger();

  update(value: number, now = performance.now()): { bar: number; label: number } {
    return { bar: this.bar.update(value, now), label: this.integer.update(this.number.update(value, now)) };
  }

  reset(): void {
    this.bar.reset();
    this.number.reset();
    this.integer.reset();
  }
}
