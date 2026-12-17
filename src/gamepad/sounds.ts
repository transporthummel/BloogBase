import type { PadSounds } from "../bindings";

/**
 * Short bleeps for moving through the app with a controller, in the manner
 * of a PC speaker (plans/controller-sounds.md). Made here with Web Audio,
 * no files: a square or triangle wave with a short envelope.
 */

export type PadSound = "move" | "bump" | "activate" | "back" | "tab" | "key";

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

const SOUNDS: Record<PadSound, Note[]> = {
  move: [{ from: 1200, at: 0, length: 0.03, wave: "square", gain: 0.5 }],
  bump: [{ from: 180, to: 140, at: 0, length: 0.06, wave: "triangle", gain: 1 }],
  activate: [
    { from: 660, at: 0, length: 0.04, wave: "square", gain: 0.6 },
    { from: 990, at: 0.045, length: 0.05, wave: "square", gain: 0.6 },
  ],
  back: [
    { from: 880, at: 0, length: 0.04, wave: "square", gain: 0.6 },
    { from: 587, at: 0.045, length: 0.05, wave: "square", gain: 0.6 },
  ],
  tab: [{ from: 700, to: 1400, at: 0, length: 0.05, wave: "square", gain: 0.5 }],
  key: [{ from: 1600, at: 0, length: 0.02, wave: "square", gain: 0.25 }],
};

export const padSoundsKey = ["padSounds"] as const;

/** The volume of each level; square waves are loud, so all of it is low. */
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
    // A few milliseconds up and down, or it clicks.
    gain.gain.setValueAtTime(0, t0);
    gain.gain.linearRampToValueAtTime(volume * note.gain, t0 + 0.003);
    gain.gain.setValueAtTime(volume * note.gain, t1 - 0.008);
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
