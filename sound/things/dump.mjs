// node dump.mjs DECODER out file.glb…
// Writes every named mesh node to out/<file>.<node>.bin in node-local metres:
// u32 nv, u32 nf, f32 verts[nv*3], u32 faces[nf*3], u32 material[nf]; the material names go to the .json beside it.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { basename } from 'node:path'
const { MeshoptDecoder } = await import(process.argv[2])
await MeshoptDecoder.ready
mkdirSync(process.argv[3], { recursive: true })
const CT = { 5120: Int8Array, 5121: Uint8Array, 5122: Int16Array, 5123: Uint16Array, 5125: Uint32Array, 5126: Float32Array }
const MAX = { 5120: 127, 5121: 255, 5122: 32767, 5123: 65535 }
const NC = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 }
for (const f of process.argv.slice(4)) {
  const b = readFileSync(f); let o = 12, js, bin
  while (o < b.length) { const n = b.readUInt32LE(o), t = b.readUInt32LE(o + 4), d = b.subarray(o + 8, o + 8 + n); o += 8 + n; if (t === 0x4e4f534a) js = JSON.parse(d.toString()); else bin = d }
  const cache = new Map()
  const view = i => {
    if (cache.has(i)) return cache.get(i)
    const v = js.bufferViews[i], x = v.extensions?.EXT_meshopt_compression
    let r
    if (x) { r = new Uint8Array(x.count * x.byteStride); MeshoptDecoder.decodeGltfBuffer(r, x.count, x.byteStride, new Uint8Array(bin.subarray(x.byteOffset ?? 0, (x.byteOffset ?? 0) + x.byteLength)), x.mode, x.filter) }
    else r = new Uint8Array(bin.subarray(v.byteOffset ?? 0, (v.byteOffset ?? 0) + v.byteLength))
    r = { data: new Uint8Array(r), stride: x?.byteStride ?? v.byteStride ?? 0 }
    cache.set(i, r); return r
  }
  const read = i => {
    const a = js.accessors[i], v = view(a.bufferView), T = CT[a.componentType], c = NC[a.type]
    const st = v.stride || c * T.BYTES_PER_ELEMENT, out = new Float64Array(a.count * c)
    const dv = new DataView(v.data.buffer, v.data.byteOffset)
    const g = { 5120: 'getInt8', 5121: 'getUint8', 5122: 'getInt16', 5123: 'getUint16', 5125: 'getUint32', 5126: 'getFloat32' }[a.componentType]
    for (let k = 0; k < a.count; k++) for (let j = 0; j < c; j++) {
      const x = dv[g]((a.byteOffset ?? 0) + k * st + j * T.BYTES_PER_ELEMENT, true)
      out[k * c + j] = a.normalized ? Math.max(x / MAX[a.componentType], -1) : x
    }
    return out
  }
  const mat = n => {
    if (n.matrix) return n.matrix
    const [x, y, z, w] = n.rotation ?? [0, 0, 0, 1], s = n.scale ?? [1, 1, 1], t = n.translation ?? [0, 0, 0]
    return [(1 - 2 * (y * y + z * z)) * s[0], 2 * (x * y + z * w) * s[0], 2 * (x * z - y * w) * s[0], 0, 2 * (x * y - z * w) * s[1], (1 - 2 * (x * x + z * z)) * s[1], 2 * (y * z + x * w) * s[1], 0,
      2 * (x * z + y * w) * s[2], 2 * (y * z - x * w) * s[2], (1 - 2 * (x * x + y * y)) * s[2], 0, ...t, 1]
  }
  // Children (quantised meshes hang under a scaling child) are folded into the named parent.
  const bag = new Map()
  const walk = (i, M, top) => {
    const n = js.nodes[i], L = mat(n), own = top == null
    const m = own ? [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1] : M
    const K = own ? scaleOnly(L, n) : mul(m, L)
    const name = own ? n.name : top
    if (n.mesh != null) for (const p of js.meshes[n.mesh].primitives) {
      const P = read(p.attributes.POSITION), I = read(p.indices), e = bag.get(name) ?? { v: [], f: [], m: [] }
      const base = e.v.length / 3
      for (let k = 0; k < P.length; k += 3) for (let r = 0; r < 3; r++) e.v.push(K[r] * P[k] + K[4 + r] * P[k + 1] + K[8 + r] * P[k + 2] + K[12 + r])
      for (const q of I) e.f.push(base + q)
      const mn = js.materials?.[p.material]?.name ?? ''
      for (let k = 0; k < I.length / 3; k++) e.m.push(mn)
      bag.set(name, e)
    }
    for (const c of n.children ?? []) walk(c, K, name)
  }
  const scaleOnly = (L, n) => js.extensionsUsed?.includes('KHR_mesh_quantization') || js.extensionsUsed?.includes('EXT_meshopt_compression') ? L : [n.scale?.[0] ?? 1, 0, 0, 0, 0, n.scale?.[1] ?? 1, 0, 0, 0, 0, n.scale?.[2] ?? 1, 0, 0, 0, 0, 1]
  const mul = (a, b) => { const r = new Array(16).fill(0); for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) for (let k = 0; k < 4; k++) r[j * 4 + i] += a[k * 4 + i] * b[j * 4 + k]; return r }
  for (const i of js.scenes[js.scene ?? 0].nodes) walk(i, null, null)
  for (const [name, e] of bag) {
    const mats = [...new Set(e.m)], to = `${process.argv[3]}/${basename(f, '.glb')}.${name}`
    writeFileSync(`${to}.bin`, Buffer.concat([
      Buffer.from(new Uint32Array([e.v.length / 3, e.f.length / 3]).buffer), Buffer.from(new Float32Array(e.v).buffer),
      Buffer.from(new Uint32Array(e.f).buffer), Buffer.from(new Uint32Array(e.m.map(m => mats.indexOf(m))).buffer)]))
    writeFileSync(`${to}.json`, JSON.stringify(mats))
    console.log(to, e.v.length / 3, e.f.length / 3, mats.join(','))
  }
}
