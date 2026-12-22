/** Writes a packed GLB plain, its pictures named by their full path, for programs that cannot read EXT_meshopt_compression: node unpack.mjs from.glb to.glb */
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { MeshoptDecoder as decoder } from '../../web/node_modules/meshoptimizer/index.js';

const NAME = 'EXT_meshopt_compression', [from, to] = process.argv.slice(2), file = readFileSync(from), n = file.readUInt32LE(12), j = JSON.parse(file.subarray(20, 20 + n)), bin = file.subarray(28 + n), parts = [];
await decoder.ready;
let end = 0;
for (const v of j.bufferViews) {
  const e = v.extensions?.[NAME], stride = e?.byteStride, data = e ? new Uint8Array(e.count * stride) : bin.subarray(v.byteOffset ?? 0, (v.byteOffset ?? 0) + v.byteLength);
  if (e) decoder.decodeGltfBuffer(data, e.count, stride, bin.subarray(e.byteOffset ?? 0, (e.byteOffset ?? 0) + e.byteLength), e.mode, e.filter);
  delete v.extensions; v.buffer = 0; v.byteOffset = end; v.byteLength = data.length;
  parts.push(data, Buffer.alloc(-data.length & 3)); end += data.length + (-data.length & 3);
}
j.buffers = [{ byteLength: end }];
for (const i of j.images ?? []) if (i.uri) i.uri = resolve(dirname(from), i.uri);
for (const k of ['extensionsUsed', 'extensionsRequired']) if (j[k]) j[k] = j[k].filter((x) => x !== NAME);
let text = Buffer.from(JSON.stringify(j)); text = Buffer.concat([text, Buffer.alloc(-text.length & 3, 32)]);
const word = (...x) => Buffer.from(Uint32Array.from(x).buffer);
writeFileSync(to, Buffer.concat([word(0x46546c67, 2, 28 + text.length + end, text.length, 0x4e4f534a), text, word(end, 0x4e4942), ...parts]));
