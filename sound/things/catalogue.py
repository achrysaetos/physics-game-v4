"""Every thing: what it is made of, how thick its walls are, what drinks its ring and where it is struck.

Masses come from the simulation. `joint` is the loss factor at 4 kHz that rails, pins, oil, springs and loose contents add."""
import json
import os

import numpy as np

import contacts
import shapes
from build import box, hull2, lid, loft, patches, plate, rect, sheet, skin, slab, solid, tin, turned
from model import MATERIALS, Model, plywood, timber

ROOT = os.environ.get("GAME") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "../..")
spec = lambda n: json.load(open(f"{ROOT}/spec/{n}.json"))
GUNS = {g: spec(g) for g in ("pistol", "carbine", "shotgun") if os.path.exists(f"{ROOT}/spec/{g}.json")}
MASS = {}
for _p in spec("room")["props"]:
    MASS.setdefault(_p["mesh"], _p["mass"])

THINGS = {}


def thing(name):
    def keep(make):
        THINGS[name] = make
        return make
    return keep


def scaled(material, rho=1.0, e=1.0, eta=None):
    """A stand-in, such as solid rods for tubes: density and stiffness multiplied, loss replaced."""
    m = MATERIALS[material]
    return m[0] * rho, m[1] * e, m[2] if eta is None else eta


# ---- guns ----

def ids(gun, table):
    known = {s["name"]: s["id"] for s in GUNS[gun]["sounds"]}
    return [(known[n], np.array(pos) * 1e-3, normal) for n, pos, normal in table if n in known]


def mass_of(gun, part):
    m = GUNS[gun]["frame"]["mass"] if part == "frame" else next(p["mass"] for p in GUNS[gun]["parts"] if p["id"] == part)
    return m or None


def part(gun, name, material, edge, tight, joint, mass="spec", **more):
    if gun not in GUNS:
        return
    THINGS[f"{gun}.{name}"] = lambda: solid(
        f"{gun}.{name}", f"{gun}.{name}", material, mass_of(gun, name) if mass == "spec" else mass, edge, tight, joint=joint,
        contacts=ids(gun, contacts.of_part(gun, name)), **{"points": 12, **more})


part("pistol", "slide", "steel", 7, 0.25, 0.030, gap=0.006)
part("pistol", "barrel", "steel", 5, 0.20, 0.015, gap=0.006)
part("pistol", "guide_rod", "steel", 3, 0.10, 0.030)
part("pistol", "hammer", "steel", 3, 0.10, 0.020)
part("pistol", "sear", "steel", 2, 0.06, 0.030, count=24)
part("pistol", "trigger", "aluminium", 3, 0.10, 0.030, count=32)
# The disconnector is drawn as a nub of 3 mm on the trigger bar, so its contacts sound through the bar.
part("pistol", "trigger_bar", "steel", 2, 0.06, 0.025, count=32)
part("pistol", "firing_pin", "steel", 2, 0.05, 0.020, count=32)
part("pistol", "extractor", "steel", 2, 0.05, 0.030, count=24)
part("pistol", "slide_stop", "steel", 2, 0.08, 0.025, count=32)
part("pistol", "decocker", "steel", 2, 0.06, 0.030, count=24)
part("pistol", "mag_catch", "steel", 2, 0.06, 0.030, count=24)
part("pistol", "ejector", "steel", 1.5, 0.05, 0.030, count=16)
# The spec's mass counts the spring's end that rides on it.
part("pistol", "follower", "nylon", 3, 0.08, 0.060, None, dead=0.006, count=24)
# Aluminium frame with moulded grip panels.
part("pistol", "frame", ["aluminium", "nylon"], 8, 0.30, 0.035, gap=0.010, split=lambda p: (np.abs(p[:, 0]) > 12.8) & (p[:, 1] < -38), points=16)

