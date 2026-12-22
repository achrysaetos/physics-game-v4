"""Which solids make up each node of the model, and the point each node turns about."""
import action
import barrel
import cartridge
import dims as d
import furniture
import kit
import lock
import magazine
import receiver

kit.HAIR = 0.02  # texels are 0.2 mm here, so slightly thicker triangles still show as rows of odd pixels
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
    return ORIGIN.get(name, ZERO), 0.0


NODES = {
    "frame": lambda: ([receiver.body(), receiver.screws(), receiver.pins(), receiver.plate(), receiver.tube(), furniture.stock(), furniture.pad()], ZERO),
    "barrel": lambda: (barrel.barrel(), ZERO),
    "forend": lambda: (action.forend(), ZERO),
    "carrier": lambda: (action.carrier(), ZERO),
    "bolt": lambda: (action.bolt(), ZERO),
    "lock_block": lambda: (action.block(), ORIGIN["lock_block"]),
    "firing_pin": lambda: (action.firing_pin(), ZERO),
    "extractor": lambda: (action.extractor(), ORIGIN["extractor"]),
    "ejector": lambda: (action.ejector(), ORIGIN["ejector"]),
    "lifter": lambda: (lock.lifter(), ORIGIN["lifter"]),
    "lifter_dog": lambda: (lock.dog(), ORIGIN["lifter_dog"]),
    "shell_latch": lambda: (lock.shell_latch(), ORIGIN["shell_latch"]),
    "shell_stop": lambda: (lock.shell_stop(), ORIGIN["shell_stop"]),
    "hammer": lambda: (lock.hammer(), ZERO),
    "sear": lambda: (lock.sear(), ZERO),
    "trigger": lambda: (lock.trigger(), ZERO),
    "disconnector": lambda: (lock.link(), ZERO),
    "action_lock": lambda: (lock.action_lock(), ORIGIN["action_lock"]),
    "safety": lambda: (lock.safety(), [1000 * x for x in d.SPEC["safety"]["at"]]),
    "follower": lambda: (magazine.follower(), ZERO),
    "mag_spring": lambda: (magazine.spring(), ZERO),
}

ROUNDS_FILE = "round12"
ROUND = {"live": ("round_12ga_live", cartridge.live), "empty": ("round_12ga_empty", cartridge.empty), "bullet": ("round_12ga_wad", cartridge.wad)}

# Texture: moments that show every face worth painting, parts also seen by themselves, and where detail goes.
SEEN = (("cycle", 0), ("cycle", 230), ("load", 60))
ALONE = {}
BOOST = {"extractor": 1.2, "follower": 0.8}
FOCUS = (((-12, 2, -45), 45, 95, 1.6), ((0, -60, -120), 40, 80, 1.3), ((0, -45, -40), 35, 70, 1.3))
ROUNDING = {"blued": 0.3, "steel": 0.15, "bar": 0.2, "bolt": 0.16, "carrier": 0.2, "stamped": 0.14, "small": 0.22, "trigger": 0.3, "plate": 0.35, "walnut": 0.4, "rubber": 0.5, "pin": 0.12, "brass": 0.1, "cup": 0.08, "primer": 0.08, "hull": 0.15, "wad": 0.2, "follower": 0.4, "bead": 0.1, "red": 0.05}

# How the renderer finds the squeeze of a spring: the travel of one part along an axis of another, from slack to full.
_t = d.tube
SPRINGS = {
    "mag_spring": {"part": "follower", "on": "frame", "axis": [0, 0, 1], "from": _t.follower_z / 1000, "to": (_t.z_end - _t.solid - _t.follower_length) / 1000},
}

# Second shape of the spring, for the `compress` key.
SQUEEZED = {"mag_spring": lambda: magazine.spring(1.0)}
