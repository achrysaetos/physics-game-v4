"""What each thing is made of and where it is hit. Masses come from the simulation's own files."""
import json
import os

import numpy as np
from scipy.spatial import cKDTree

import shapes
from model import MATERIALS, Model, plywood, sheet_points, timber

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../..")
spec = lambda n: json.load(open(f"{ROOT}/spec/{n}.json"))
GUNS = {g: spec(g) for g in ("pistol", "carbine")}
PROPS = {}
for _p in spec("room")["props"]:
    PROPS.setdefault(_p["mesh"], _p)

THINGS = {}


def thing(name):
    def keep(make):
        THINGS[name] = make
        return make
    return keep


def part_mass(gun, part):
    return next(p["mass"] for p in GUNS[gun]["parts"] if p["id"] == part)


def contact(gun, name, pos, normal=None):
    """A contact of the mechanism by its name in the spec, at a place in the gun's own frame, in millimetres."""
    return next(s["id"] for s in GUNS[gun]["sounds"] if s["name"] == name), np.array(pos) * 1e-3, normal


def solid(name, mesh, material, mass, edge, tight, joint=0.0, contacts=(), split=None, faces=(), **more):
    """A body cut out of its own mesh. split: "mesh" takes the material of the nearest face
    (faces: index into the materials for each of the mesh's own), or a function of points. edge and tight in millimetres."""
    m = shapes.load(mesh)
    x, t = shapes.wild(m.v, m.f, edge * 1e-3, tight * 1e-3)
    mats = material if isinstance(material, list) else [material]
    mid = x[t].mean(1)
    which = np.zeros(len(t), int)
    if split == "mesh":
        which = np.array(faces)[shapes.nearest_material(m, mid)]
    elif split is not None:
        which = split(mid).astype(int)
    return Model(name, x, t, which, mats, mass, joint=joint, contacts=contacts, **more)


# ---- the pistol: parts that sit in the gun lose their ring to rails, pins, oil and springs ----

def gun_part(gun, part, material, edge, tight, joint, contacts=(), **more):
    THINGS[f"{gun}.{part}"] = lambda: solid(
        f"{gun}.{part}", f"{gun}.{part}", material, more.pop("mass", part_mass(gun, part)), edge, tight, joint,
        [contact(gun, *c) for c in contacts], **more)


X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
neg = lambda n: tuple(-c for c in n)

gun_part("pistol", "slide", "steel", 7, 0.25, 0.030)
gun_part("pistol", "barrel", "steel", 5, 0.20, 0.015)
gun_part("pistol", "guide_rod", "steel", 3, 0.10, 0.030)
gun_part("pistol", "hammer", "steel", 3, 0.10, 0.020)
gun_part("pistol", "sear", "steel", 2, 0.06, 0.030)
gun_part("pistol", "disconnector", "steel", 0.6, 0.03, 0.030)
gun_part("pistol", "trigger", "steel", 3, 0.10, 0.030)
gun_part("pistol", "trigger_bar", "steel", 2, 0.06, 0.025)
gun_part("pistol", "firing_pin", "steel", 2, 0.05, 0.020)
gun_part("pistol", "extractor", "steel", 2, 0.05, 0.030)
gun_part("pistol", "slide_stop", "steel", 2, 0.08, 0.025)
gun_part("pistol", "decocker", "steel", 2, 0.06, 0.030)
gun_part("pistol", "mag_catch", "steel", 2, 0.06, 0.030)
gun_part("pistol", "ejector", "steel", 1.5, 0.05, 0.030, mass=None)


# ---- cartridges ----

def case_profile(outer, inner, floor):
    """outer: (z, r) from the rim's rear edge to the mouth; inner: the same from the floor to the mouth."""
    # The spent primer closes its pocket at the rear; the flash hole is too narrow to matter.
    pocket = [(0, 3.0), (1.7, 3.0), (1.7, 0.7), (0, 0.7)]
    return np.array([(r, z) for z, r in outer] + [(r, z) for z, r in inner[::-1]] + [(0, floor)] + pocket + [(0, 0)]) * 1e-3


CASE9 = dict(
    outer=[(0, 4.6), (0.35, 4.98), (1.27, 4.98), (1.5, 4.40), (2.9, 4.40), (3.6, 4.96), (9.0, 4.92), (14.0, 4.87), (19.15, 4.83)],
    inner=[(4.1, 1.5), (4.6, 3.0), (5.2, 3.72), (6.0, 4.02), (7.5, 4.27), (9.0, 4.41), (11.0, 4.50), (13.0, 4.535), (16.0, 4.545), (19.15, 4.56)],
    floor=4.0)


def dented(top, oval, dent):
    """A fired case: pressed oval at the mouth and nicked where it met the port. Lengths in millimetres."""
    def warp(x):
        r, th = np.hypot(x[:, 0], x[:, 1]), np.arctan2(x[:, 1], x[:, 0])
        up = np.clip(x[:, 2] / (top * 1e-3), 0, 1) ** 3
        d = np.angle(np.exp(1j * (th - 0.7)))
        k = 1 + (oval * np.cos(2 * th) - dent * np.exp(-(d / 0.35) ** 2)) * 1e-3 * up / np.maximum(r, 1e-3)
        return np.stack([x[:, 0] * k, x[:, 1] * k, x[:, 2]], 1)
    return warp


