// Undoes the meshopt packing of a .glb and leaves the pictures out, for tools that only read plain buffers.
//
// node tools/unpack.mjs in.glb out.glb
import fs from 'node:fs';
import { MeshoptDecoder } from 'three/examples/jsm/libs/meshopt_decoder.module.js';

const [file, out] = process.argv.slice(2);
const b = fs.readFileSync(file), n = b.readUInt32LE(12), j = JSON.parse(b.subarray(20, 20 + n).toString()), bin = b.subarray(28 + n);
await MeshoptDecoder.ready;
const parts = [];
let at = 0;
const used = new Set(j.accessors.map((a) => a.bufferView));
j.bufferViews.forEach((v, i) => {
  const c = v.extensions?.EXT_meshopt_compression;
  let data = new Uint8Array(0);
  if (used.has(i) && c) {
    data = new Uint8Array(c.count * c.byteStride);
    MeshoptDecoder.decodeGltfBuffer(data, c.count, c.byteStride, bin.subarray(c.byteOffset ?? 0, (c.byteOffset ?? 0) + c.byteLength), c.mode, c.filter);
    v.byteStride = c.mode === 'ATTRIBUTES' ? c.byteStride : undefined;
  } else if (used.has(i)) data = bin.subarray(v.byteOffset ?? 0, (v.byteOffset ?? 0) + v.byteLength);
  Object.assign(v, { buffer: 0, byteOffset: at, byteLength: data.length });
  delete v.extensions;
  parts.push(data, new Uint8Array((4 - (data.length % 4)) % 4));
  at += data.length + parts.at(-1).length;
});
for (const k of ['images', 'textures', 'extensionsUsed', 'extensionsRequired']) delete j[k];
j.buffers = [{ byteLength: at }];
const text = Buffer.from(JSON.stringify(j)), pad = Buffer.alloc((4 - (text.length % 4)) % 4, 0x20), head = Buffer.alloc(20), chunk = Buffer.alloc(8);
head.write('glTF'); head.writeUInt32LE(2, 4); head.writeUInt32LE(28 + text.length + pad.length + at, 8); head.writeUInt32LE(text.length + pad.length, 12); head.write('JSON', 16);
chunk.writeUInt32LE(at, 0); chunk.write('BIN\0', 4);
fs.writeFileSync(out, Buffer.concat([head, text, pad, chunk, ...parts]));
