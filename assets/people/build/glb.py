"""Writes a skinned GLB from numpy arrays."""
import json, struct
import numpy as np


class Glb:
    def __init__(self):
        self.bin, self.views, self.acc = bytearray(), [], []
        self.images, self.textures, self.materials, self.meshes, self.nodes = [], [], [], [], []
        self._img = {}

    def view(self, data, target=None):
        while len(self.bin) % 4:
            self.bin.append(0)
        v = dict(buffer=0, byteOffset=len(self.bin), byteLength=len(data))
        if target:
            v["target"] = target
        self.bin += data
        self.views.append(v)
        return len(self.views) - 1

    def accessor(self, a, kind, target=34962, norm=False, bounds=False):
        ct = {np.float32: 5126, np.uint32: 5125, np.uint16: 5123, np.uint8: 5121, np.int16: 5122, np.int8: 5120}[a.dtype.type]
        d = dict(bufferView=self.view(np.ascontiguousarray(a).tobytes(), target), componentType=ct, count=len(a), type=kind)
        if norm:
            d["normalized"] = True
        if bounds:
            d["min"], d["max"] = np.atleast_1d(a.min(0)).tolist(), np.atleast_1d(a.max(0)).tolist()
        self.acc.append(d)
        return len(self.acc) - 1

    def image(self, path):
        if path not in self._img:
            data = open(path, "rb").read()
            self.images.append(dict(bufferView=self.view(data), mimeType="image/png" if path.endswith("png") else "image/jpeg"))
            self.textures.append(dict(source=len(self.images) - 1, sampler=0))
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

    def mesh(self, name, material, v, n, uv, t, joints, weights, tangent=None, morph=None):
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
            pr["targets"] = [dict(POSITION=self.accessor(f(d), "VEC3", bounds=True)) for d in morph.values()]
            m["weights"] = [0.0] * len(morph)
            m["extras"] = dict(targetNames=list(morph))
        self.meshes.append(m)
        self.nodes.append(dict(name=name, mesh=len(self.meshes) - 1, skin=0))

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
        for a in g["accessors"]:
            a.pop("target", None)
        j = json.dumps(g, separators=(",", ":")).encode()
        j += b" " * (-len(j) % 4)
        while len(self.bin) % 4:
            self.bin.append(0)
        body = struct.pack("<II", len(j), 0x4E4F534A) + j + struct.pack("<II", len(self.bin), 0x004E4942) + bytes(self.bin)
        open(path, "wb").write(struct.pack("<III", 0x46546C67, 2, 12 + len(body)) + body)


def quantise(w):
    """Weights as bytes that still sum to 255."""
    q = np.floor(w * 255 + .5).astype(int)
    q[np.arange(len(q)), q.argmax(1)] += 255 - q.sum(1)
    return q.astype(np.uint8)
