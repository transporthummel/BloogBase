import { beforeEach, expect, test, vi } from "vitest";
import { SoundPlayer } from "./player";

class FakeSource {
  buffer: unknown = null;
  loop = false;
  loopStart = 0;
  loopEnd = 0;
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

test("music goes on from its start, over its last notes", async () => {
  const file = new Int16Array(22 + 88_200);
  file[22] = 8192;
  file[22 + 88_200 - 11_025] = 16384;
  vi.mocked(fetch).mockResolvedValue({
    ok: true,
    arrayBuffer: () => Promise.resolve(file.buffer),
  } as Response);
  const player = new SoundPlayer(() => {});
  await player.play("music 1", load, true);
  // The last quarter of a second is what rings out.
  expect(player.duration).toBe(1.75);
  expect(sources[0]).toMatchObject({ loop: true, loopStart: 0.25, loopEnd: 2 });
  const wave = copied.mock.calls[0][0] as Float32Array;
  expect([wave[0], wave[88_200 - 11_025]]).toEqual([0.25, 0.75]);
  now += 1.75 * 3 + 0.5;
  expect(player).toMatchObject({ playing: true, time: 0.5 });
  player.toggle();
  expect(player).toMatchObject({ playing: false, time: 0.5 });
  // A sound after it plays once.
  await player.play("adlib 2", load);
  expect(sources[1].loop).toBe(false);
  expect(player.duration).toBe(2);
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
