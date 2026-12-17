import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { playPadSound, resetPadSounds, SAME_SOUND_GAP, setPadSoundLevel } from "./sounds";

/** An `AudioContext` that keeps the notes started and each note's loudest gain. */
function fakeAudio() {
  const notes: string[] = [];
  const peaks: number[] = [];
  const param = (onValue: (v: number) => void = () => {}) => ({
    setValueAtTime: vi.fn(onValue),
    linearRampToValueAtTime: vi.fn(onValue),
  });
  class FakeContext {
    state = "running";
    currentTime = 0;
    destination = {};
    resume = () => Promise.resolve();
    createOscillator() {
      const osc = {
        type: "",
        frequency: param(),
        connect: (g: unknown) => g,
        start: () => notes.push(osc.type),
        stop: () => {},
      };
      return osc;
    }
    createGain() {
      const i = peaks.push(0) - 1;
      const gain = param((v) => (peaks[i] = Math.max(peaks[i], v)));
      return { gain, connect: (d: unknown) => d };
    }
  }
  vi.stubGlobal("AudioContext", FakeContext);
  return { notes, peaks };
}

beforeEach(() => resetPadSounds());
afterEach(() => vi.unstubAllGlobals());

describe("playPadSound", () => {
  it("plays each sound's notes", () => {
    const audio = fakeAudio();
    playPadSound("move", 0);
    expect(audio.notes).toHaveLength(1);
    playPadSound("activate", 0);
    expect(audio.notes).toHaveLength(3);
    expect(audio.notes).toEqual(["triangle", "triangle", "triangle"]);
  });

  it("stays silent when switched off", () => {
    const audio = fakeAudio();
    setPadSoundLevel("off");
    playPadSound("move", 0);
    playPadSound("bump", 1000);
    expect(audio.notes).toHaveLength(0);
  });

  it("is louder the higher the level", () => {
    const peaks = (["quiet", "medium", "loud"] as const).map((level) => {
      resetPadSounds();
      const audio = fakeAudio();
      setPadSoundLevel(level);
      playPadSound("bump", 0);
      return audio.peaks[0];
    });
    expect(peaks[0]).toBeGreaterThan(0);
    expect(peaks[1]).toBeGreaterThan(peaks[0]);
    expect(peaks[2]).toBeGreaterThan(peaks[1]);
  });

  it("doesn't rattle on a held direction", () => {
    const audio = fakeAudio();
    // Auto-repeat every 80 ms (pad.ts).
    for (let t = 0; t < 800; t += 80) playPadSound("move", t);
    expect(audio.notes.length).toBeLessThanOrEqual(Math.ceil(800 / SAME_SOUND_GAP));
    expect(audio.notes.length).toBeGreaterThan(1);
    // Another sound isn't held back.
    const before = audio.notes.length;
    playPadSound("bump", 720);
    expect(audio.notes).toHaveLength(before + 1);
  });

  it("plays a level not stored yet, for the settings' sample", () => {
    const audio = fakeAudio();
    setPadSoundLevel("off");
    playPadSound("activate", 0, "loud");
    expect(audio.notes).toHaveLength(2);
  });

  it("does without sound where there's no Web Audio", () => {
    vi.stubGlobal("AudioContext", undefined);
    expect(() => playPadSound("move", 0)).not.toThrow();
  });
});
