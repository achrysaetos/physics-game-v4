/** Opens a packed person for the other tools: node unpack.mjs file.glb out/dir. Writes every mesh as raw arrays and a list of them, vertices in the order the renderer has them. */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { MeshoptDecoder as decoder } from '../../../web/node_modules/meshoptimizer/index.js';

const [file, out] = process.argv.slice(2), b = readFileSync(file), n = b.readUInt32LE(12), json = JSON.parse(b.subarray(20, 20 + n).toString()), bin = b.subarray(28 + n);
const WIDTH = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };
const KIND = { 5120: [Int8Array, 127], 5121: [Uint8Array, 255], 5122: [Int16Array, 32767], 5123: [Uint16Array, 65535], 5125: [Uint32Array, 1], 5126: [Float32Array, 1] };
await decoder.ready;
const views = json.bufferViews.map((v) => {
  const e = v.extensions?.EXT_meshopt_compression;
  if (!e) return { data: bin.subarray(v.byteOffset ?? 0, (v.byteOffset ?? 0) + v.byteLength), stride: v.byteStride };
  const data = new Uint8Array(e.count * e.byteStride);
  decoder.decodeGltfBuffer(data, e.count, e.byteStride, bin.subarray(e.byteOffset ?? 0, (e.byteOffset ?? 0) + e.byteLength), e.mode, e.filter);
  return { data: Buffer.from(data.buffer), stride: e.byteStride };
});
const read = (i) => {
  const a = json.accessors[i], [Type, most] = KIND[a.componentType], w = WIDTH[a.type], size = Type.BYTES_PER_ELEMENT, { data, stride = w * size } = views[a.bufferView];
  const get = { 5120: 'readInt8', 5121: 'readUInt8', 5122: 'readInt16LE', 5123: 'readUInt16LE', 5125: 'readUInt32LE', 5126: 'readFloatLE' }[a.componentType], list = new Float64Array(a.count * w);
  for (let k = 0; k < a.count; k++) for (let c = 0; c < w; c++) list[k * w + c] = data[get]((a.byteOffset ?? 0) + k * stride + c * size) / (a.normalized ? most : 1);
  return list;
};
mkdirSync(out, { recursive: true });
const bones = json.skins[0].joints.map((k) => json.nodes[k].name);
const list = json.meshes.map((m) => {
  const p = m.primitives[0], put = (name, i, Type = Float32Array) => { const a = Type.from(read(i)); writeFileSync(join(out, `${m.name}.${name}`), new Uint8Array(a.buffer)); return a.length; };
  const count = put('v', p.attributes.POSITION) / 3;
  put('n', p.attributes.NORMAL); put('uv', p.attributes.TEXCOORD_0); put('j', p.attributes.JOINTS_0); put('w', p.attributes.WEIGHTS_0); put('t', p.indices, Uint32Array);
  (p.targets ?? []).forEach((t, k) => { put(`p${k}`, t.POSITION); if (t.NORMAL !== undefined) put(`q${k}`, t.NORMAL); });
  return { name: m.name, count, targets: m.extras?.targetNames ?? [], drive: m.extras?.drive ?? null, material: json.materials[p.material].name };
});
writeFileSync(join(out, 'list.json'), JSON.stringify({ bones, meshes: list }));
