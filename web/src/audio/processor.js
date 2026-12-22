// Runs inside the AudioWorklet, loaded as text by index.ts. Its scope has no fetch and no TextEncoder.

class SoundProcessor extends AudioWorkletProcessor {
  constructor({ processorOptions: { wasm, seed } }) {
    super();
    this.wasm = new WebAssembly.Instance(new WebAssembly.Module(wasm), {}).exports;
    this.engine = this.wasm.sound_new(seed, sampleRate);
    this.busy = 0;
    this.frames = 0;
    this.port.onmessage = ({ data }) => this.receive(data);
  }

  receive({ call, args = [], text, events }) {
    const { wasm, engine } = this;
    // Asking for room can move the memory, so the buffer is looked up after it.
    if (text) {
      const at = wasm.sound_text(engine, text.length);
      new Uint8Array(wasm.memory.buffer, at, text.length).set(text);
    }
    if (events) {
      const at = wasm.sound_events(engine, events.length / 16);
      new Float32Array(wasm.memory.buffer, at, events.length).set(events);
    }
    const failed = wasm[`sound_${call}`](engine, ...args);
    if (failed) this.port.postMessage({ error: `sound_${call}(${args.join(', ')}) was refused` });
  }

  process(_, [out]) {
    const n = out[0].length;
    const from = Date.now();
    this.wasm.sound_render(this.engine, n);
    this.busy += Date.now() - from;
    // Memory may have grown during the render, which detaches every older view.
    if (this.memory !== this.wasm.memory.buffer) {
      this.memory = this.wasm.memory.buffer;
      this.left = new Float32Array(this.memory, this.wasm.sound_left(this.engine), 4096);
      this.right = new Float32Array(this.memory, this.wasm.sound_right(this.engine), 4096);
    }
    out[0].set(this.left.subarray(0, n));
    if (out[1]) out[1].set(this.right.subarray(0, n));

    this.frames += n;
    if (this.frames >= sampleRate / 2) {
      this.port.postMessage({
        load: (this.busy / 1000) * (sampleRate / this.frames),
        voices: this.wasm.sound_voices(this.engine),
        dropped: this.wasm.sound_dropped(this.engine),
      });
      this.frames = this.busy = 0;
    }
    return true;
  }
}

registerProcessor('sound', SoundProcessor);