part("carbine", "barrel", "steel", 10, 0.40, 0.020, gap=0.008)
part("carbine", "carrier", "steel", 7, 0.25, 0.030, gap=0.006)
part("carbine", "bolt", "steel", 4, 0.15, 0.030)
part("carbine", "firing_pin", "steel", 2.5, 0.08, 0.020, count=32)
part("carbine", "extractor", "steel", 2, 0.06, 0.030, count=24)
part("carbine", "ejector", "steel", 1, 0.04, 0.030, count=16)
part("carbine", "buffer", "aluminium", 6, 0.20, 0.080, count=24)
part("carbine", "piston", "steel", 4, 0.12, 0.020)
part("carbine", "hammer", "steel", 3.5, 0.12, 0.020)
part("carbine", "trigger", "steel", 3.5, 0.12, 0.030, count=32)
part("carbine", "disconnector", "steel", 2, 0.06, 0.030, count=24)
part("carbine", "safety", "steel", 3, 0.10, 0.030, count=24)
part("carbine", "bolt_catch", "steel", 2.5, 0.08, 0.030, count=24)
part("carbine", "mag_catch", "steel", 2.5, 0.10, 0.030, count=24)
part("carbine", "handle", "aluminium", 5, 0.20, 0.030)
part("carbine", "cover", "steel", 2.5, 0.10, 0.020)
part("carbine", "follower", "nylon", 5, 0.15, 0.060, count=24)


part("shotgun", "barrel", "steel", 9, 0.35, 0.012, gap=0.012)
part("shotgun", "bolt", "steel", 6, 0.25, 0.030)
part("shotgun", "carrier", "steel", 5, 0.20, 0.030)
part("shotgun", "lock_block", "steel", 2.5, 0.10, 0.030, count=24)
part("shotgun", "firing_pin", "steel", 2.5, 0.08, 0.020, count=32)
part("shotgun", "extractor", "steel", 2, 0.08, 0.030, count=24)
part("shotgun", "ejector", "steel", 2, 0.08, 0.030, count=24)
part("shotgun", "lifter", "steel", 4, 0.15, 0.025)
part("shotgun", "lifter_dog", "steel", 1, 0.04, 0.030, None, dead=0.0034, count=16)
part("shotgun", "shell_latch", "steel", 2.5, 0.10, 0.030, count=32)
part("shotgun", "shell_stop", "steel", 2.5, 0.10, 0.030, count=32)
part("shotgun", "hammer", "steel", 4, 0.15, 0.020)
part("shotgun", "sear", "steel", 2, 0.08, 0.030, count=24)
part("shotgun", "trigger", "steel", 3, 0.12, 0.030, count=32)
part("shotgun", "disconnector", "steel", 1.5, 0.06, 0.030, count=24)
part("shotgun", "action_lock", "steel", 2.5, 0.10, 0.030, count=24)
part("shotgun", "safety", "steel", 2, 0.08, 0.030, count=24)
part("shotgun", "follower", "abs", 4, 0.15, 0.040, None, dead=0.0137, count=24)
# Walnut round two steel bars.
part("shotgun", "forend", ["steel", timber(2, "walnut")], 9, 0.35, 0.020, gap=0.010, points=16, split=lambda p: (p[:, 2] > 112) & ~((np.abs(p[:, 0]) > 11.8) & (np.abs(p[:, 0]) < 15.2) & (p[:, 2] < 172) & (p[:, 1] > -45) & (p[:, 1] < -17)))


def shotgun_frame():
    """Steel receiver and tube, walnut stock, rubber pad. The barrel is a thing of its own."""
    m = shapes.load("shotgun.frame")
    x, t = shapes.wild(*shapes.coarser(m.v, m.f, 0.7e-3, 20e-4), 18e-3, 0.4e-3)
    p = x[t].mean(1) * 1e3
    which = np.where(p[:, 2] > -204, 0, np.where(p[:, 2] > -477, 1, 2))
    return Model("shotgun.frame", x, t, which, ["steel", timber(2, "walnut"), "rubber"], mass_of("shotgun", "frame") - 0.583, gap=0.010, joint=0.030,
                 guess=100.0, points=16, contacts=ids("shotgun", contacts.of_part("shotgun", "frame")))


if "shotgun" in GUNS:
    THINGS["shotgun.frame"] = shotgun_frame


@thing("carbine.frame")
def carbine_frame():
    """Receivers, handguard and buffer tube of aluminium, nylon grip and stock. The barrel, the sights and all small fittings are weight."""
    m = shapes.load("carbine.frame")
    x, t = shapes.wild(*shapes.coarser(m.v, m.f, 1.0e-3, 40e-4), 20e-3, 0.7e-3)
    p = x[t].mean(1) * 1e3
    grip = (p[:, 1] < -44) & (p[:, 2] < -128)
    stock = (p[:, 2] < -290) & (np.hypot(p[:, 0], p[:, 1]) > 14.8) | (p[:, 2] < -424)
    out = Model("carbine.frame", x, t, (grip | stock).astype(int), ["aluminium", "nylon"], gap=0.010, joint=0.035, guess=150.0, points=16,
                contacts=ids("carbine", contacts.of_part("carbine", "frame")))
    out.dead = mass_of("carbine", "frame") - out.mass
    return out


