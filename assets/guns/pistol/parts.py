"""Which solids make up each node of the model, and the point each node turns about."""
import math

import action
import barrel
import dims as d
import frame
import magazine
import slide

ORIGIN = {p["id"]: [1000 * x for x in p["origin"]] for p in d.SPEC["parts"] if "origin" in p}


def node(name):
    """Solids of a node, placed so its reference point is at 0 and its rest pose needs no turn."""
    solids, at = NODES[name]()
    flat = []
    for s in solids:
        flat += s if isinstance(s, list) else [s]
    return [s.moved(-at[0], -at[1], -at[2]) for s in flat]


def rest(name):
    """Where a node stands in the file, (mm, turn about x), so it opens as a whole gun."""
    if name == "strut":
        (z, y), way = d.strut_pin(0), d.strut_way(0)
        return (0, d.hammer.pivot[1] + y, d.hammer.pivot[2] + z), -math.pi / 2 - way
    if name == "follower":
        y, z = magazine.follower_at()
        return (0, y, z), -d.TILT
    return ORIGIN.get(name, ZERO), 0.0


ZERO = (0, 0, 0)
NODES = {
    "frame": lambda: ([frame.frame(), frame.grips(), frame.fixings()], ZERO),
    "slide": lambda: ([slide.slide(), *slide.sights(), slide.extractor()[1]], ZERO),
    "barrel": lambda: ([barrel.barrel()], ZERO),
    "recoil_spring": lambda: ([barrel.recoil_spring()], ORIGIN["recoil_spring"]),
    "guide_rod": lambda: ([barrel.guide_rod()], ORIGIN["guide_rod"]),
    "hammer": lambda: ([action.hammer()], ORIGIN["hammer"]),
    "strut": lambda: (list(action.strut()), ZERO),
    "sear": lambda: ([action.sear()], ORIGIN["sear"]),
    "disconnector": lambda: ([action.disconnector()], ORIGIN["disconnector"]),
    "trigger": lambda: ([action.trigger()], ORIGIN["trigger"]),
    "trigger_bar": lambda: ([action.trigger_bar()], ORIGIN["trigger_bar"]),
    "firing_pin": lambda: ([slide.firing_pin()], ZERO),
    "extractor": lambda: ([slide.extractor()[0]], ORIGIN["extractor"]),
    "ejector": lambda: ([action.eject()], ORIGIN["ejector"]),
    "slide_stop": lambda: ([action.slide_stop()], ORIGIN["slide_stop"]),
    "decocker": lambda: ([action.decocker()], ORIGIN["decocker"]),
    "mag_catch": lambda: ([action.mag_catch()], ORIGIN["mag_catch"]),
    "magazine": lambda: ([magazine.body(), magazine.base()], ORIGIN["magazine"]),
    "follower": lambda: ([magazine.follower()], ZERO),
    "mag_spring": lambda: ([magazine.mag_spring()], ORIGIN["mag_spring"]),
}

# Second shape of the two springs, for the `compress` key.
SQUEEZED = {
    "recoil_spring": lambda: barrel.recoil_spring(1.0),
    "mag_spring": lambda: magazine.spring(1.0),
}
