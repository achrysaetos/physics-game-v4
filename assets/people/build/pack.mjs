/**
 * Compresses the numbers in a GLB in place (EXT_meshopt_compression): node pack.mjs file.glb [POSITION=17 NORMAL=12 ...]
 * An attribute named with a number of bits is rounded to so many of them first, which makes it several times smaller.
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { MeshoptEncoder as encoder } from '../../../web/node_modules/meshoptimizer/index.js';

const NAME = 'EXT_meshopt_compression', path = process.argv[2], bits = Object.fromEntries(process.argv.slice(3).map((a) => a.split('=')).map(([k, n]) => [k, Number(n)])), file = readFileSync(path);
const jsonLength = file.readUInt32LE(12), json = JSON.parse(file.subarray(20, 20 + jsonLength).toString()), bin = file.subarray(28 + jsonLength);
const WIDTH = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 }, BYTES = { 5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4 };
await encoder.ready;

const reader = new Map(json.accessors.map((a) => [a.bufferView, a])), chunks = [];
const indices = new Set(json.meshes.flatMap((m) => m.primitives.map((p) => json.accessors[p.indices].bufferView)));
const sets = json.meshes.flatMap((m) => m.primitives.flatMap((p) => [p.attributes, ...(p.targets ?? [])]));
const round = new Map(sets.flatMap((s) => Object.entries(s).filter(([k]) => bits[k]).map(([k, a]) => [json.accessors[a].bufferView, bits[k]])));
let length = 0, plain = 0;
const put = (data) => { const at = length; chunks.push(data, Buffer.alloc(-data.length & 3)); length += data.length + (-data.length & 3); return at; };
json.bufferViews.forEach((view, i) => {
  const data = bin.subarray(view.byteOffset, view.byteOffset + view.byteLength), a = reader.get(i);
  const stride = a && (view.byteStride ?? WIDTH[a.type] * BYTES[a.componentType]);
  if (!a || (stride % 4 && !indices.has(i))) { view.byteOffset = put(data); return; }
  const mode = indices.has(i) ? 'TRIANGLES' : 'ATTRIBUTES', coarse = round.get(i), filter = coarse && 'EXPONENTIAL';
  const numbers = coarse ? encoder.encodeFilterExp(new Float32Array(new Uint8Array(data).buffer), a.count, stride, coarse) : new Uint8Array(data);
  const packed = Buffer.from(encoder.encodeGltfBuffer(numbers, a.count, stride, mode));
  view.extensions = { [NAME]: { buffer: 0, byteOffset: put(packed), byteLength: packed.length, byteStride: stride, count: a.count, mode, ...(filter && { filter }) } };
  Object.assign(view, { buffer: 1, byteOffset: plain });
  plain += view.byteLength + (-view.byteLength & 3);
});
json.buffers = [{ byteLength: length }, { byteLength: plain, extensions: { [NAME]: { fallback: true } } }];
for (const list of ['extensionsUsed', 'extensionsRequired']) json[list] = [...new Set([...(json[list] ?? []), NAME])];

let text = Buffer.from(JSON.stringify(json));
text = Buffer.concat([text, Buffer.alloc(-text.length & 3, ' ')]);
const head = Buffer.alloc(20), next = Buffer.alloc(8);
head.write('glTF'); head.writeUInt32LE(2, 4); head.writeUInt32LE(28 + text.length + length, 8); head.writeUInt32LE(text.length, 12); head.write('JSON', 16);
next.writeUInt32LE(length, 0); next.write('BIN\0', 4);
writeFileSync(path, Buffer.concat([head, text, next, ...chunks]));
