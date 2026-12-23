/** Before the samples of the WAV files `insight_sound` writes: 16-bit mono. */
const HEADER = 44;
const RATE = 44_100;

/**
 * Plays one sound or piece of music at a time through Web Audio; asking for
 * another ends the one before.
 */
export class SoundPlayer {
  /** What was asked for last, by the name the caller gave it. */
  current: string | null = null;
  loading = false;
  playing = false;
  duration = 0;
  error: unknown = null;
  private context: AudioContext | null = null;
  private buffer: AudioBuffer | null = null;
  private source: AudioBufferSourceNode | null = null;
  /** The context's time at which it began, or would have. */
  private started = 0;
  private pausedAt = 0;
  /** Bumped on every request, to drop what was loaded for one before. */
  private request = 0;

  /** `onChange` is called when any of the above changes. */
  constructor(private onChange: () => void) {}

  get time(): number {
    if (!this.playing || !this.context) return this.pausedAt;
    return Math.min(this.context.currentTime - this.started, this.duration);
  }

  /** Plays `name` from the start, whose file `load` has the address of. */
  async play(name: string, load: () => Promise<string>) {
    this.stop();
    const request = ++this.request;
    this.current = name;
    this.loading = true;
    this.onChange();
    try {
      // Made on the click, or the webview may hold the sound back.
      this.context ??= new AudioContext();
      const context = this.context;
      void context.resume().catch(() => {});
      const response = await fetch(await load());
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const samples = new Int16Array(await response.arrayBuffer(), HEADER);
      if (request !== this.request) return;
      this.buffer = context.createBuffer(1, Math.max(1, samples.length), RATE);
      this.buffer.copyToChannel(
        Float32Array.from(samples, (s) => s / 32768),
        0,
      );
      this.duration = samples.length / RATE;
      this.loading = false;
      this.start(0);
    } catch (err) {
      if (request !== this.request) return;
      this.stop();
      this.error = err;
    }
    this.onChange();
  }

  /** Goes on where it was paused, or pauses. */
  toggle() {
    if (this.playing) {
      this.pausedAt = this.time;
      this.silence();
    } else if (this.buffer) {
      this.start(this.pausedAt);
    }
    this.onChange();
  }

  seek(time: number) {
    time = Math.max(0, Math.min(time, this.duration));
    if (this.playing) this.start(time);
    else this.pausedAt = time;
    this.onChange();
  }

  /** Ends it and forgets it. */
  stop() {
    this.request++;
    this.silence();
    this.current = null;
    this.buffer = null;
    this.loading = false;
    this.pausedAt = 0;
    this.duration = 0;
    this.error = null;
    this.onChange();
  }

  /** Lets go of the sound card; playing takes it again. */
  destroy() {
    this.stop();
    void this.context?.close().catch(() => {});
    this.context = null;
  }

  private start(from: number) {
    this.silence();
    const context = this.context!;
    const source = context.createBufferSource();
    source.buffer = this.buffer;
    source.connect(context.destination);
    source.onended = () => {
      if (this.source !== source) return;
      // Back at the start, to play again.
      this.source = null;
      this.playing = false;
      this.pausedAt = 0;
      this.onChange();
    };
    source.start(0, from);
    this.source = source;
    this.started = context.currentTime - from;
    this.playing = true;
  }

  private silence() {
    const source = this.source;
    // First, so its end isn't taken for that of the piece.
    this.source = null;
    this.playing = false;
    source?.stop();
  }
}
