"""Numbers of spec/pistol.json in millimetres, and the few poses the shapes depend on."""
import json
import math
from pathlib import Path

SPEC = json.loads((Path(__file__).resolve().parents[3] / "spec/pistol.json").read_text())


class Mm:
    """Lengths in mm. Keys that are angles or counts are read from SPEC directly."""

    def __init__(self, d):
        for k, v in d.items():
            if isinstance(v, list) and all(isinstance(x, (int, float)) for x in v):
                setattr(self, k, [x * 1000 for x in v])
            elif isinstance(v, (int, float)):
                setattr(self, k, v * 1000)


slide, port, breech, barrel, chamber = (Mm(SPEC[k]) for k in ("slide", "port", "breech", "barrel", "chamber"))
spring, rod, hammer, sear, disc = (Mm(SPEC[k]) for k in ("recoil_spring", "guide_rod", "hammer", "sear", "disconnector"))
trigger, bar, pin, claw, ejector = (Mm(SPEC[k]) for k in ("trigger", "trigger_bar", "firing_pin", "extractor", "ejector"))
stop, decock, catch, mag, ammo = (Mm(SPEC[k]) for k in ("slide_stop", "decocker", "mag_catch", "magazine", "cartridge"))

DOWN = (SPEC["magazine"]["axis"][2], SPEC["magazine"]["axis"][1])  # (z, y)
ACROSS = (-DOWN[1], DOWN[0])  # forward, square to the tube
TILT = SPEC["magazine"]["round_tilt"]


def along(d, e=0.0):
    """Point (z, y) at depth d down the magazine and e forward of its origin line."""
    o = mag.origin
    return (o[2] + DOWN[0] * d + ACROSS[0] * e, o[1] + DOWN[1] * d + ACROSS[1] * e)


def depth_at(y, e=0.0):
    return (y - mag.origin[1] - ACROSS[1] * e) / DOWN[1]


def _column():
    n = (-math.sin(TILT), math.cos(TILT))
    a = (math.cos(TILT), math.sin(TILT))
    lip = (mag.head_z, mag.top_y)
    dot = lambda p, q: p[0] * q[0] + p[1] * q[1]
    base = dot((mag.origin[2], mag.origin[1]), ACROSS)
    rear = dot((lip[0] + n[0] * ammo.rim_r, lip[1] + n[1] * ammo.rim_r), ACROSS) - mag.rear_gap
    front = dot((lip[0] + a[0] * 27.1, lip[1] + a[1] * 27.1), ACROSS) + 2.6 + mag.front_gap
    return rear - base, front - base


# Inside faces of the magazine tube, forward of its origin line.
E_REAR, E_FRONT = _column()


def half_gap(depth):
    """Half distance between the two columns, depth below the round under the lips."""
    u = min(max(depth / mag.taper, 0.0), 1.0)
    return mag.half_width * u * u * (3 - 2 * u)


# Rounds lie nose up against the tube, so a level across the column climbs toward the front.
CLIMB = math.tan(math.asin(-DOWN[0]) + TILT)


def level(k, e, floor=110.0):
    """Depth of the point e forward on the level that meets the rear wall at depth k. Square to the tube at the floor."""
    f = min(max((floor - k) / 60.0, 0.0), 1.0)
    return k - (e - E_REAR) * CLIMB * f * f * (3 - 2 * f)


def barrel_pose(b):
    """(offset z, offset y, nose-up tilt) of the barrel for a travel b (negative back)."""
    B = SPEC["barrel"]
    u = min(max((-b / 1000 - B["lock_travel"]) / (B["drop_end"] - B["lock_travel"]), 0), 1)
    f = u * u * (3 - 2 * u)
    tilt = B["tilt"] * f
    c = barrel.cam_z
    return b + c - c * math.cos(tilt), -barrel.drop * f - c * math.sin(tilt), tilt


def strut_pin(a):
    """Strut's pin (z, y) from the hammer's pivot, hammer drawn back by a."""
    m = SPEC["mainspring"]
    t = math.pi - m["strut_phase"] + a
    return 1000 * m["strut_r"] * math.cos(t), 1000 * m["strut_r"] * math.sin(t)


def strut_way(a):
    """Direction from that pin to the mainspring's seat."""
    seat = SPEC["mainspring"]["seat"]
    z, y = strut_pin(a)
    return math.atan2(1000 * seat[1] - hammer.pivot[1] - y, 1000 * seat[2] - hammer.pivot[2] - z)