@thing("pistol.magazine")
def pistol_magazine(fine=1.5):
    """Pressed steel tube, 0.9 mm by the spec, open between its lips, on a moulded floor plate; spring and follower inside."""
    m = GUNS["pistol"]["magazine"]
    o = np.array(m["origin"]) * 1e3
    down = [-2.6, -1, 1, 3, 5, 8, 12, 16, 20, 25, 30, 36, 42, 48, 54, 60, 66, 72, 78, 84, 90, 96, 102, 108, 113]
    down = np.interp(np.linspace(0, 24, int(24 * fine) + 1), np.arange(25), down)
    v, f, foot = loft("pistol.magazine", o, m["axis"], (1, 0, 0), down, int(44 * fine))
    more, g = lid(v, foot, int(4 * fine))
    wall = np.concatenate([np.full(len(v), 0.9), np.full(len(more), 4.0)])
    return sheet("pistol.magazine", np.vstack([v, more]), np.vstack([f, g]), wall, ["steel", "nylon"], np.repeat([0, 1], [len(f), len(g)]),
                 m["mass"], outer=True, joint=0.012, contacts=ids("pistol", contacts.of_part("pistol", "magazine")), points=16)


@thing("carbine.magazine")
def carbine_magazine():
    """Moulded nylon with glass fibre. The spec's 0.8 mm is the gap that the contact solver needs; its mass asks for about 3 mm."""
    m = GUNS["carbine"]["magazine"]
    v, f, foot = loft("carbine.magazine", (0, 0, 0), (0, -1, 0), (1, 0, 0), [9.5, 12, 15, 19, 24, 30, 38, 46, 54, 62, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160, 168], 44)
    more, g = lid(v, foot, 4)
    wall = np.concatenate([np.full(len(v), 3.1), np.full(len(more), 4.0)])
    return sheet("carbine.magazine", np.vstack([v, more]), np.vstack([f, g]), wall, ["nylon"], None, m["mass"], outer=True, joint=0.020,
                 contacts=ids("carbine", contacts.of_part("carbine", "magazine")), points=16)


# ---- cartridges ----

# No case was cut open for these. Both walls start from common dimensions and were then thinned or thickened until the lines
# fell on recorded brass (9 mm 10.2 to 11.4 kHz and about 1.8 times that; 5.56 12.6, 15.7, 18.9 kHz), so those recordings prove nothing.
# Outside (height, radius) from the rim to the mouth, inside from the web to the mouth.
CASE9 = dict(
    outer=[(0, 4.6), (0.35, 4.98), (1.27, 4.98), (1.5, 4.40), (2.9, 4.40), (3.6, 4.96), (9.0, 4.92), (14.0, 4.87), (19.15, 4.83)],
    inner=[(3.9, 1.5), (4.4, 3.0), (5.0, 3.75), (6.0, 4.15), (7.5, 4.38), (9.0, 4.50), (11.0, 4.56), (13.0, 4.57), (16.0, 4.56), (19.15, 4.555)],
    floor=3.8)
CASE556 = dict(
    outer=[(0, 4.4), (0.3, 4.80), (1.14, 4.80), (1.4, 4.22), (2.9, 4.22), (3.4, 4.77), (12, 4.71), (24, 4.61), (36.0, 4.50), (39.3, 3.24), (44.7, 3.20)],
    inner=[(4.7, 1.4), (5.2, 2.9), (6.2, 3.72), (8.0, 3.96), (11, 4.13), (16, 4.235), (24, 4.253), (31, 4.21), (35.9, 4.153), (39.2, 2.90), (44.7, 2.87)],
    floor=4.6)


def case_outline(outer, inner, floor):
    """The spent primer closes its pocket at the rear; the flash hole is too narrow to matter."""
    pocket = [(0, 3.0), (1.7, 3.0), (1.7, 0.7), (0, 0.7)]
    return [(r, z) for z, r in outer] + [(r, z) for z, r in inner[::-1]] + [(0, floor)] + pocket + [(0, 0)]


