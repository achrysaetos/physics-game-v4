// node sound/same.mjs before.wasm after.wasm [area.json]
// The browser build of the shop alone must play what it played, sample for sample: shots at the front and in the room, steps,
// glass, a walking ear, at full and at a tenth of the speed. With an area, the second build is also run with it open.
import crypto from 'node:crypto';
import fs from 'node:fs';

const here = new URL('.', import.meta.url), room = fs.readFileSync(new URL('../spec/room.json', here));
const mats = Object.fromEntries(JSON.parse(fs.readFileSync(new URL('../spec/materials.json', here))).map((m, i) => [m.id, i]));
const ev = (k, t, a, b, ma, mb, at, n, p) => [k, t, a, b, mats[ma], mats[mb], ...at, ...n, ...p];
const list = (west) => {
  const out = [];
  for (let i = 0; i < 6; i++) out.push(ev(4, 0.2 + 0.5 * i, 1, 0, 'steel', 'steel', [-4 - west, 1.45, 0.1 * i], [i % 2 ? 1 : -1, 0.02, 0.05], [i % 3, 36e6, 0.4e-3, 365 + 200 * (i % 3)]));
  for (let i = 0; i < 700; i++) {
    const t = i / 240, x = -4 - west + 0.003 * i;
    out.push(ev(3, t, 100 + (i % 5), 0, 'brass', 'concrete', [x, 0, 0.6], [0, 1, 0], [0.06, 0.6, 0.0048, 1 / 240]), ev(2, t, 50, 0, 'sole', 'concrete', [x, 0, 0.2], [0, 1, 0], [400, 0.4, 0.01, 1 / 240]));
    if (i % 40 === 0) out.push(ev(1, t, 100 + (i % 5), 0, 'brass', 'concrete', [x, 0, 0.6], [0, 1, 0], [0.02, 2, 0.0061, 0.002]));
  }
  out.push(ev(8, 1.0, 3, 0, 'glass_annealed', 'glass_annealed', [-6.12, 1.4, 0], [1, 0, 0], [2.4, 0, 0, 0]), ev(9, 1.02, 3, 0, 'glass_annealed', 'glass_annealed', [-6.12, 1.4, 0], [1, 0, 0], [2.4, 40, 0, 0]));
  return out.sort((a, b) => a[1] - b[1]);
};

function play(file, speed, area) {
  const w = new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(file)), {}).exports, h = w.sound_new(1, 48000);
  const text = (bytes) => { const at = w.sound_text(h, bytes.length); new Uint8Array(w.memory.buffer, at, bytes.length).set(bytes); };
  text(room);
  if (w.sound_set_room(h)) throw new Error('room refused');
  if (area) { text(fs.readFileSync(area)); if (w.sound_set_area(h, 0)) throw new Error('area refused'); }
  w.sound_set_time_scale(h, speed);
  const rows = list(area ? 4.5 : 0), sum = crypto.createHash('md5'), poll = 6;
  let next = 0, peak = 0;
  const start = process.cpuUsage(), blocks = 1500;
  for (let i = 0; i < blocks; i++) {
    const a = i * 0.002;
    w.sound_set_listener(h, (area ? -9 : -1) + Math.sin(a), 1.7, 1.5 + 0.8 * Math.cos(a), Math.cos(a), -0.4, Math.sin(a), 0, 1, 0);
    if (i % poll === 0) {
      const t0 = (i * 128 * speed) / 48000, t1 = t0 + (poll * 128 * speed) / 48000, due = [];
      while (next < rows.length && rows[next][1] < t1) due.push(rows[next++]);
      const events = new Float32Array(due.flatMap((v) => [v[0], v[1] - t0, ...v.slice(2)]));
      new Float32Array(w.memory.buffer, w.sound_events(h, due.length), events.length).set(events);
      w.sound_push(h, due.length, t0, t1);
    }
    w.sound_render(h, 128);
    for (const at of [w.sound_left(h), w.sound_right(h)]) {
      const x = new Float32Array(w.memory.buffer, at, 128);
      sum.update(new Uint8Array(w.memory.buffer, at, 512).slice());
      for (const v of x) { if (!Number.isFinite(v)) throw new Error('not a number'); peak = Math.max(peak, Math.abs(v)); }
    }
  }
  const used = process.cpuUsage(start);
  return { sum: sum.digest('hex'), peak, core: ((used.user + used.system) / 1e6 / (blocks * 128 / 48000)) * 100, memory: w.memory.buffer.byteLength / 2 ** 20 };
}

const [before, after, area] = process.argv.slice(2);
let bad = 0;
const say = (n, r) => `${n} ${r.sum} peak ${r.peak.toFixed(2)}, ${r.core.toFixed(0)} % of a core, ${r.memory.toFixed(0)} MB`;
for (const speed of [1, 0.1]) {
  const [a, b] = [before, after].map((f) => play(f, speed));
  bad += a.sum !== b.sum;
  console.log(`shop at speed ${speed}: ${a.sum === b.sum ? 'same' : 'DIFFERENT'}\n  ${say('before', a)}\n  ${say('after ', b)}`);
  if (area) console.log(`  ${say('area  ', play(after, speed, area))}`);
}
process.exit(bad ? 1 : 0);
