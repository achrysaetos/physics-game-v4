"""The plan of everything around the shop, in the shop's own axes (metres, Y up, x east, z south), and the tools the areas are laid out with.

The shop stands at the head of a side street that runs straight at the low sun. That is why the sun reaches its windows at all: the houses
opposite are ten metres high and would shade it anywhere else. The light goes on up the passage beside the shop and leaves one blade in the yard.
"""
import math, os, sys
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '..', 'room'))
import layout as SHOP
from layout import Room, quat, qmat, qmul, align_y, bx, cy, SUN_AZ

SHOP.CORE.update(cloth='cloth')

FX = SHOP.WX0                       # the shop front's outer face, and the line of its whole terrace
BX = SHOP.XE + SHOP.PL + SHOP.BR    # outer face of the shop's back wall
SN, SS = SHOP.ZN - SHOP.PL - SHOP.BR, SHOP.ZS + SHOP.PL + SHOP.BR      # outer faces of its side walls
FOOT, ROAD, CROWN = -.02, -.045, .0        # heights of the footway, the channel at the kerb and the crown: a raised crossing, because the walking body falls over a full kerb
KX, FKX, FAR = -9.15, -15.65, -18.3        # near kerb's face, far kerb's face, the building line opposite
KERB = .15
END, FAREND = 14.0, 26.0            # the built street runs this far north and south, and bare ground this far
PASS = (SS, 6.4)                    # the passage south of the shop
YARD = 1.0                          # height of the yard, level with the landing inside the fire door
YX, YN = 15.6, -4.6                 # east and north walls of the yard

AXIS = np.array([-math.cos(math.radians(SUN_AZ)), math.sin(math.radians(SUN_AZ))])      # (x, z) along the side street, towards the sun
OVER = np.array([-AXIS[1], AXIS[0]]) * -1                                                # across it, to the south
SIDE = np.array([FAR, 3.17])        # where its middle meets the building line
HALF, SHALF = 5.1, 2.9              # half its width between houses, and between kerbs
SIDE_END = 15.0


def along(t, w): return SIDE + AXIS * t + OVER * w
def meets(x, w):
    """Where the line at `w` across the side street crosses the plane x."""
    t = (x - SIDE[0] - OVER[0] * w) / AXIS[0]; return along(t, w)


class Face:
    """An upright plane to build a front on: u to the right as one stands before it, y up, d out of the wall."""
    def __init__(self, R, name, at, out, cut=None):
        self.R, self.name, self.cut = R, name, cut; self.o = np.array([at[0], 0, at[1]], float); n = np.array([out[0], 0, out[1]], float); self.n = n / np.linalg.norm(n)
        R.__dict__.setdefault('fronts', {}); self.r = np.cross([0, 1, 0], self.n); self.square = max(abs(self.n)) > .9999; self.q = quat('y', math.degrees(math.atan2(self.n[0], self.n[2])))

    def at(self, u, y, d): return self.o + self.r * u + self.n * d + np.array([0, y, 0])

    def box(self, id, mat, u, y, d, **kw):
        kw.setdefault('cut', self.cut); id = f'{self.name}_{id}'; self.R.fronts[id] = (self, u, y, d)
        if self.square: return self.R.box(id, mat, self.at(u[0], y[0], d[0]), self.at(u[1], y[1], d[1]), **kw)
        if kw.get('grain'): kw['grain'] = (qmat(self.q) @ np.array(SHOP.LONG[{'x': 'x', 'y': 'y', 'z': 'z'}[kw['grain']]])).tolist()
        return self.R.obox(id, mat, (abs(u[1] - u[0]), abs(y[1] - y[0]), abs(d[1] - d[0])), self.at((u[0] + u[1]) / 2, (y[0] + y[1]) / 2, (d[0] + d[1]) / 2), self.q, **kw)

    def pane(self, id, mat, u, y, d, t, **kw):
        kw.setdefault('cut', self.cut); q = quat('y', math.degrees(math.atan2(self.n[0], self.n[2])))
        self.R.pane(f'{self.name}_{id}', mat, self.at((u[0] + u[1]) / 2, (y[0] + y[1]) / 2, d), u[1] - u[0], y[1] - y[0], t, q=q, **kw)

    def wall(self, id, mat, u, y, holes, thick, look, **kw):
        """A wall in rows with one row of equal-topped holes: [(u0, u1)], (y0, y1)."""
        (hs, hy) = holes; k = 0
        def piece(a, b, c, e):
            nonlocal k
            if b - a > 1e-6 and e - c > 1e-6: self.box(f'{id}_{k}', mat, (a, b), (c, e), (-thick, 0), look=look, **kw); k += 1
        if not hs: piece(*u, *y); return
        piece(*u, y[0], hy[0]); piece(*u, hy[1], y[1]); a = u[0]
        for h in sorted(hs): piece(a, h[0], *hy); a = h[1]
        piece(a, u[1], *hy)


def fillet(corner, d0, d1, r, n=7):
    """Points of an arc of radius r that rounds the corner between the directions leaving it."""
    c = np.array(corner, float); d0, d1 = np.array(d0, float), np.array(d1, float); d0 /= np.linalg.norm(d0); d1 /= np.linalg.norm(d1); half = math.acos(np.clip(d0 @ d1, -1, 1)) / 2
    m = c + (d0 + d1) / np.linalg.norm(d0 + d1) * r / math.sin(half); a, b = c + d0 * r / math.tan(half) - m, c + d1 * r / math.tan(half) - m; w = math.acos(np.clip(a @ b / r / r, -1, 1))
    return [m + (a * math.sin((1 - t) * w) + b * math.sin(t * w)) / math.sin(w) for t in np.linspace(0, 1, n)]


def slab(R, id, mat, poly, y0, y1, **kw): return R.prism(id, mat, [tuple(p) for p in poly], 'y', y0, y1, **kw)
