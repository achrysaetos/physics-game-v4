"""Barrel with the hood that the bolt locks into, the lug that holds it to the tube, and the bead."""
import math

import dims as d
from kit import box, hull, lathe, outline, prism, rod

B, C, T, K = d.barrel, d.chamber, d.tube, d.lock
HOOD = 15.3  # top of the hood


def barrel():
    out = [(C.funnel_z, 13.4), (C.funnel_z + 0.4, 13.85), (d.FRONT + 1.6, 13.85), (d.FRONT + 2.2, 13.4), (62, 13.2), (92, 12.3), (150, 11.4), (240, 10.95), (B.length - 0.9, 10.6), (B.length, 9.9)]
    s = lathe("z", out, n=112)
    hood = prism("z", outline([(7.3, 12.2), (7.3, HOOD, 0.8), (-7.3, HOOD, 0.8), (-7.3, 12.2)], 3), -47.0, d.FRONT - 2, 0.2)
    s = s + [hood, lug()]
    cuts = [lathe("z", [(-60, 0), (-60, C.r_funnel), (C.funnel_z, C.r_funnel), (0.0, 11.45), (C.ledge_z, 11.4), (C.ledge_z, C.r_mouth), (C.z_end, C.r_front), (C.z_end + 18, B.bore_r), (B.length - 1.4, B.bore_r), (B.length + 0.1, B.bore_r + 0.9), (B.length + 0.1, 0)], n=112)]
    # Notch for the block, way of the claw.
    cuts.append(box(-5.8, 5.8, 9, 20, K.z - 5.1, K.z + 5.3))
    cuts.append(box(-16, -9.4, -3.95, 3.95, -10, 4.7))
    # The bead stands on a low ramp, as high as the line over the receiver asks.
    f = d.grips_front
    ramp = prism("x", outline([(f - 7.5, 9.6), (f - 2.6, 14.3, 1.2), (f + 2.4, 14.3, 0.8), (f + 3.4, 9.6)], 5), -2.1, 2.1, 0.5)
    bead = lathe("y", [(13.0, 0), (13.0, 1.0), (14.55, 1.0), (14.7, 1.3), (15.2, 1.62), (15.8, 1.75), (16.6, 1.55), (17.2, 0.95), (17.5, 0)], (0, f), 32)
    s = s - cuts + ramp
    return s.paint("blued"), bead.paint("bead")


def lug():
    """Ring round the tube with a web up to the barrel."""
    y = T.y
    a = 15.3
    web = hull([(a * math.cos(t), y + a * math.sin(t)) for t in [math.pi * i / 24 for i in range(49)]] + [(5.6, -7.0), (-5.6, -7.0)])
    s = prism("z", web, 404.0, 424.2, 0.7)
    return s - [rod("z", (0, y), 12.97, 400, 430, n=80), rod("z", (0, 0), 10.3, 400, 430, n=64)]
