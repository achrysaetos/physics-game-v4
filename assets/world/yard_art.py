"""The yard as it is drawn, with the street's own surfaces: writes web/areas/yard/static.glb, whose pictures are those in ../street/tex."""
import os, pickle
import numpy as np
import site_plan as SP, yard, street_art as SA
from site_plan import YARD, YX, YN, BX, PASS
from street_art import LOOKS, GRAIN_V, FIXED, WALLS, GROUND, noise

OUT = os.path.join(SP.SHOP.REPO, 'web', 'areas', 'yard')


class Dirt(SA.Dirt):
    """Green at the foot of walls that never see the sun, oil where vans stood, a dark run to the drain."""
    def __call__(self, P, N, look):
        if look in GROUND:
            t = np.ones((len(P), 3)) * (.80 + .36 * noise(P, 2.2, 1))[:, None]; x, z = P[:, 0], P[:, 2]; wall = np.minimum.reduce([z - YN, PASS[1] - z, YX - x, np.where(z < PASS[0], x - BX, 9)]); t *= 1 - (np.exp(-np.maximum(wall, 0) / .28) * (.35 + .65 * noise(P, .5, 9)))[:, None] * np.array([.55, .40, .62])
            for a, b, r in ((11.6, 1.4, .55), (12.9, 1.9, .35), (11.9, -1.2, .4)): t *= (1 - .45 * np.exp(-(((x - a) ** 2 + (z - b) ** 2) / r ** 2)) * (.4 + .6 * noise(P, .3, 5)))[:, None]
            return t
        Q = P.copy(); Q[:, 1] -= YARD - SP.FOOT; t = super().__call__(Q, N, look)
        if look in WALLS: t *= 1 - (np.exp(-np.maximum(P[:, 1] - YARD, 0) / .45) * noise(P, .6, 4))[:, None] * np.array([.42, .20, .50])
        return t


def build():
    R = yard.build(); m = SA.Art(R, LOOKS, Dirt(R), SA.turned, weigh=lambda P, N: .35 if np.ptp(P, 0).max() > 5 else .7, stained=lambda l: (.04, .10) if l in WALLS else (.05, .14) if l in GROUND else None, upright=GRAIN_V, fixed=FIXED)
    m.rest(soft=lambda s: .005 if s['look'] in ('old_timber', 'stone') else .003 if s['look'] == 'gate_paint' else 0); return m.flush()


if __name__ == '__main__':
    import lightmap, export; g = build().merged(); uv1, density = lightmap.unwrap(g); print(sum(len(x['T']) for x in g.values()), 'triangles, light map', round(density, 1)); os.makedirs(OUT, exist_ok=True); SA.write(g, uv1, os.path.join(OUT, 'static.glb'), '../street/tex/'); os.makedirs('/tmp/world', exist_ok=True); pickle.dump((g, uv1, density), open('/tmp/world/yard.pkl', 'wb'))
