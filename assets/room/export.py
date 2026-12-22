"""Writes room.glb and props.glb: glTF 2.0 that reads its textures from tex/ beside it, its numbers packed with meshopt."""
import json, os, struct, subprocess, sys
import numpy as np
import layout as LY
from looks import CORES, LOOKS, detail_repeat

OUT = os.path.join(LY.REPO, 'web', 'public', 'assets', 'room')
CT = {np.dtype('f4'): 5126, np.dtype('u4'): 5125, np.dtype('u2'): 5123, np.dtype('i2'): 5122, np.dtype('u1'): 5121, np.dtype('i1'): 5120}


class Glb:
    def __init__(self): self.j = dict(asset={'version': '2.0', 'generator': 'assets/room/export.py'}, scene=0, scenes=[{'nodes': []}], nodes=[], meshes=[], materials=[], textures=[], images=[], samplers=[{'magFilter': 9729, 'minFilter': 9987, 'wrapS': 10497, 'wrapT': 10497}], accessors=[], bufferViews=[], extensionsUsed=['KHR_mesh_quantization'], extensionsRequired=['KHR_mesh_quantization']); self.bin = bytearray(); self.mat, self.tex = {}, {}; self.tris = 0

    def put(self, a, kind, normalized=False, target=34962, bounds=False):
        a = np.ascontiguousarray(a); w = 1 if a.ndim == 1 else a.shape[1]; pad = -(w * a.itemsize) % 4
        if pad and target == 34962: a = np.concatenate([a, np.zeros((len(a), pad // a.itemsize), a.dtype)], 1)
        self.bin += b'\0' * (-len(self.bin) % 4); bv = dict(buffer=0, byteOffset=len(self.bin), byteLength=a.nbytes, target=target)
        if pad and target == 34962: bv['byteStride'] = a.shape[1] * a.itemsize
        self.bin += a.tobytes(); self.j['bufferViews'].append(bv); ac = dict(bufferView=len(self.j['bufferViews']) - 1, componentType=CT[a.dtype], count=len(a), type=kind)
        if normalized: ac['normalized'] = True
        if bounds: ac['min'], ac['max'] = a.min(0).tolist(), a.max(0).tolist()
        self.j['accessors'].append(ac); return len(self.j['accessors']) - 1

    def texture(self, name):
        if name not in self.tex: self.j['images'].append({'uri': f'tex/{name}.webp', 'mimeType': 'image/webp'}); self.j['textures'].append({'sampler': 0, 'source': len(self.j['images']) - 1}); self.tex[name] = len(self.j['textures']) - 1
        return {'index': self.tex[name]}

    def material(self, look):
        if look not in self.mat:
            m = LOOKS[look]; t = m['tex']; o = self.texture(t + '_o'); x = {'mat': m['mat'], 'core': m['core']}
            if m['detail']: x['detail'] = [m['detail'][0], *detail_repeat(look), m['detail'][2]]
            d = dict(name=look, pbrMetallicRoughness=dict(baseColorTexture=self.texture(t + '_d'), metallicRoughnessTexture=o, baseColorFactor=[round(c * TINT_MAX, 4) for c in m['color']] + [1], roughnessFactor=m['rough'], metallicFactor=1.0), normalTexture={**self.texture(t + '_n'), 'scale': m['n']}, occlusionTexture=o, extras=x)
            if m.get('double'): d['doubleSided'] = True
            if m.get('alpha'): d['alphaMode'] = 'MASK'; d['alphaCutoff'] = .5
            self.j['materials'].append(d); self.mat[look] = len(self.j['materials']) - 1
        return self.mat[look]

    def primitive(self, g, look, uv1=None):
        """Welds equal vertices and stores them small: float positions and uv0, 16 bit normals and uv1, 8 bit colour."""
        P = g['P'].astype('f4'); N = np.round(np.clip(g['N'], -1, 1) * 32767).astype('i2'); C = np.round(np.clip(g['C'][:, :3] / TINT_MAX, 0, 1) * 255).astype('u1'); C = np.c_[C, np.full(len(C), 255, 'u1')]; UV = g['UV'].astype('f4'); raw = lambda a: np.ascontiguousarray(a).view('u1').reshape(len(P), -1); cols = [raw(P), raw(N), C, raw(np.round(UV, 5))]
        if uv1 is not None: U1 = np.round(np.clip(uv1, 0, 1) * 65535).astype('u2'); cols.append(raw(U1))
        row = np.concatenate(cols, 1); _, first, inv = np.unique(np.ascontiguousarray(row).view(f'V{row.shape[1]}').ravel(), return_index=True, return_inverse=True); order = np.argsort(first); rank = np.empty_like(order); rank[order] = np.arange(len(order)); keep = first[order]; T = rank[inv.ravel()][g['T']]
        T = T[(T[:, 0] != T[:, 1]) & (T[:, 1] != T[:, 2]) & (T[:, 0] != T[:, 2])]; self.tris += len(T); at = dict(POSITION=self.put(P[keep], 'VEC3', bounds=True), NORMAL=self.put(N[keep], 'VEC3', True), TEXCOORD_0=self.put(UV[keep], 'VEC2'), COLOR_0=self.put(C[keep], 'VEC4', True))
        if uv1 is not None: at['TEXCOORD_1'] = self.put(U1[keep], 'VEC2', True)
        return dict(attributes=at, indices=self.put(T.ravel().astype('u2' if len(keep) < 65535 else 'u4'), 'SCALAR', target=34963), material=self.material(look))

    def node(self, name, prims, extras=None, parent=None):
        self.j['meshes'].append({'name': name, 'primitives': prims}); n = {'name': name, 'mesh': len(self.j['meshes']) - 1}
        if extras: n['extras'] = extras
        self.j['nodes'].append(n); self.j['scenes'][0]['nodes'].append(len(self.j['nodes']) - 1)

    def write(self, path):
        self.bin += b'\0' * (-len(self.bin) % 4); self.j['buffers'] = [{'byteLength': len(self.bin)}]; js = json.dumps(self.j, separators=(',', ':')).encode(); js += b' ' * (-len(js) % 4)
        with open(path, 'wb') as f: f.write(struct.pack('<III', 0x46546c67, 2, 28 + len(js) + len(self.bin)) + struct.pack('<II', len(js), 0x4e4f534a) + js + struct.pack('<II', len(self.bin), 0x004e4942) + self.bin)
        # to a fiftieth of a millimetre and a sixteenth of a texel
        subprocess.run(['node', os.path.join(LY.REPO, 'assets', 'people', 'build', 'pack.mjs'), path, 'POSITION=19', 'TEXCOORD_0=16'], check=True)
        print(os.path.basename(path), f'{os.path.getsize(path) / 1e6:.1f} MB', self.tris, 'triangles', len(self.j['nodes']), 'nodes', len(self.j['materials']), 'materials', flush=True)


TINT_MAX = 1.6      # vertex colour is tint / TINT_MAX, the material's baseColorFactor multiplies it back


def room(groups, uv1):
    g = Glb()
    for (cut, look), d in sorted(groups.items()): m = LOOKS[look]; g.node(f'{cut}__{look}', [g.primitive(d, look, uv1[(cut, look)])], dict(cut='west' if cut == 'street' else cut, look=look, mat=m['mat'], core=m['core']))
    g.write(os.path.join(OUT, 'room.glb')); return g


def props(lib):
    g = Glb(); car = lib.pop('parked_car', None)
    for name, b in lib.items(): g.node(name, [g.primitive(d, look) for (_, look), d in b.merged().items()], dict(mat=next(p['mat'] for p in LAY.props if p['mesh'] == name)))
    g.write(os.path.join(OUT, 'props.glb')); return g


LAY = LY.build()
if __name__ == '__main__':
    import art, lightmap, props_art
    lib = props_art.library(); groups = art.build_room().merged(); uv1, density = lightmap.unwrap(groups); print('light map', round(density, 1), 'texels per metre at weight 1'); a, b = room(groups, uv1), props(lib)
    count = {p['mesh']: 0 for p in LAY.props}
    for p in LAY.props: count[p['mesh']] += 1
    print('drawn in all', a.tris + sum(count[m] * sum(len(d['T']) for d in b_.merged().values()) for m, b_ in lib.items()), 'triangles')