def dented(top, oval, dent):
    """A fired case: pressed oval at the mouth and nicked where it met the port. Lengths in millimetres."""
    def warp(x):
        r, th = np.hypot(x[:, 0], x[:, 1]), np.arctan2(x[:, 1], x[:, 0])
        up = np.clip(x[:, 2] / (top * 1e-3), 0, 1) ** 3
        d = np.angle(np.exp(1j * (th - 0.7)))
        k = 1 + (oval * np.cos(2 * th) - dent * np.exp(-(d / 0.35) ** 2)) * 1e-3 * up / np.maximum(r, 1e-3)
        return np.stack([x[:, 0] * k, x[:, 1] * k, x[:, 2]], 1)
    return warp


def case(name, gun, shape, size=0.6, sides=36, oval=0.08, dent=0.13, **more):
    top = shape["outer"][-1][0]
    mouth = shape["outer"][-1][1]
    middle = [(0, 2.0)] + [(0.5 * (r + np.interp(z, *zip(*shape["outer"]))), z) for z, r in shape["inner"] if r > 3.5 or z > 20]
    hollow = [(z, r) for z, r in shape["inner"] if r > 2.5]
    return turned(name, [case_outline(**shape)], ["brass"], [size], sides, GUNS[gun]["cartridge"]["case_mass"], dented(top, oval, dent),
                  sheet=skin(middle, 48, 0.6 * top / 19), air=np.array(hollow) * 1e-3, guess=2000.0,
                  contacts=ids(gun, contacts.of_round(top, mouth)), **{"points": 20, **more})


THINGS["case9"] = lambda: case("case9", "pistol", CASE9)
THINGS["case556"] = lambda: case("case556", "carbine", CASE556, size=0.9)


def live(name, gun, shape, seat, nose, size, sides=28):
    """A loaded round: case, bullet and the loose powder's weight."""
    c = GUNS[gun]["cartridge"]
    inner = shape["inner"]
    rs = float(np.interp(seat, *zip(*inner)))
    bullet = [(0, seat), (rs, seat)] + [(r, z) for z, r in inner if z > seat + 0.1] + nose
    area = np.array(bullet)
    q = np.roll(area, -1, 0)
    cross = area[:, 0] * q[:, 1] - q[:, 0] * area[:, 1]
    volume = abs(np.pi / 3 * ((area[:, 0] + q[:, 0]) * cross).sum()) * 1e-9
    # Copper jacket over lead: as stiff as a third of its way to copper.
    core = c["bullet_mass"] / volume, MATERIALS["lead"][1] * 2.6, 0.02
    return turned(name, [case_outline(**shape), bullet], ["brass", core], [size, size], sides, c["case_mass"] + c["bullet_mass"],
                  dead=c["powder_mass"], joint=0.012, guess=2000.0, points=14, count=32,
                  contacts=ids(gun, contacts.of_round(c["length"] * 1e3, c["bullet_r"] * 1e3, loaded=True)))


THINGS["round9"] = lambda: live("round9", "pistol", CASE9, 14.5, [(4.51, 19.6), (4.35, 21.5), (3.8, 24.2), (2.6, 27.1), (1.2, 29.1), (0, 29.7)], 0.9)
THINGS["round556"] = lambda: live("round556", "carbine", CASE556, 38.5, [(2.85, 45.2), (2.7, 48), (2.1, 52), (1.2, 56), (0.4, 57.4), (0, 57.4)], 1.0)


def shell(name, spent):
    """12 gauge: a thin brassed steel cup round a plastic tube and base; shot and wad only weigh and rattle."""
    c = GUNS["shotgun"]["cartridge"]
    cup = [(0, 0), (10.8, 0), (11.15, 0.35), (11.15, 1.6), (10.35, 1.9), (10.22, 2.4), (10.22, 16), (9.94, 16), (9.94, 12), (9.94, 0.6), (0, 0.6)]
    top = [(10.1, 69.5), (9.35, 69.5)] if spent else [(10.1, 56.5), (9.0, 57.6), (0, 57.6), (0, 56), (8.5, 56), (9.35, 55)]
    tube = [(0, 0.6), (9.94, 0.6), (9.94, 12), (9.94, 16), (10.1, 16.4)] + top + [(9.35, 13.5), (8.6, 12.5), (0, 11.5)]
    long = 69.5 if spent else 57.6
    return turned(name, [cup, tube], ["steel", "polyethylene"], [2.2, 2.2], 36, c["case_mass"], dead=0.0 if spent else c["bullet_mass"] + c["powder_mass"],
                  joint=0.02 if spent else 0.20, guess=300.0, points=16, count=32, air=np.array([(12, 9.35), (69.5, 9.35)]) * 1e-3 if spent else None,
                  contacts=ids("shotgun", contacts.of_round(long, 10.1 if spent else 9.0, 10.15, not spent)))


