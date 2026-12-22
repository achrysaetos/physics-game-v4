"""Numbers of spec/shotgun.json in millimetres, and the lines that several parts share."""
from mm import Mm, read

SPEC = read("shotgun")

forend, carrier, bolt, lock, barrel, chamber, tube, latch, stop = (Mm(SPEC[k]) for k in ("forend", "carrier", "bolt", "lock", "barrel", "chamber", "tube", "latch", "stop"))
lifter, dog, rail, hammer, sear, trigger, disc = (Mm(SPEC[k]) for k in ("lifter", "dog", "rail", "hammer", "sear", "trigger", "disconnector"))
action_lock, safety, pin, claw, ejector, port, loading, ammo = (Mm(SPEC[k]) for k in ("action_lock", "safety", "firing_pin", "extractor", "ejector", "port", "loading", "cartridge"))
grips = {k: [1000 * x for x in v] for k, v in SPEC["grips"].items() if isinstance(v, list) and not isinstance(v[0], list)}

# Receiver, outside.
WIDE = 17.0
TOP, BELLY = 18.0, -47.5
FRONT, REAR = 14.0, -204.0
# The two bars run between the walls and what stands in the middle.
BAR_IN, BAR_OUT = 12.55, 14.4
BAR_LOW, BAR_HIGH = -27.0, rail.low
ROOM = 14.8  # half width inside, below the bolt
GUIDE = 12.2  # half width where the bolt runs
LEAF = 11.25, 12.2  # arms of the lifter
PRONG = 5.1, 8.5  # posts that stop a shell which comes back out of the tube
BUTT = grips["butt"][2]
grips_front = 1000 * SPEC["grips"]["sights"]["front"][2]
