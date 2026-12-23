import { beforeEach, expect, test, vi } from "vitest";
import { SoundPlayer } from "./player";

class FakeSource {
  buffer: unknown = null;
  onended: (() => void) | null = null;
  from: number | null = null;
  stopped = false;
  connect() {}
  start(_when: number, from: number) {
    this.from = from;
  }
  stop() {
    this.stopped = true;
    this.onended?.();
  }
}

let sources: FakeSource[];
let now: number;
const copied = vi.fn();

beforeEach(() => {
  sources = [];
  now = 100;
  copied.mockClear();
  vi.stubGlobal(
    "AudioContext",
    class {
      destination = {};
      get currentTime() {
        return now;
      }
      resume = () => Promise.resolve();
      close = () => Promise.resolve();
      createBuffer = () => ({ copyToChannel: copied });
      createBufferSource() {
        const source = new FakeSource();
        sources.push(source);
        return source;
      }
    },
  );
  // Two seconds: a header of 44 bytes, then samples.
  const file = new Int16Array(22 + 88_200);
  file[22] = -32768;
  vi.stubGlobal(
    "fetch",
    vi.fn(() => Promise.resolve({ ok: true, arrayBuffer: () => Promise.resolve(file.buffer) })),
  );
});

const load = () => Promise.resolve("asset://sound.wav");

test("plays, pauses, goes on and jumps", async () => {
  const player = new SoundPlayer(() => {});
  await player.play("music 1", load);
  expect(player).toMatchObject({ current: "music 1", playing: true, loading: false, duration: 2 });
  // The header isn't played.
  expect(copied.mock.calls[0][0][0]).toBe(-1);
  now += 0.5;
  player.toggle();
  expect(player.playing).toBe(false);
  expect(player.time).toBe(0.5);
  now += 10;
  player.toggle();
  expect(sources[1].from).toBe(0.5);
  player.seek(1.5);
  expect(sources[2].from).toBe(1.5);
  expect(player.time).toBe(1.5);
  // At its end it's ready to start over.
  sources[2].onended!();
  expect(player).toMatchObject({ current: "music 1", playing: false, time: 0 });
});

test("another sound ends the one before, also while that is loading", async () => {
  const player = new SoundPlayer(() => {});
  let first!: (url: string) => void;
  const slow = player.play("music 1", () => new Promise((resolve) => (first = resolve)));
  await player.play("adlib 2", load);
  first("asset://late.wav");
  await slow;
  expect(sources).toHaveLength(1);
  expect(player.current).toBe("adlib 2");
  await player.play("adlib 3", load);
  expect(sources[0].stopped).toBe(true);
  expect(player).toMatchObject({ current: "adlib 3", playing: true });
  player.destroy();
  expect(sources[1].stopped).toBe(true);
});

test("says what went wrong", async () => {
  const player = new SoundPlayer(() => {});
  const error = new Error("gone");
  await player.play("music 1", () => Promise.reject(error));
  expect(player).toMatchObject({ error, loading: false, playing: false, current: null });
  await player.play("music 1", load);
  expect(player.error).toBeNull();
});