if "shotgun" in GUNS:
    THINGS["case12"] = lambda: shell("case12", True)
    THINGS["round12"] = lambda: shell("round12", False)


# ---- the shop: turned from its own meshes ----

def prop(name, material, edge, tight, joint=0.0, **more):
    THINGS[name] = lambda: solid(name, f"props.{name}", material, MASS[name], edge, tight, joint=joint, **more)


PINE = {a: timber(a) for a in range(3)}
# Vinyl over a steel tang: most of the bulk is soft.
GRIP = scaled("steel", 0.42, 0.35, 0.08)

prop("screw", "steel", 1.2, 0.06, guess=1000.0)
prop("claw_hammer", ["steel", timber(0, "hickory")], 8, 0.4, 0.0015, split="mesh", faces=[0, 1], points=20)
prop("sledgehammer", ["steel", timber(1, "hickory")], 22, 1.0, 0.0015, split=lambda p: p[:, 1] < 912)
prop("crowbar", "steel", 9, 0.4, 0.0006)
prop("pliers", ["steel", GRIP], 5, 0.25, 0.015, split=lambda p: p[:, 2] < -32)
prop("screwdriver", ["steel", "acetate"], 5, 0.25, 0.003,
     split=lambda p: (p[:, 0] < 9) & ((np.hypot(p[:, 1] - 13.6, p[:, 2]) > 3.3) | (p[:, 0] < -45)))
prop("f_clamp", ["steel", "nylon", timber(0, "beech")], 9, 0.4, 0.012, split="mesh", faces=[0, 1, 2])
prop("coffee_cup", "stoneware", 7, 0.4, gap=0.0, air=[(0.006, 0.036), (0.095, 0.0375)])
prop("drill", scaled("nylon", 1.0, 0.8), 14, 0.7, 0.080, count=32)
prop("tape_measure", "abs", 9, 0.5, 0.060, count=32)
prop("pencil", timber(0), 5, 0.15, 0.004)
prop("sawhorse", PINE[1], 40, 2.0, 0.030, guess=60.0)
prop("stepladder", PINE[1], 40, 2.0, 0.030, guess=60.0)
prop("bench", PINE[0], 70, 3.0, 0.035, guess=60.0)
# 25 mm tube with a 1.5 mm wall, drawn as solid rod: the same mass and bending stiffness per length.
prop("stool", [scaled("steel", 0.226, 0.40), plywood(1)], 22, 1.0, 0.010, guess=60.0, split=lambda p: p[:, 1] > 428)


# ---- vessels: walls of the real gauge along the outline of the mesh ----

@thing("small_tin")
def small_tin(size=3.2, sides=60):
    """Tinplate with rolled seams and beaded ends, full to 15 mm below the shoulder."""
    wall = [(0, 3), (13, 3), (15, 4.4), (25, 4.4), (27, 3), (39, 3), (40.5, 0), (43.8, 0), (43.8, 3.2), (42.7, 3.6), (42.7, 112.6), (43.8, 113),
            (43.8, 116), (42.2, 116), (41.5, 114), (36.2, 114), (36.2, 130.4), (24, 130.4), (22, 129.4), (0, 129.4)]
    return tin("small_tin", wall, 0.23, size=size, sides=sides, count=56, liquid=(99, 1.0, 0.03, MASS["small_tin"] - 0.110))


@thing("rusty_can")
def rusty_can():
    """An old gallon-style can without its lid, a crust of dried paint inside."""
    wall = [(0, 4), (18, 4), (20, 5.4), (36, 5.4), (38, 4), (57, 4), (58.5, 0), (62.2, 0), (62.2, 3.4), (60.8, 4), (60.8, 146), (62.2, 147), (62.2, 151.4),
            (60, 151.4), (59, 147), (51, 147), (50, 141)]
    return tin("rusty_can", wall, 0.26, size=4.0, sides=60, count=64, mass=None, dead=0.055, joint=0.004, air=[(0.004, 0.0608), (0.142, 0.0608), (0.147, 0.050)])


