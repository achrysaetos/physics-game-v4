"""Writes a skinned GLB from numpy arrays."""
import io, json, struct
import numpy as np
from PIL import Image


class Glb:
    def __init__(self):
        self.bin, self.views, self.acc = bytearray(), [], []
        self.images, self.textures, self.materials, self.meshes, self.nodes = [], [], [], [], []
        self._img = {}

    def view(self, data, target=None, stride=None):
        while len(self.bin) % 4:
            self.bin.append(0)
        v = dict(buffer=0, byteOffset=len(self.bin), byteLength=len(data))
        if target:
            v["target"] = target
        if stride:
            v["byteStride"] = stride
        self.bin += data
        self.views.append(v)
        return len(self.views) - 1

    def accessor(self, a, kind, target=34962, norm=False, bounds=False):
        """A fourth column on a VEC3 is padding."""
        n = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4, MAT4=16)[kind]
        padded = a.ndim == 2 and a.shape[1] > n
        ct = {np.float32: 5126, np.uint32: 5125, np.uint16: 5123, np.uint8: 5121, np.int16: 5122, np.int8: 5120}[a.dtype.type]
        d = dict(bufferView=self.view(np.ascontiguousarray(a).tobytes(), target, a.shape[1] * a.itemsize if padded else None), componentType=ct, count=len(a), type=kind)
        if norm:
            d["normalized"] = True
        if bounds:
            d["min"], d["max"] = np.atleast_1d(a.min(0)).tolist()[:n], np.atleast_1d(a.max(0)).tolist()[:n]
        self.acc.append(d)
        return len(self.acc) - 1

    def image(self, path):
        if path not in self._img:
            # WebP halves the colour resolution, which would blur the weave in a normal map: those stay JPEG
            if path.endswith("_normal.jpg"):
                data, kind = open(path, "rb").read(), "image/jpeg"
            else:
                b = io.BytesIO()
                Image.open(path).save(b, "WEBP", quality=90, method=4)
                data, kind = b.getvalue(), "image/webp"
            self.images.append(dict(bufferView=self.view(data), mimeType=kind))
            i = len(self.images) - 1
            self.textures.append(dict(sampler=0) | (dict(source=i) if kind == "image/jpeg" else dict(extensions=dict(EXT_texture_webp=dict(source=i)))))
            self._img[path] = len(self.textures) - 1
        return self._img[path]

    def material(self, name, color=None, normal=None, orm=None, factor=(1, 1, 1, 1), rough=1.0, metal=0.0, double=False, alpha=None, extras=None, cutoff=.5):
        p = dict(baseColorFactor=list(factor), roughnessFactor=rough, metallicFactor=metal)
        m = dict(name=name, pbrMetallicRoughness=p, doubleSided=double)
        if color:
            p["baseColorTexture"] = dict(index=self.image(color))
        if orm:
            i = self.image(orm)
            p["metallicRoughnessTexture"], m["occlusionTexture"] = dict(index=i), dict(index=i)
        if normal:
            m["normalTexture"] = dict(index=self.image(normal))
        if alpha:
            m["alphaMode"] = alpha
            if alpha == "MASK":
                m["alphaCutoff"] = cutoff
        if extras:
            m["extras"] = extras
        self.materials.append(m)
        return len(self.materials) - 1

    def mesh(self, name, material, v, n, uv, t, joints, weights, tangent=None, morph=None, crease=None, fold=None, drive=None):
        f = lambda a: np.asarray(a, np.float32)
        at = dict(POSITION=self.accessor(f(v), "VEC3", bounds=True), NORMAL=self.accessor(f(n), "VEC3"), TEXCOORD_0=self.accessor(f(uv), "VEC2"),
                  JOINTS_0=self.accessor(joints.astype(np.uint8), "VEC4"),
                  WEIGHTS_0=self.accessor(quantise(weights), "VEC4", norm=True))
        if tangent is not None:
            at["TANGENT"] = self.accessor(f(tangent), "VEC4")
        ix = t.astype(np.uint16 if len(v) < 65535 else np.uint32).reshape(-1)
        pr = dict(attributes=at, indices=self.accessor(ix, "SCALAR", 34963), material=material)
        m = dict(name=name, primitives=[pr])
        if morph:
            pr["targets"] = self.targets(morph.values(), FACE_REACH)
            m["weights"] = [0.0] * len(morph)
            m["extras"] = dict(targetNames=list(morph), reach_m=FACE_REACH)
        if crease is not None:
            q = np.round(np.pad(crease, ((0, 0), (0, -crease.shape[1] % 4))) * 255).astype(np.uint8)
            at |= {f"_CREASE{k // 4}": self.accessor(q[:, k:k + 4], "VEC4", norm=True) for k in range(0, q.shape[1], 4)}
        if fold:
            pr["targets"] = self.targets(fold.values(), FOLD_REACH)
            m["weights"] = [0.0] * len(fold)
            m["extras"] = dict(targetNames=[f"fold_{k}" for k in fold], drive=drive | dict(reach_m=FOLD_REACH))
        self.meshes.append(m)
        self.nodes.append(dict(name=name, mesh=len(self.meshes) - 1, skin=0))

    def targets(self, moves, reach):
        """Blend targets from (offsets, normal offsets), as shares of `reach` and of 2."""
        return [dict(POSITION=self.accessor(packed(p / reach, np.int16), "VEC3", norm=True, bounds=True), NORMAL=self.accessor(packed(q / 2, np.int8), "VEC3", norm=True))
                for p, q in moves]

    def save(self, path, joint_names, rest, parent):
        base = len(self.nodes)
        kids = [[] for _ in joint_names]
        for i, p in enumerate(parent):
            if p >= 0:
                kids[p].append(base + i)
        for i, n in enumerate(joint_names):
            t = rest[i] - (rest[parent[i]] if parent[i] >= 0 else 0)
            d = dict(name=n, translation=[float(x) for x in t])
            if kids[i]:
                d["children"] = kids[i]
            self.nodes.append(d)
        ib = np.tile(np.eye(4, dtype=np.float32), (len(joint_names), 1, 1))
        ib[:, 3, :3] = -rest
        root = [base + i for i, p in enumerate(parent) if p < 0]
        g = dict(asset=dict(version="2.0", generator="assets/people/build"), scene=0, scenes=[dict(nodes=list(range(base)) + root)], nodes=self.nodes,
                 meshes=self.meshes, materials=self.materials, textures=self.textures, images=self.images,
                 samplers=[dict(magFilter=9729, minFilter=9987, wrapS=10497, wrapT=10497)],
                 skins=[dict(joints=[base + i for i in range(len(joint_names))], skeleton=root[0], inverseBindMatrices=self.accessor(ib.reshape(-1, 16), "MAT4", None))],
                 accessors=self.acc, bufferViews=self.views, buffers=[dict(byteLength=len(self.bin))])
        used = ["KHR_mesh_quantization"] * any("byteStride" in v for v in self.views) + ["EXT_texture_webp"] * any("extensions" in t for t in self.textures)
        if used:
            g["extensionsUsed"] = g["extensionsRequired"] = used
        j = json.dumps(g, separators=(",", ":")).encode()
        j += b" " * (-len(j) % 4)
        while len(self.bin) % 4:
            self.bin.append(0)
        body = struct.pack("<II", len(j), 0x4E4F534A) + j + struct.pack("<II", len(self.bin), 0x004E4942) + bytes(self.bin)
        open(path, "wb").write(struct.pack("<III", 0x46546C67, 2, 12 + len(body)) + body)


FOLD_REACH, FACE_REACH = 0.25, 0.06


def packed(a, kind):
    """Signed normalised integers padded to four, the stride glTF asks for."""
    q = np.round(np.clip(a, -1, 1) * np.iinfo(kind).max).astype(kind)
    return np.concatenate([q, np.zeros((len(q), 1), kind)], 1)


def quantise(w):
    """Weights as bytes that still sum to 255."""
    q = np.floor(w * 255 + .5).astype(int)
    q[np.arange(len(q)), q.argmax(1)] += 255 - q.sum(1)
    return q.astype(np.uint8)
