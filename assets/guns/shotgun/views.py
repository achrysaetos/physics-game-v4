"""Where to look at the shotgun: scene, frame, turn of the gun in the room, eye/target/width in mm and gun axes, size."""

WIDE, CLOSE = (1600, 900), (1200, 800)

VIEWS = {
    "right": ("cycle", 0, 45, "-1200_150_60/0_-55_-10/1060", WIDE),
    "left": ("cycle", 0, 135, "1200_150_-20/0_-55_-10/1060", WIDE),
    "port": ("cycle", 0, 45, "-230_70_90/-8_-2_-45/150", CLOSE),
    "open": ("cycle", 200, 45, "-230_90_70/-8_-4_-45/150", CLOSE),
    "loading": ("cycle", 0, 45, "-110_-260_60/0_-40_-60/170", CLOSE),
    "controls": ("cycle", 0, 135, "260_-40_-20/8_-40_-110/170", CLOSE),
    "grip": ("cycle", 0, 45, "-330_60_-330/0_-50_-250/210", CLOSE),
    "butt": ("cycle", 0, 45, "-360_120_-620/0_-90_-430/240", CLOSE),
    "fore": ("cycle", 0, 45, "-330_60_330/0_-26_200/250", CLOSE),
    "muzzle": ("cycle", 0, 45, "-190_70_640/0_-14_430/150", CLOSE),
    "aim": ("cycle", 0, 90, "0_24_-330/0_18_0/70", CLOSE),
    "shells": ("load", 30, 45, "-170_-190_40/0_-52_-50/150", CLOSE),
    "top": ("cycle", 0, 45, "-120_260_-200/0_10_-90/200", CLOSE),
}

STRIPS = {
    "1ms": ("cycle", 96, 355, 45, "-420_120_120/0_-20_0/330", (480, 320)),
    "port": ("cycle", 150, 230, 45, "-230_90_70/-8_-4_-45/160", (480, 320)),
}