@thing("paint_tin")
def paint_tin():
    wall = [(0, 5), (28, 5), (30, 6.6), (55, 6.6), (57, 5), (75, 5), (77, 0), (82, 0), (82, 3.6), (80, 4.4), (80, 166), (82, 167), (82, 171.5), (79, 171.5), (78, 167),
            (69, 167), (68, 160)]
    return tin("paint_tin", wall, 0.30, size=5.0, sides=64, liquid=(155, 1.25, 0.05, MASS["paint_tin"] - 0.33), guess=100.0,
               air=[(0.155, 0.080), (0.160, 0.080), (0.162, 0.068), (0.167, 0.068)])


@thing("spray_can")
def spray_can():
    """Aerosol tin under a push-on polythene cap; half full, with a steel ball loose inside."""
    wall = [(0, 9), (12, 7.5), (24, 1.5), (31, 0), (32.8, 0.5), (32.8, 3), (31.8, 3.5), (31.8, 168), (32.8, 169), (32.8, 171.5), (32.8, 173), (32.8, 227), (31, 228.6), (0, 228.6)]
    return tin("spray_can", wall, None, ["steel", "polypropylene"], size=3.4, sides=52, count=56, bands=lambda y: (1, 1.1) if y > 172 else (0, 0.22 if 4 < y < 167 else 0.35),
               liquid=(95, 0.85, 0.02, MASS["spray_can"] - 0.125), joint=0.004)


@thing("thermos")
def thermos():
    """Steel jacket; the vacuum flask hangs in it from the neck. The carrying handle is left out."""
    wall = [(0, 2), (30, 2), (32, 4), (44, 4), (46, 0), (50, 1), (50, 192), (49, 206), (45, 222), (38, 238), (34, 250), (34, 268), (32, 284), (18, 292), (18, 306), (0, 306)]
    return tin("thermos", wall, None, ["steel", "polypropylene"], size=5.5, sides=48, count=56, bands=lambda y: (1, 2.0) if y > 252 else (0, 0.5), dead=MASS["thermos"] - 0.42, joint=0.008)


@thing("extinguisher")
def extinguisher():
    """Welded steel shell full of powder; valve, hose and stand are only weight here."""
    wall = [(0, 60), (40, 52), (66, 46), (76, 56), (78, 70), (78, 430), (74, 452), (60, 470), (36, 482), (16, 488), (16, 520), (0, 520)]
    return tin("extinguisher", wall, 1.4, size=14.0, sides=36, liquid=(330, 0.55, 0.25, 2.6), dead=1.5, joint=0.010)


def bucket(name, wall, level, rho, eta, kg, dead=0.0, air=None):
    top = wall[-1][1]
    gauge = lambda y: (0, 3.0 if y < 8 or y > top - 75 else 2.0)
    return tin(name, wall, None, ["polypropylene"], size=13.0, sides=36, bands=gauge, liquid=(level, rho, eta, kg) if level else None, dead=dead, air=air,
               guess=60.0, joint=0.0)


THINGS["bucket_mix"] = lambda: bucket("bucket_mix", [(0, 6), (112, 6), (120, 0), (124, 3), (147, 285)], None, 0, 0, 0, dead=1.75,
                                      air=[(0.006, 0.123), (0.285, 0.147)])
THINGS["bucket_adhesive"] = lambda: bucket("bucket_adhesive", [(0, 6), (106, 6), (113, 0), (117, 3), (135, 300)], 205, 1.35, 0.6, 10.6, air=[(0.205, 0.129), (0.3, 0.135)])
THINGS["bucket_compound"] = lambda: bucket("bucket_compound", [(0, 6), (108, 6), (115, 0), (119, 3), (135, 250)], 188, 1.65, 0.6, 13.2, air=[(0.188, 0.131), (0.25, 0.135)])


@thing("toolbox")
def toolbox():
    """The lower box of folded sheet, open; lid, latches and the tools in it are weight and loss."""
    v, f = patches(box((-200, 0, -110), (200, 122, 114), True), 12)
    return sheet("toolbox", v, f, 0.9, ["steel"], dead=MASS["toolbox"] - 1.6, joint=0.020, guess=60.0, count=110,
                 air=[(0, 0.17), (0.122, 0.17)])


