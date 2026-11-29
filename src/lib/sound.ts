// A short, quiet sound for page turns and calibration steps, synthesised
// on the fly (no audio file to ship).

let context: AudioContext | null = null;

export function chime(kind: "page" | "step" | "done" = "page"): void {
  try {
    context ??= new AudioContext();
    const ctx = context;
    const now = ctx.currentTime;
    const notes = kind === "done" ? [660, 880] : kind === "step" ? [740] : [520];
    notes.forEach((frequency, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.value = frequency;
      const start = now + i * 0.09;
      gain.gain.setValueAtTime(0, start);
      gain.gain.linearRampToValueAtTime(0.06, start + 0.01);
      gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.18);
      osc.connect(gain).connect(ctx.destination);
      osc.start(start);
      osc.stop(start + 0.2);
    });
  } catch {
    /* audio unavailable: stay silent */
  }
}
