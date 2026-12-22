"""How far every point near a gun is from its metal, for hands that close on it: python field.py pistol

Writes web/public/assets/guns/<gun>.field: `SOFT`, the length of a JSON header as a 32-bit number, the header, then the bytes of
every solid, x fastest, then y, then z. A byte b stands for (b - 128) * `step` metres, negative inside. The solids are the frame with
all that is fixed to it, the magazine, the slide and the trigger, each in its own axes as the simulation poses it."""
import json, os, struct, subprocess, sys, tempfile
import numpy as np
from scipy import ndimage
from scipy.spatial import cKDTree

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../..')
GUNS = f'{ROOT}/web/public/assets/guns'
CELL, STEP, MARGIN = 0.0014, 6.25e-5, 0.007
FINE = 0.0005
CLOSE = 0.0022    # skin does not follow a hole or a groove narrower than twice this
SOLIDS = {
    'pistol': {'frame': ['frame', 'mag_catch', 'slide_stop', 'decocker'], 'magazine': ['magazine'], 'slide': ['slide'], 'trigger': ['trigger']},
}


def meshes(gun):
    out = tempfile.mktemp('.glb')
    subprocess.run(['node', 'tools/unpack.mjs', f'{GUNS}/{gun}.glb', out], cwd=f'{ROOT}/web', check=True)
    b = open(out, 'rb').read()
    os.remove(out)
    n = struct.unpack_from('<I', b, 12)[0]
    j, body = json.loads(b[20:20 + n]), b[28 + n:]
    kinds, wide = {5120: 'i1', 5121: 'u1', 5122: 'i2', 5123: 'u2', 5125: 'u4', 5126: 'f4'}, {'SCALAR': 1, 'VEC3': 3}

    def read(i):
        a = j['accessors'][i]
        v, d, w = j['bufferViews'][a['bufferView']], np.dtype('<' + kinds[a['componentType']]), wide[a['type']]
        at, stride = v.get('byteOffset', 0) + a.get('byteOffset', 0), v.get('byteStride') or d.itemsize * w
        return np.ndarray((a['count'], w), d, body, at, (stride, d.itemsize)).astype(np.float64)
    found = {}
    for node in j['nodes']:
        if 'mesh' not in node: continue
        for p in j['meshes'][node['mesh']]['primitives']:
            found[node['name']] = (read(p['attributes']['POSITION']), read(p['indices']).astype(int).reshape(-1, 3), np.array(node.get('translation', [0, 0, 0])))
    return found


def cover(v, t, gap):
    """Points all over the triangles, about `gap` apart."""
    a, b, c = v[t[:, 0]], v[t[:, 1]], v[t[:, 2]]
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2
    n, rng = np.ceil(area / gap ** 2 * 2).astype(int), np.random.default_rng(1)
    i = np.repeat(np.arange(len(t)), n)
    x, y = rng.random(len(i)), rng.random(len(i))
    x, y = np.where(x + y > 1, 1 - x, x)[:, None], np.where(x + y > 1, 1 - y, y)[:, None]
    return np.concatenate([v, a[i] + (b - a)[i] * x + (c - a)[i] * y])


def solid(parts):
    p = np.concatenate([cover(v, t, FINE * 0.6) for v, t in parts])
    lo, hi = p.min(0) - MARGIN, p.max(0) + MARGIN
    size = np.ceil((hi - lo) / FINE).astype(int) + 1
    shell = np.zeros(size, bool)
    shell[tuple(np.round((p - lo) / FINE).astype(int).T)] = True
    r = int(round(CLOSE / FINE))
    grown = ndimage.distance_transform_edt(~shell) <= r
    seen, _ = ndimage.label(~grown)
    outside = seen == seen[0, 0, 0]
    # What the grown shell shuts in is inside; let the outside back up to the metal.
    inner = ndimage.distance_transform_edt(~outside) > r
    dims = np.ceil((hi - lo) / CELL).astype(int) + 1
    at = np.stack(np.meshgrid(*[np.arange(n) * CELL for n in dims], indexing='ij'), -1).reshape(-1, 3)
    rim = inner & ~ndimage.binary_erosion(inner)
    d = cKDTree(np.argwhere(rim) * FINE).query(at)[0]
    near = np.minimum(np.round(at / FINE).astype(int), size - 1)
    into = inner[tuple(near.T)]
    # Beside plain metal the surface itself is sharper than any grid.
    true = cKDTree(p - lo).query(at)[0]
    d = np.where(np.abs(true - d) < 2 * FINE, true, d)
    d = np.where(into, -d, d).reshape(dims)
    d = ndimage.gaussian_filter(d, 0.45)
    return lo, dims, np.clip(np.round(d / STEP) + 128, 0, 255).astype(np.uint8)


def main(gun):
    m, head, blob = meshes(gun), {'cell': CELL, 'step': STEP, 'solids': []}, b''
    for name, parts in SOLIDS[gun].items():
        # Each solid is in the axes of its first part, and the frame carries its small fixed parts where they are.
        lo, dims, d = solid([(v + (at - m[parts[0]][2]), t) for v, t, at in (m[k] for k in parts)])
        head['solids'].append({'name': name, 'from': [round(float(x), 6) for x in lo], 'size': [int(x) for x in dims], 'at': len(blob)})
        blob += d.transpose(2, 1, 0).tobytes()
        print(name, dims, f'{d.size / 1e3:.0f} kB, inside {(d < 128).sum() * CELL ** 3 * 1e6:.1f} cm3')
    text = json.dumps(head).encode()
    text += b' ' * (-len(text) % 4)
    with open(f'{GUNS}/{gun}.field', 'wb') as f: f.write(b'SOFT' + struct.pack('<I', len(text)) + text + blob)


if __name__ == '__main__': main(sys.argv[1])