@thing("screw_box")
def screw_box():
    v, f = patches(box((-75, 0, -52.5), (75, 75, 52.5), True), 8)
    return sheet("screw_box", v, f, 1.1, ["cardboard"], mass=MASS["screw_box"], joint=0.030, guess=60.0, count=32,
                 air=[(0.001, 0.0708), (0.075, 0.0708)])


@thing("spirit_level")
def spirit_level():
    """Rectangular aluminium tube, 2 mm wall with its ribs, plastic end caps."""
    q = box((-300, 0, -11), (300, 50, 11))
    v, f = patches(q, 12)
    cap = np.abs(v[f].mean(1)[:, 0]) > 0.2999
    return sheet("spirit_level", v, f, 2.0, ["aluminium", "abs"], cap.astype(int), MASS["spirit_level"], closed=True, joint=0.003, guess=200.0)


@thing("radio")
def radio():
    v, f = patches(box((-290, 0, -58), (290, 212, 90)), 24)
    return sheet("radio", v, f, 2.6, ["abs"], None, None, closed=True, dead=MASS["radio"] - 1.4, joint=0.050, guess=60.0)


# ---- flat things ----

@thing("notched_trowel")
def notched_trowel():
    """Spring steel blade, notched on two sides; an aluminium bar is riveted along it and carries the wooden handle on two posts."""
    n = [(-140 + 23.4 * i + d, 61 if up else 53) for i in range(12) for d, up in ((0, 0), (8, 0), (8, 1), (16, 1), (16, 0))][:-3]
    e = [(-149 if up else -140, -61.5 + 23 * i + d) for i in range(5) for d, up in ((0, 1), (11, 1), (11, 0), (22, 0))]
    outline = [(140, 61), (140, -61.5), (-149, -61.5)] + e[1:] + n[1:]
    post = lambda a, b: np.hypot(np.abs(a) - 52, b) < 9
    heavy = MATERIALS["aluminium"][0] * 17, MATERIALS["aluminium"][1], 0.02
    return plate("notched_trowel", outline, 7, lambda a, b: (2, 8.0) if post(a, b) else (1, 6.0) if abs(a) < 85 and abs(b) < 8 else (0, 0.8),
                 ["steel", "aluminium", heavy], MASS["notched_trowel"], joint=0.006, guess=100.0)


@thing("handsaw")
def handsaw():
    """0.9 mm blade in a beech handle; outline of both in the plane of the mesh."""
    blade = [(-60, 20), (-60, -10), (-78, -30), (-80, -80), (0, -87), (78, -80), (80, 0), (70, 40), (50, 60), (18, 546), (-30, 546)]
    hole = [(-45, -20), (-45, -62), (40, -62), (40, -20)]
    beech = timber(0, "beech")
    return plate("handsaw", blade, 9, lambda a, b: (1, 22.0) if b < 22 else (0, 0.9), ["steel", beech], MASS["handsaw"], holes=[hole], joint=0.004, guess=60.0)


@thing("clipboard")
def clipboard():
    """3 mm hardboard with paper on it under a steel clip."""
    board = 950, np.array(MATERIALS["cardboard"][1]) * 4.0, 0.035
    clip = 3800, MATERIALS["steel"][1] * 0.15, 0.02
    return plate("clipboard", rect(-114, 114, -178, 159), 13, lambda a, b: (1, 5.0) if b < -128 and abs(a) < 60 else (0, 3.2),
                 [board, clip], MASS["clipboard"], joint=0.010, guess=60.0)


@thing("dustpan")
def dustpan():
    """Pressed 0.5 mm sheet: floor with three raised sides; the rolled handle behind it is weight."""
    a, b, c, d = (-166, 1, 175), (166, 1, 175), (122, 1, -96), (-122, 1, -96)
    up = lambda p, h, k: (p[0] * k, h, p[2] * k if p[2] < 0 else p[2])
    e, g, h, i = up(b, 24, 1.0), up(c, 78, 1.08), up(d, 78, 1.08), up(a, 24, 1.0)
    v, f = patches([[a, b, c, d], [b, e, g, c], [c, g, h, d], [d, h, i, a]], 8)
    return sheet("dustpan", v, f, 0.5, ["steel"], dead=MASS["dustpan"] - 0.49, guess=60.0, joint=0.002)


# ---- boards, studs, tiles, rubble: outlines of their meshes drawn out ----

def bounds(name):
    v = shapes.load(f"props.{name}").v * 1e3
    return v.min(0), v.max(0)


