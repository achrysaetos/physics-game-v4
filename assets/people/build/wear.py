"""Bodies in motion for the drape: posed skin plus boots as distance fields."""
import numpy as np
import body as B
import fit
import drape as D
import boots as Bt


class Wearer:
    def __init__(self, form, lo, hi, boots=True, h=0.005):
        self.form, self.lo, self.hi, self.h = form, lo, hi, h
        self.boot = Bt.solid(form) if boots else None
        self.extra, self.solids = [], []

    def field(self, rotations=None):
        """`rotations` {MakeHuman bone: world rotation}; None is the rest pose."""
        F = self.form.F
        v = F["v"] if not rotations else B.pose(F["v"], rotations)
        f = D.Field(self.lo, self.hi, self.h).add(v[:B.N_BODY], fit.TRIS)
        if self.boot:
            for S, sx in (("L", 1), ("R", -1)):
                b, t = self.boot
                b = b * [sx, 1, 1]
                if rotations:
                    b = self.carry(b, f"foot.{S}", rotations)
                f.add(b, t)
        for v2, t2 in self.solids:
            f.add(v2, t2)
        for v2, t2 in self.extra:
            f.add(v2, t2, closed=False, offset=0.0015)
        y = (f.o[1] + f.h * np.arange(f.n[1])).astype(np.float32)
        f.d = np.minimum(f.d, np.broadcast_to(y[None, :, None], tuple(f.n)).ravel()).astype(np.float32)
        return f

    def carry(self, pts, bone, rotations):
        r = self.form.F["rig"]
        chain, n = [], bone
        while n:
            chain.append(n)
            n = r[n][0]
        R, t = np.eye(3), np.zeros(3)
        for n in reversed(chain):
            R2 = rotations.get(n, np.eye(3)) @ R
            p = R @ r[n][1] + t
            R, t = R2, p - R2 @ r[n][1]
        return pts @ R.T + t


def ease(k, n):
    u = k / n
    return u * u * (3 - 2 * u)


def leg_pose(l_hip, l_knee, r_hip, r_knee, a=1.0):
    d = np.radians(a)
    X = [1, 0, 0]
    return {"upperleg01.L": B.rot(X, -l_hip * d), "lowerleg01.L": B.rot(X, l_knee * d),
            "upperleg01.R": B.rot(X, -r_hip * d), "lowerleg01.R": B.rot(X, r_knee * d)}


def arm_pose(form, forward, bend, drop):
    """Degrees: upper arms swung forward about the vertical, elbows bent, arms lowered toward the sides."""
    d, R = np.pi / 180, {}
    for s, S, sx in (("l", "L", 1), ("r", "R", -1)):
        up, fo = form.J[f"farm_{s}"] - form.J[f"uarm_{s}"], form.J[f"hand_{s}"] - form.J[f"farm_{s}"]
        hinge = np.cross(up, fo)
        U = B.rot([0, 0, 1], -sx * drop * d) @ B.rot([0, 1, 0], -sx * forward * d)
        R[f"upperarm01.{S}"] = U
        R[f"lowerarm01.{S}"] = U @ B.rot(hinge, bend * d) @ U.T
    return R


def move(sim, wearer, pose, a, b, steps, frames=2, **kw):
    """Walk the body from pose parameters a to b, the cloth following."""
    for k in range(1, steps + 1):
        u = ease(k, steps)
        sim.run(wearer.field(pose(*[x + (y - x) * u for x, y in zip(a, b)])), frames, **kw)
