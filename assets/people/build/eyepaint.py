"""Eye texture: a photographic iris recoloured, on a sclera with veins, warm corners and shade under the upper lid."""
import numpy as np
import atlas as A

PHOTO = "/tmp/dl/people/mh/sys/eyes/materials/bluegreen_eye.png"
CENTRE, RADIUS = (300.4, 718.3), 114.0     # iris in the photograph, pixels


def paint(colour=(0.16, 0.085, 0.04), inner=None, size=512, pupil=.36, bloodshot=.4, seed=3):
    """`colour` is the linear mean of the iris. Iris radius is a quarter of the tile, matching eyes.ball."""
    im = A.load(PHOTO, lin=True)[..., :3]
    y, x = np.mgrid[0:size, 0:size]
    u, v = (x + .5) / size - .5, (y + .5) / size - .5
    r = np.hypot(u, v) / .25
    a = np.arctan2(v, u)
    # the photograph's pupil is .30 of the iris; stretch the stroma to the wanted pupil
    rp = np.where(r < 1, .30 + (np.maximum(r, pupil) - pupil) / (1 - pupil) * .70, r)
    rp = np.where(r < pupil, r / pupil * .30, rp)
    px, py = CENTRE[0] + rp * RADIUS * np.cos(a), CENTRE[1] + rp * RADIUS * np.sin(a)
    src = A.sample(im, np.clip(px, 60, 540), np.clip(py, 480, 960))
    lum = src @ [.3, .55, .15]
    ring = (r > pupil * 1.1) & (r < .95)
    rel = np.clip(lum / lum[ring].mean(), 0, 2.4) ** .8
    c0 = np.asarray(colour)
    c1 = np.asarray(inner) if inner is not None else c0 * [1.5, 1.25, .9]
    t = np.clip((r - pupil) / .28, 0, 1)[..., None]
    iris = (c1 * (1 - t) + c0 * t) * rel[..., None]
    iris *= (1 - .75 * np.clip((r - .82) / .18, 0, 1) ** 1.5)[..., None]
    iris *= np.clip((r - pupil) / .035, 0, 1)[..., None] ** .7
    p = np.stack([u, v, 0 * u], -1)
    sclera = np.ones(r.shape + (3,)) * [.62, .56, .52]
    edge = np.clip((r - 1.0) / .9, 0, 1)[..., None]
    sclera = sclera * (1 - edge * [.10, .30, .32])
    w = u + .018 * A.noise(p, 14, seed, 3), v + .018 * A.noise(p, 14, seed + 1, 3)
    ang = np.arctan2(w[1], w[0]) * 7 + 1.1 * A.noise(p, 9, seed + 2, 3)
    vein = np.exp(-(np.sin(ang) / .05) ** 2) * np.clip(A.noise(p, 11, seed + 4, 2) + .25, 0, 1) * np.clip((r - 1.12) / .55, 0, 1)
    vein += .7 * np.exp(-(A.noise(p, 22, seed + 5, 3) / .03) ** 2) * np.clip((r - 1.2) / .6, 0, 1) * np.clip(A.noise(p, 8, seed + 6, 1), 0, 1)
    sclera = sclera * np.exp(-bloodshot * np.clip(vein, 0, 1.2)[..., None] * [.12, .95, .9])
    m = np.clip((r - .965) / .075, 0, 1)
    m = (m * m * (3 - 2 * m))[..., None]
    out = iris * (1 - m) + sclera * m
    # the upper lid and its lashes keep the top of the ball in shade
    out = out * (1 - .62 * np.clip((-v / .25 - .22) / .55, 0, 1) ** .8 - .20 * np.clip((v / .25 - .55) / .4, 0, 1))[..., None]
    return A.srgb(np.clip(out, .0015, 1))
