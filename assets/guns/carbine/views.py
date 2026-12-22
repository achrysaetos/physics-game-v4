"""Where to look at the carbine: scene, frame, turn of the gun in the room, eye/target/width in mm and gun axes, size."""

WIDE, CLOSE = (1600, 900), (1200, 800)

VIEWS = {
    "right": ("cycle", 0, 45, "-900_150_120/0_-40_-10/560", WIDE),
    "left": ("cycle", 0, 135, "900_150_60/0_-40_-10/560", WIDE),
    "port": ("cycle", 9, 45, "-230_120_90/-8_4_-20/120", CLOSE),
    "locked": ("last", 58, 45, "-230_140_90/-8_0_-30/140", CLOSE),
    "controls": ("cycle", 0, 135, "260_40_-60/10_-40_-110/130", CLOSE),
    "well": ("cycle", 0, 135, "300_-20_60/10_-40_-40/120", CLOSE),
    "grip": ("cycle", 0, 45, "-330_-40_-190/-10_-85_-150/170", CLOSE),
    "muzzle": ("cycle", 0, 45, "-260_80_460/0_0_330/220", CLOSE),
    "sight": ("cycle", 0, 135, "200_170_-330/0_45_-90/190", CLOSE),
    "stock": ("cycle", 0, 45, "-420_120_-420/0_-20_-350/260", CLOSE),
    "magazine": ("cycle", 0, 45, "-300_-90_160/0_-110_10/190", CLOSE),
    "open": ("cycle", 14, 45, "-190_60_60/-8_2_-30/90", CLOSE),
    "behind": ("cycle", 0, 45, "-330_190_-420/0_10_-150/240", CLOSE),
    "under": ("cycle", 0, 45, "-300_-380_120/0_-40_-40/330", CLOSE),
    "aim": ("cycle", 0, 90, "0_66.5_-300/0_66.5_0/60", CLOSE),
}

STRIPS = {
    "1ms": ("cycle", 0, 79, 45, "-420_190_90/0_0_-30/230", (480, 320)),
    "017ms": ("fine", 36, 155, 45, "-230_120_90/-8_4_-30/130", (480, 320)),
}
