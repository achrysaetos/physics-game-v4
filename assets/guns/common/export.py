"""Writes the GLB: export.py <gun|rounds> <work dir> <out.glb>"""
import io
import json
import struct
import sys
from pathlib import Path

import bpy
import look
import numpy as np
import parts
from PIL import Image
from mathutils import Matrix, Vector

QUALITY = {"base": 90, "orm": 90, "normal": 95}


def material(name, work):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.use_backface_culling = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"]

    def image(f, data):
        t = n.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(f"{work}/stand_{f}.png")
        t.image.name = f"{name}_{f}"
        if data:
            t.image.colorspace_settings.name = "Non-Color"
        return t

    base, orm, nor = image("base", False), image("orm", True), image("normal", True)
    l.new(base.outputs[0], b.inputs["Base Color"])
    s = n.new("ShaderNodeSeparateColor")
    l.new(orm.outputs[0], s.inputs[0])
    l.new(s.outputs[1], b.inputs["Roughness"])
    l.new(s.outputs[2], b.inputs["Metallic"])
    nm = n.new("ShaderNodeNormalMap")
    l.new(nor.outputs[0], nm.inputs["Color"])
    l.new(nm.outputs[0], b.inputs["Normal"])
    g = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
    g.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    o = n.new("ShaderNodeGroup")
    o.node_tree = g
    l.new(s.outputs[0], o.inputs[0])
    return m


def complete(path, work):
    """What Blender cannot write: the pictures as AVIF, whose normals keep clean edges, and what drives each spring."""
    raw = Path(path).read_bytes()
    n = struct.unpack_from("<I", raw, 12)[0]
    doc, blob = json.loads(raw[20:20 + n]), raw[28 + n:]
    for i, im in enumerate(doc["images"]):
        kind = im["name"].split("_")[-1]
        f = io.BytesIO()
        Image.open(f"{work}/{kind}.png").save(f, "AVIF", quality=QUALITY[kind], subsampling="4:4:4", speed=6)
        blob += b"\0" * (-len(blob) % 4)
        doc["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(f.getvalue())})
        blob += f.getvalue()
        # The renderer packs a picture once per name, so every file needs names of its own.
        im.update(name=f"{Path(path).stem}_{kind}", bufferView=len(doc["bufferViews"]) - 1, mimeType="image/avif")
    for t in doc["textures"]:
        t["extensions"] = {"EXT_texture_avif": {"source": t.pop("source")}}
    for k in ("extensionsUsed", "extensionsRequired"):
        doc.setdefault(k, []).append("EXT_texture_avif")
    for o in doc["nodes"]:
        if o.get("name") in parts.SPRINGS:
            o["extras"] = {"spring": parts.SPRINGS[o["name"]]}
    blob += b"\0" * (-len(blob) % 4)
    doc["buffers"] = [{"byteLength": len(blob)}]
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    Path(path).write_bytes(struct.pack("<4sIIII", b"glTF", 2, 28 + len(text) + len(blob), len(text), 0x4E4F534A) + text + struct.pack("<II", len(blob), 0x004E4942) + blob)


def main():
    what, work, out = sys.argv[1:4]
    for k in QUALITY:
        Image.new("RGB", (4, 4)).save(f"{work}/stand_{k}.png")
    bpy.ops.wm.open_mainfile(filepath=f"{work}/model.blend")
    m = material(what, work)
    to = np.array(look.TO_WORLD.to_3x3()) / 1000
    names = [str(x) for x in np.load(f"{work}/maps.npz")["names"]]
    for o in list(bpy.data.objects):
        if o.name not in names:
            bpy.data.objects.remove(o)
            continue
        me = o.data
        me.materials.clear()
        me.materials.append(m)
        me.polygons.foreach_set("material_index", np.zeros(len(me.polygons), int))
        blocks = me.shape_keys.key_blocks if me.shape_keys else []
        if blocks:
            for b in blocks:
                b.value = 0
        for data in [me.vertices, *[b.data for b in blocks]]:
            v = np.empty(len(data) * 3)
            data.foreach_get("co", v)
            data.foreach_set("co", (v.reshape(-1, 3) @ to.T).ravel())
        me.update()
        at, pitch = parts.rest(o.name)
        o.matrix_world = Matrix.Translation(look.TO_WORLD.to_3x3() @ Vector(at) / 1000) @ Matrix.Rotation(pitch, 4, "X")
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", use_selection=True, export_yup=True, export_apply=False, export_morph=True, export_morph_normal=True,
                              export_morph_tangent=False, export_tangents=False, export_animations=False, export_image_format="AUTO", export_materials="EXPORT", export_extras=False)
    complete(out, work)
    print(out, Path(out).stat().st_size / 1e6, "MB")


main()
