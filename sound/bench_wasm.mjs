// node sound/bench_wasm.mjs events.bin [sound.wasm]
// Plays the worst case written by `bench room.json events.bin` through the browser build.
import fs from 'node:fs';

const here = new URL('.', import.meta.url);
const module = new WebAssembly.Module(fs.readFileSync(process.argv[3] ?? new URL('../web/public/assets/audio/sound.wasm', here)));
const raw = fs.readFileSync(process.argv[2]);
const rows = Array.from({ length: raw.length / 72 }, (_, i) => ({
  t: raw.readDoubleLE(i * 72),
  v: Array.from({ length: 16 }, (_, k) => raw.readFloatLE(i * 72 + 8 + 4 * k)),
})).sort((a, b) => a.t - b.t);

for (const speed of [1, 0.01]) {
  const w = new WebAssembly.Instance(module, {}).exports;
  const h = w.sound_new(1, 48000);
  const room = fs.readFileSync(new URL('../spec/room.json', here));
  const text = w.sound_text(h, room.length);
  new Uint8Array(w.memory.buffer, text, room.length).set(room);
  if (w.sound_set_room(h)) throw new Error('room refused');
  w.sound_set_time_scale(h, speed);
  for (let i = 0; i < 400; i++) w.sound_render(h, 128);
  const blocks = (6 * 48000) / 128;
  const poll = 6;
  let next = 0;
  let voices = 0;
  let peak = 0;
  const start = process.cpuUsage();
  for (let i = 0; i < blocks; i++) {
    const a = i * 0.002;
    w.sound_set_listener(h, -1 + Math.sin(a), 1.8, 1.5 + 0.8 * Math.cos(a), Math.cos(a), -0.4, Math.sin(a), 0, 1, 0);
    if (i % poll === 0) {
      const t0 = (i * 128 * speed) / 48000;
      const t1 = t0 + (poll * 128 * speed) / 48000;
      const due = [];
      while (next < rows.length && rows[next].t < t1) due.push(rows[next++]);
      const events = new Float32Array(due.flatMap(({ t, v }) => [v[0], t - t0, ...v.slice(2)]));
      const at = w.sound_events(h, due.length);
      new Float32Array(w.memory.buffer, at, events.length).set(events);
      w.sound_push(h, due.length, t0, t1);
    }
    w.sound_render(h, 128);
    voices = Math.max(voices, w.sound_voices(h));
    const left = new Float32Array(w.memory.buffer, w.sound_left(h), 128);
    for (const x of left) peak = Math.max(peak, Math.abs(x));
  }
  const used = process.cpuUsage(start);
  console.log(`wasm at speed ${speed}: ${next} events, up to ${voices} voices, ${w.sound_dropped(h)} dropped, peak ${peak.toFixed(2)}, ${(((used.user + used.system) / 6e6) * 100).toFixed(1)} % of this core`);
}
