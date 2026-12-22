"""The look of a surface, built up in layers on the texels of one material."""
import math

import numpy as np
from noise import bump, fbm, frame_of, hairlines, mix, step, streaks, value

STEEL = np.array([0.56, 0.545, 0.52], np.float32)
WORN = np.array([0.40, 0.39, 0.375], np.float32)
BLACK = np.array([0.130, 0.131, 0.136], np.float32)
CARBON = np.array([0.020, 0.018, 0.016], np.float32)
DUST = np.array([0.30, 0.27, 0.23], np.float32)


class Skin:
    """`p` in the part's own axes in mm, `n` its normals, `vis` open sky, convexity and closeness from the bake.
    `part` holds a number per texel, `PART` the number of each part by name."""

    PART = {}
    # Lines to a mm that the texels can still show. Noise finer than that turns into stripes, dashes and lone dots.
    FINEST = np.inf

    def __init__(self, p, n, vis, part, seed):
        self.p, self.n, self.part, self.seed = p, n, part, seed
        self.ao, inside, near = vis.T
        self.edge = 1 - step(0.40, 0.82, inside)
        self.pit = 1 - step(0.45, 0.95, near)
        m = len(p)
        self.col = np.zeros((m, 3), np.float32)
        self.rough = np.full(m, 0.5, np.float32)
        self.metal = np.ones(m, np.float32)
        self.h = np.zeros(m, np.float32)
        self.shade = np.ones(m, np.float32)
        self.broad = self.clouds(0.07, 4, seed)
        self.cloud = self.clouds(0.35, 5, seed + 30)
        self.fine = self.clouds(1.9, 4, seed + 20)

    def clouds(self, scale, octaves, seed):
        room = math.log2(max(self.FINEST / scale, 1))
        return fbm(self.p * scale, octaves if room >= octaves else 1 + int(room), seed)

    def named(self, name):
        return self.part == self.PART.get(name, 255)

    def like(self, ending):
        """Texels of every part whose name ends so."""
        return np.isin(self.part, [i for n, i in self.PART.items() if n.endswith(ending)])

    def base(self, col, rough, metal=1.0, vary=0.05):
        self.col[:] = np.asarray(col, np.float32) * (1 + 2 * vary * (self.broad - 0.5) + vary * (self.fine - 0.5))[:, None]
        self.rough[:] = rough * (1 + 0.22 * (self.broad - 0.5) + 0.16 * (self.cloud - 0.5) + 0.10 * (self.fine - 0.5))
        self.metal[:] = metal

    def lay(self, t, col=None, rough=None, metal=None):
        t = np.clip(t, 0, 1).astype(np.float32)
        if col is not None:
            self.col = mix(self.col, np.asarray(col, np.float32), t)
        if rough is not None:
            self.rough = mix(self.rough, rough, t)
        if metal is not None:
            self.metal = mix(self.metal, metal, t)

    def film(self, amount, col=CARBON, rough=0.60, metal=0.45):
        """Burnt powder and oil: a skin that thickens and thins gently, a little wiped here and there."""
        t = amount * (1 + 0.9 * (self.cloud - 0.5) + 0.5 * (self.broad - 0.5) + 0.35 * (self.fine - 0.5))
        self.lay(np.clip(t, 0, 0.94), col, rough, metal)

    def blast(self, depth=0.004, where=1.0):
        """Skin left by blasting with fine glass bead."""
        self.h += 1.2 * where * depth * (value(self.p * min(6.3, self.FINEST), self.seed + 1) - 0.5 + 0.8 * (value(self.p * 12.1, self.seed + 2) - 0.5) * (self.FINEST > 12))

    def cut(self, axis, pitch, depth, where=1.0):
        """Tool marks as ridges across an axis, uneven as a real cut is."""
        t = self.p @ np.asarray(axis, np.float32)
        drift = value(np.column_stack([t * 0.9, t * 0 + 3.3, t * 0 + self.seed]), self.seed + 3)
        t = t + 0.5 * pitch * (drift - 0.5)
        self.h += where * depth * (np.abs(np.sin(math.pi * t / pitch)) - 0.6) * (0.3 + 1.2 * drift)

    def brush(self, along, depth, where=1.0, across=6.0, length=14.0):
        """Fine lines of a belt or a stone."""
        self.h += 3.0 * where * depth * (streaks(self.p, along, self.seed + 4, across, length) - 0.5)

    def polish(self, along, amount, where=1.0, across=1.2, length=34.0):
        """Lines too shallow for the 8 bits of a normal map. They change only how sharp the shine is."""
        self.rough *= 1 + 2 * amount * where * (streaks(self.p, along, self.seed + 4, across, length, self.FINEST) - 0.5)

    def wear(self, amount, col=WORN, rough=0.22, reach=0.0):
        """Finish rubbed off the outside corners, thin and broken up. `reach` lets it creep in from the corner."""
        nick = 0.55 * min(1, self.FINEST / 7) * (self.fine - 0.5) + 0.8 * (self.cloud - 0.5) + 0.5 * (self.broad - 0.5)
        t = step(0.0, 0.5, self.edge - 0.52 + reach + nick)
        self.lay(t * amount, col, rough, 1.0)

    def scratch(self, along, amount, col=WORN, rough=0.2, depth=0.004, **kw):
        t = hairlines(self.p, self.n, along, self.seed + 40, finest=self.FINEST, **kw)
        self.lay(t * amount, col, rough)
        self.h -= depth * t * np.clip(amount, 0, 1)

    def rub(self, along, amount, col=WORN, rough=0.2, lo=0.45, hi=0.72, **kw):
        """Where another part slides: bright bands that come and go along the way."""
        self.lay(step(lo, hi, streaks(self.p, along, self.seed + 50, finest=self.FINEST, **kw)) * amount, col, rough, 1.0)

    def grime(self, amount, col=CARBON, rough=0.62):
        """Dark dirt that sits in corners and cut letters."""
        t = step(0.15, 1.0, self.pit + 0.35 * (self.fine - 0.5)) * amount
        self.lay(t, col, rough, 0.3)

    def dust(self, amount):
        """A little lint and grit, most of it caught in corners that look up."""
        up = np.clip(0.2 + 0.8 * self.n[:, 1], 0, 1)
        grit = min(5.3, 0.7 * self.FINEST)
        speck = grit / 5.3 * step(0.90, 0.95, value(self.p * grit, self.seed + 60)) * step(0.56, 0.68, fbm(self.p * 0.22, 3, self.seed + 61))
        fibre = hairlines(self.p, self.n, (0.4, 0.2, 1), self.seed + 62, spacing=2.5, length=3.0, slope=1.5, keep=0.93, width=0.03, bend=0.6, finest=self.FINEST)
        film = step(0.3, 1.0, self.pit) * step(0.35, 0.65, self.fine) * 0.5
        self.lay((film + 0.5 * speck + 0.2 * fibre) * up * amount, DUST, 0.9, 0.0)

    def oil(self, amount, where=1.0):
        """Thin oil fills the texture: smoother and a touch darker, gathered in soft patches."""
        t = step(0.40, 0.66, self.broad) * amount * where
        self.lay(t, self.col * 0.90, 0.16 + 0.12 * self.fine)
        self.h *= 1 - 0.6 * np.clip(t, 0, 1)

    def prints(self, spots, amount=1.0):
        """Finger marks: smudged loops of ridges that only change how the surface shines."""
        for (x, y, z), turn, size in spots:
            q = self.p - np.array([x, y, z], np.float32)
            near = np.abs(q[:, 0]) < 3
            u = (q[:, 2] * math.cos(turn) + q[:, 1] * math.sin(turn)) / size
            v = (-q[:, 2] * math.sin(turn) + q[:, 1] * math.cos(turn)) / (size * 1.35)
            r = np.sqrt(u * u + v * v)
            pad = (1 - step(0.55, 1.05, r + 0.8 * (self.cloud - 0.5))) * near * amount
            arch = v * size * 1.35 + 0.16 * (u * size) ** 2 * np.exp(-((v + 0.2) / 0.7) ** 2) + 2.6 * (value(self.p * 0.16, 77) - 0.5)
            ridge = step(-0.3, 0.7, np.sin(2 * math.pi * arch / 0.48)) * step(0.38, 0.60, self.cloud) * step(0.35, 0.6, self.fine)
            self.rough += pad * (0.030 * ridge + 0.030 * self.cloud)