def turned(name, polygons, materials, sizes, sides, mass, warp=None, **more):
    x, t, m = shapes.revolve([shapes.fill(p, s * 1e-3) for p, s in zip(polygons, sizes)], sides, warp)
    return Model(name, x, t, m, materials, mass, **more)


def skin(profile, sides, size):
    """The middle of a thin wall as triangles: profile (r, z) in millimetres from the axis to the free edge."""
    p = np.array(profile) * 1e-3
    out = [p[:1]]
    for a, b in zip(p[:-1], p[1:]):
        n = max(1, int(np.ceil(np.linalg.norm(b - a) / size / 1e-3)))
        out.append(a + (b - a) * (np.arange(1, n + 1) / n)[:, None])
    p = np.vstack(out)
    th = 2 * np.pi * np.arange(sides) / sides
    v = np.stack([p[:, None, 0] * np.cos(th), p[:, None, 0] * np.sin(th), np.broadcast_to(p[:, 1:], (len(p), sides))], -1)
    i, j = np.meshgrid(np.arange(len(p) - 1), np.arange(sides), indexing="ij")
    a, b = i * sides + j, i * sides + (j + 1) % sides
    c, d = a + sides, b + sides
    f = np.concatenate([np.stack([a, c, b], -1).reshape(-1, 3), np.stack([b, c, d], -1).reshape(-1, 3)])
    q = v.reshape(-1, 3)
    k = q[f]
    ok = np.linalg.norm(np.cross(k[:, 1] - k[:, 0], k[:, 2] - k[:, 0]), axis=1) > 1e-14
    if p[0, 0] < 1e-9:
        f = np.where(f < sides, 0, f)
        ok &= (f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])
    return q, f[ok]


def case9(name="case9", size=0.7, sides=32, oval=0.06, dent=0.10):
    p = case_profile(**CASE9)
    return turned(name, [p], ["brass"], [size], sides, GUNS["pistol"]["cartridge"]["case_mass"], dented(19.15, oval, dent),
                  sheet=skin([(0, 2.0), (4.7, 2.0), (4.75, 5), (4.68, 12), (4.69, 19.15)], 48, 0.6), points=24)


THINGS["case9"] = case9


@thing("round9")
def round9():
    c = GUNS["pistol"]["cartridge"]
    case = case_profile(**CASE9)
    seat = 14.5
    inner = [(z, r) for z, r in CASE9["inner"]]
    rs = float(np.interp(seat, *zip(*inner)))
    powder = np.array([(0, 4.0)] + [(r, z) for z, r in inner if z < seat] + [(rs, seat), (0, seat)]) * 1e-3
    bullet = np.array([(0, seat), (rs, seat)] + [(r, z) for z, r in inner if z > seat]
                      + [(4.51, 19.6), (4.35, 21.5), (3.8, 24.2), (2.6, 27.1), (1.2, 29.1), (0, 29.7)]) * 1e-3
    lead = (c["bullet_mass"] / 0.745e-6, MATERIALS["lead"][1], MATERIALS["lead"][2])
    return turned("round9", [case, powder, bullet], ["brass", "propellant", lead], [0.8, 1.2, 1.2], 28,
                  c["case_mass"] + c["bullet_mass"] + c["powder_mass"], joint=0.004)


# ---- the shop ----

def tin(name, middle, wall, mass, level, rho, eta, size=4.0, sides=56, material="steel", points=16, **more):
    """Sheet turned round y: middle line of the wall as (r, y) from the bottom's centre to the top's, in millimetres,
    with `mass` less the metal's own as liquid standing up to `level`."""
    v, f = skin(middle, sides, size)
    v = v[:, [1, 2, 0]]
    used, f = np.unique(f, return_inverse=True)
    v, f = v[used], f.reshape(-1, 3)
    out = v[f].mean(1) - v.mean(0)
    x, t = shapes.extrude(v, f, wall * 1e-3)
    p, n, a, _ = sheet_points(v, f)
    m = Model(name, x, t, np.zeros(len(t), int), [material], None, points=points, **more)
    inner = p, n * np.sign((n * out).sum(1))[:, None], a
    if level:
        com = np.array([0, middle[0][1] + level, 0]) * 0.5e-3
        m.liquid = dict(points=inner[0], normals=inner[1], areas=a, level=level * 1e-3, rho=rho * 1e3, eta=eta, mass=mass - m.mass, com=com)
    return m


def prop(name, material, edge, tight, joint=0.0, **more):
    THINGS[name] = lambda: solid(name, f"props.{name}", material, PROPS[name]["mass"], edge, tight, joint, **more)



@thing("small_tin")
def small_tin():
    """Tinplate with rolled seams, full to 15 mm below its shoulder."""
    w = 0.23
    wall = [(0, 3), (39, 3), (40.5, 0), (43.8, 0), (43.8, 3.2), (42.7, 3.6), (42.7, 112.6), (43.8, 113), (43.8, 116), (42.2, 116), (41.5, 114),
            (36.2, 114), (36.2, 130.4), (0, 130.4)]
    return tin("small_tin", wall, w, 0.78, 100, 1.0, 0.03)


prop("screw", "steel", 1.2, 0.06)
prop("claw_hammer", ["steel", timber(0, "hickory")], 8, 0.4, 0.004, split="mesh", faces=[0, 1])
