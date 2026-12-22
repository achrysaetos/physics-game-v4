"""Which solids make up each node of the model, and the point each node turns about."""
import math

import action
import barrel
import bolt
import cartridge
import dims as d
import furniture
import magazine
import receiver
import sights

ORIGIN = {p["id"]: [1000 * x for x in p["origin"]] for p in d.SPEC["parts"]}
ZERO = (0, 0, 0)


def node(name):
    """Solids of a node, placed so its reference point is at 0 and its rest pose needs no turn."""
    solids, at = NODES[name]()
    flat = []
    for s in solids if isinstance(solids, (list, tuple)) else [solids]:
        flat += s if isinstance(s, (list, tuple)) else [s]
    return [s.moved(-at[0], -at[1], -at[2]) for s in flat]


def rest(name):
    """Where a node stands in the file, (mm, turn about x), so it opens as a whole gun."""
    if name == "follower":
        y, z = magazine.follower_at()
        return (0, y, z), 0.0
    return ORIGIN.get(name, ZERO), 0.0


NODES = {
    "frame": lambda: ([receiver.upper(), receiver.lower(), receiver.pins(), furniture.hand_guard(), furniture.guard_screws(), furniture.grip(), furniture.grip_floor(), furniture.tube(), furniture.lock_ring(),
                       furniture.stock(), furniture.sockets(), furniture.stock_lever(), furniture.pad(), sights.rear(), sights.front(), sights.dot()], ZERO),
    "barrel": lambda: ([barrel.barrel(), barrel.brake()], ZERO),
    "carrier": lambda: (bolt.carrier(), ZERO),
    "bolt": lambda: (bolt.bolt(), ZERO),
    "firing_pin": lambda: (bolt.firing_pin(), ZERO),
    "extractor": lambda: (bolt.extractor(), ORIGIN["extractor"]),
    "ejector": lambda: (bolt.ejector(), ZERO),
    "buffer": lambda: (bolt.buffer(), ZERO),
    "buffer_spring": lambda: (bolt.buffer_spring(), ZERO),
    "piston": lambda: (barrel.piston(), ZERO),
    "piston_spring": lambda: (barrel.piston_spring(), ZERO),
    "hammer": lambda: (action.hammer(), ZERO),
    "trigger": lambda: (action.trigger(), ZERO),
    "disconnector": lambda: (action.disconnector(), ZERO),
    "safety": lambda: (action.safety(), ZERO),
    "bolt_catch": lambda: (action.bolt_catch(), ZERO),
    "mag_catch": lambda: (action.mag_catch(), ZERO),
    "handle": lambda: (action.handle(), ZERO),
    "handle_latch": lambda: (action.handle_latch(), ZERO),
    "cover": lambda: (action.cover(), ZERO),
    "magazine": lambda: ([magazine.body(), magazine.base()], ORIGIN["magazine"]),
    "follower": lambda: (magazine.follower(), ZERO),
    "mag_spring": lambda: (magazine.spring(), ORIGIN["mag_spring"]),
    "glass": lambda: (sights.glass(), ZERO),
}

ROUNDS_FILE = "round556"
ROUND = {"live": ("round_556_live", cartridge.live), "empty": ("round_556_empty", cartridge.empty), "bullet": ("round_556_bullet", cartridge.bullet)}

# Texture: moments that show every face worth painting, parts also seen by themselves, and where detail goes.
SEEN = (("cycle", 0), ("cycle", 12), ("last", -1))
ALONE = {"magazine": 0.22}
BOOST = {"extractor": 1.6, "bolt": 1.5, "carrier": 1.2, "magazine": 0.75, "follower": 0.8}
FOCUS = (((-10, 2, -45), 40, 90, 1.6), ((0, 66, -168), 14, 26, 1.8), ((0, -88, -168), 40, 60, 1.25))
ROUNDING = {"receiver": 0.3, "small": 0.25, "sight": 0.2, "optic": 0.3, "steel": 0.15, "device": 0.2, "carrier": 0.2, "bolt": 0.14, "furniture": 0.35, "rubber": 0.5, "follower": 0.4, "brass": 0.08, "copper": 0.08, "primer": 0.08, "pin": 0.12, "glass": 0.1}


def _drop(rise):
    return -d.place(rise)[1] / 1000


# How the renderer finds the squeeze of a spring: the travel of one part along an axis of another, from slack to full.
_slack = _drop(-d.mag.follower_empty_rise) + d.mag.origin[1] / 1000
SPRINGS = {
    "buffer_spring": {"part": "buffer", "on": "frame", "axis": [0, 0, 1], "from": 0.0, "to": -d.SPEC["buffer"]["travel"]},
    "piston_spring": {"part": "piston", "on": "frame", "axis": [0, 0, 1], "from": 0.0, "to": -d.SPEC["piston"]["travel"]},
    "mag_spring": {"part": "follower", "on": "magazine", "axis": [0, -1, 0], "from": _slack, "to": _drop(d.mag.spring_travel - d.mag.follower_empty_rise) + d.mag.origin[1] / 1000},
}

# Second shape of the springs, for the `compress` key, in the order the mechanism lists them.
SQUEEZED = {
    "buffer_spring": lambda: bolt.buffer_spring(1.0),
    "piston_spring": lambda: barrel.piston_spring(1.0),
    "mag_spring": lambda: magazine.spring(1.0),
}
