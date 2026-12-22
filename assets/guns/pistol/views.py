"""Where to look at the pistol: scene, frame, turn of the gun in the room, eye/target/width in mm and gun axes, size."""

WIDE, CLOSE = (1500, 1000), (1200, 800)

VIEWS = {
    "right": ("cycle", 0, 270, "-900_70_120/0_-46_18/232", WIDE),
    "left": ("cycle", 0, 90, "900_90_60/0_-46_18/232", WIDE),
    "port": ("cycle", 9, 270, "-150_105_85/-5_1_10/62", CLOSE),
    "locked": ("last", 61, 270, "-260_170_60/-5_-5_0/110", CLOSE),
    "belly": ("cycle", 0, 90, "-90_-60_70/-6_-33_17/34", CLOSE),
    "base": ("cycle", 0, 90, "160_-260_-90/0_-118_-74/70", CLOSE),
    "under": ("cycle", 0, 90, "60_-300_160/0_-45_30/130", CLOSE),
    "muzzle": ("cycle", 0, 90, "90_30_330/0_-5_110/46", CLOSE),
    "grip": ("cycle", 0, 270, "-300_-60_-30/-16_-75_-52/70", CLOSE),
    "tang": ("cycle", 0, 270, "-260_150_-330/0_-20_-52/90", CLOSE),
}

STRIPS = {
    "1ms": ("cycle", 0, 59, 45, "-330_190_-60/0_-1_-8/140", (480, 320)),
    "017ms": ("fine", 0, 118, 45, "-150_105_85/-5_1_-8/80", (480, 320)),
}
