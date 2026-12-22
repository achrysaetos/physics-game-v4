"""Numbers of spec/carbine.json in millimetres, and the few poses the shapes depend on."""
import math

from mm import Mm, read

SPEC = read("carbine")

carrier, bolt, cam, buffer, bspring, gas, piston, barrel, chamber = (Mm(SPEC[k]) for k in ("carrier", "bolt", "cam", "buffer", "buffer_spring", "gas", "piston", "barrel", "chamber"))
hammer, trigger, disc, safety, pin, claw, ejector = (Mm(SPEC[k]) for k in ("hammer", "trigger", "disconnector", "safety", "firing_pin", "extractor", "ejector"))
stop, catch, handle, cover, port, mag, ammo = (Mm(SPEC[k]) for k in ("bolt_catch", "mag_catch", "handle", "cover", "port", "magazine", "cartridge"))
grips = {k: [1000 * x for x in v] for k, v in SPEC["grips"].items() if isinstance(v, list) and not isinstance(v[0], list)}
SIGHT_Y = 1000 * SPEC["grips"]["sights"]["dot"][1]

TURN = SPEC["bolt"]["turn"]

# Inside faces of the magazine tube, along the rounds from the line their heads stand on.
E_REAR, E_FRONT = -mag.rear_gap, ammo.length + mag.front_gap
HALF = mag.half_width + ammo.body_r + 0.25
END = 176.0  # the tube's floor, down its middle line


def place(s):
    """(z, y, turn) of the head line at depth s below the round under the lips."""
    if s <= mag.straight:
        return mag.head_z, mag.top_y - s, 0.0
    b = (s - mag.straight) / mag.bend_r
    return mag.head_z + mag.bend_r * (1 - math.cos(b)), mag.top_y - mag.straight - mag.bend_r * math.sin(b), b


def in_tube(e, s):
    """(z, y) of the point e forward of the head line at depth s."""
    z, y, b = place(s)
    return z + e * math.cos(b), y + e * math.sin(b)
