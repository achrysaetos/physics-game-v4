// node tests/wasm.mjs sim.wasm steps: same run as examples/hash.rs, in WebAssembly.
import { readFileSync } from 'node:fs'
const root = new URL('../../spec/', import.meta.url).pathname
const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[2]), {})
const s = instance.exports
const put = f => { const b = readFileSync(root + f); const p = s.sim_alloc(b.length); new Uint8Array(s.memory.buffer, p, b.length).set(b); return [p, b.length] }
const h = s.sim_new(...put('materials.json'), ...put('room.json'), 6000)
for (let i = 0; i < 5; i++) s.sim_add_person(h, ...put(`people/p0${i + 1}.json`), 0, -3 + i * 0.9, 0, 0.3, 1)
s.sim_impulse(h, s.sim_person_body(h, 1, 3), -2, 1.3, 0.3, 10, 0, 60)
s.sim_person_tone(h, 3, 0)
const n = +process.argv[3], t = performance.now(), hex = x => x.toString(16).padStart(8, '0')
for (let i = 0; i < n / 100; i++) { s.sim_step(h, 100); if (i % 10 == 9) console.log(`${(i + 1) * 100} ${hex(s.sim_hash(h, 1))}${hex(s.sim_hash(h, 0))}`) }
console.error(((performance.now() - t) / (n / 100)).toFixed(2), 'ms a frame')