def lumber(name, axis, step, across, layers=None, material=None, **more):
    def make():
        lo, hi = bounds(name)
        a, b = (axis + 1) % 3, (axis + 2) % 3
        n = layers or max(3, int(round((hi - lo)[axis] / step)))
        return slab(name, rect(lo[a], hi[a], lo[b], hi[b]), (lo[axis], hi[axis]), n, across, material or timber(axis), MASS[name], axis, **more)
    THINGS[name] = make


lumber("batten", 2, 30, 12, guess=60.0)
lumber("stud_long", 0, 45, 22, guess=20.0)
lumber("offcut_0", 0, 16, 16)
lumber("offcut_1", 0, 11, 13)
lumber("offcut_2", 0, 8, 8)
lumber("offcut_3", 0, 6, 9)
lumber("offcut_ply", 1, 0, 19, 1, plywood(1))
lumber("ply_sheet", 1, 0, 60, 1, plywood(1), guess=5.0, count=48)
lumber("board_flat", 1, 0, 60, 1, "gypsum", guess=5.0, count=48)
lumber("board_upright", 2, 0, 60, 1, "gypsum", guess=5.0, count=48)
# Tiles packed in a carton hold each other still.
lumber("tile_box", 1, 14, 24, 8, (2300, MATERIALS["tile"][1] * 0.01, 0.2), count=16, points=12)


def outlined(name, material, size, layers=2, taper=1.0, count=32, points=14, **more):
    def make():
        v = shapes.load(f"props.{name}").v * 1e3
        low = v[v[:, 1] < v[:, 1].min() + 0.25 * np.ptp(v[:, 1])]
        h = hull2(low[:, [2, 0]])
        return slab(name, h, (v[:, 1].min(), v[:, 1].max()), layers, size * np.sqrt(np.prod(np.ptp(h, axis=0))), material, MASS[name], 1, taper, count=count,
                    points=points, **more)
    THINGS[name] = make


for _n in ("tile_loose", "tile_half", "tile_shard", "tile_shard2"):
    outlined(_n, "tile", 0.10)
for _i in range(34):
    outlined(f"chunk_{_i:02d}", "plaster", 0.22, 2, 0.88, 16, 12, guess=2000.0)


@thing("masking_tape")
def masking_tape():
    return turned("masking_tape", [[(38, 0), (52, 0), (52, 24.6), (38, 24.6)]], [(1050, MATERIALS["cardboard"][1] * 0.6, 0.15)], [5], 48, MASS["masking_tape"], axis=1, count=24, points=12)


@thing("cable_reel")
def cable_reel():
    """Moulded drum with rubber flex wound on it; the tube stand is weight."""
    spool = [(20, -45), (135, -45), (135, -41), (60, -41), (60, 41), (135, 41), (135, 45), (20, 45)]
    flex = [(60, -41), (115, -41), (115, 41), (60, 41)]
    m = turned("cable_reel", [spool, flex], ["polypropylene", (900, MATERIALS["rubber"][1] * 0.5, 0.3)], [11, 11], 40, None, joint=0.030, count=32, guess=60.0)
    m.x[:, 1] += 0.15
    m.dead = max(0.0, MASS["cable_reel"] - m.mass)
    return m


@thing("broom")
def broom():
    """Handle in its wooden head; bristles only damp."""
    pole = turned_pole(12)
    return slab("broom", pole, (95, 1453), 40, 9, timber(1), None, 1, joint=0.030, guess=40.0, count=32, dead=MASS["broom"] - 0.31)


def turned_pole(r):
    th = 2 * np.pi * np.arange(12) / 12
    return [(r * np.cos(a), r * np.sin(a)) for a in th]


@thing("work_lamp")
def work_lamp():
    """The steel mast with its lamp and foot as weights at the ends; braces and cable left out."""
    tube = [(12.8, 130), (14, 130), (14, 1490), (12.8, 1490)]
    foot, head = [(0, 60), (30, 60), (30, 130), (14, 130), (12.8, 130), (0, 130)], [(0, 1490), (12.8, 1490), (14, 1490), (55, 1490), (55, 1600), (0, 1600)]
    cast = 1500, MATERIALS["aluminium"][1] * 0.3, 0.02
    return turned("work_lamp", [tube, foot, head], ["steel", cast, cast], [16, 16, 16], 20, None, axis=1, joint=0.020, guess=20.0, dead=1.1)
