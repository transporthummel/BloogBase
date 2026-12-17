import type { PadSounds } from "../bindings";

/**
 * Short bleeps for moving through the app with a controller, in the manner
 * of a PC speaker (plans/controller-sounds.md). Made here with Web Audio,
 * no files: a square or triangle wave with a short envelope.
 */

export type PadSound = "move" | "bump" | "activate" | "back" | "tab" | "key" | "start";

type Note = {
  /** Hz at the start, and where it slides to by the end, if anywhere. */
  from: number;
  to?: number;
  /** Seconds after the sound starts. */
  at: number;
  length: number;
  wave: OscillatorType;
  /** Of the chosen volume. */
  gain: number;
};

// Triangle waves in the middle range: a square wave and high notes were
// shrill and pushy (owner, 2026-12-17).
const SOUNDS: Record<PadSound, Note[]> = {
  move: [{ from: 520, at: 0, length: 0.04, wave: "triangle", gain: 0.5 }],
  bump: [{ from: 160, to: 120, at: 0, length: 0.06, wave: "triangle", gain: 0.9 }],
  activate: [
    { from: 440, at: 0, length: 0.045, wave: "triangle", gain: 0.7 },
    { from: 660, at: 0.05, length: 0.06, wave: "triangle", gain: 0.7 },
  ],
  back: [
    { from: 660, at: 0, length: 0.045, wave: "triangle", gain: 0.7 },
    { from: 440, at: 0.05, length: 0.06, wave: "triangle", gain: 0.7 },
  ],
  tab: [{ from: 400, to: 600, at: 0, length: 0.06, wave: "triangle", gain: 0.6 }],
  key: [{ from: 740, at: 0, length: 0.025, wave: "triangle", gain: 0.35 }],
  // A game starts: a rising arpeggio, G C E G, the last one held.
  start: [
    { from: 392, at: 0, length: 0.07, wave: "triangle", gain: 0.8 },
    { from: 523, at: 0.075, length: 0.07, wave: "triangle", gain: 0.8 },
    { from: 659, at: 0.15, length: 0.07, wave: "triangle", gain: 0.8 },
    { from: 784, at: 0.225, length: 0.22, wave: "triangle", gain: 0.8 },
  ],
};

export const padSoundsKey = ["padSounds"] as const;

/** The volume of each level, kept low: these play on every press. */
const VOLUME: Record<PadSounds, number> = { off: 0, quiet: 0.04, medium: 0.09, loud: 0.18 };

/** The same sound no more often than this, so a held direction doesn't rattle. */
export const SAME_SOUND_GAP = 120;

let level: PadSounds = "medium";
let context: AudioContext | null = null;
const lastPlayed = new Map<PadSound, number>();

/** The level chosen in the settings (`usePad` keeps it current). */
export function setPadSoundLevel(l: PadSounds) {
  level = l;
}

function audio(): AudioContext | null {
  if (!context) {
    if (typeof AudioContext !== "function") return null;
    try {
      context = new AudioContext();
    } catch {
      return null;
    }
  }
  // Made before any click, it starts suspended.
  if (context.state === "suspended") void context.resume().catch(() => {});
  return context;
}

/**
 * Plays `kind` at the chosen level, unless it's off or the same sound
 * played just now. `as` for a level not stored yet (the settings' preview).
 */
export function playPadSound(kind: PadSound, now = performance.now(), as: PadSounds = level) {
  const volume = VOLUME[as];
  if (!volume) return;
  const last = lastPlayed.get(kind);
  if (last !== undefined && now - last >= 0 && now - last < SAME_SOUND_GAP) return;
  lastPlayed.set(kind, now);
  const ctx = audio();
  if (!ctx) return;
  const start = ctx.currentTime;
  for (const note of SOUNDS[kind]) {
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    const t0 = start + note.at;
    const t1 = t0 + note.length;
    osc.type = note.wave;
    osc.frequency.setValueAtTime(note.from, t0);
    if (note.to) osc.frequency.linearRampToValueAtTime(note.to, t1);
    // Up in a few milliseconds (or it clicks), then fading out over the
    // whole note: a pluck, softer than a held tone.
    gain.gain.setValueAtTime(0, t0);
    gain.gain.linearRampToValueAtTime(volume * note.gain, t0 + 0.005);
    gain.gain.linearRampToValueAtTime(0, t1);
    osc.connect(gain).connect(ctx.destination);
    osc.start(t0);
    osc.stop(t1);
  }
}

/** For the tests: a fresh start. */
export function resetPadSounds() {
  level = "medium";
  context = null;
  lastPlayed.clear();
}
