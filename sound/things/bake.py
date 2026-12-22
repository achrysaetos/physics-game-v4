"""bake.py [names…]: works out the named things (all without names) and writes each into sound/data/things.bin.

File: "THG1", u16 count, then per thing, sorted by name:
  u8 length, name, u32 bytes that follow,
  f32 mass, half, com[3], u8 axis, u8 modes, u8 points,
  f32 tail: from_hz, per_hz, grow, shape, gain, eta
  f32 biggest shape value
  modes x (f32 hz, u16 log2 eta, u16 log2 gain), value = 2^(q / 2048 - 20)
  points x (i16 contact or -1, i16 at[3] in half / 16384 from the centre of mass)
  points x modes x i16 shape, biggest = 32767"""
import fcntl
import os
import struct
import sys
import time
import traceback

import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../data/things.bin")


def log16(v):
    return np.clip(np.round((np.log2(np.maximum(v, 1e-9)) + 20) * 2048), 0, 65535).astype("<u2")


def record(m):
    top = float(np.abs(m.phi).max())
    b = struct.pack("<5fBBB", m.mass, m.half, *m.com, m.axis, len(m.hz), len(m.at))
    b += struct.pack("<7f", m.top, m.density, m.grow, m.tail_shape, m.tail_gain, m.tail_eta, top)
    row = np.zeros(len(m.hz), np.dtype([("hz", "<f4"), ("eta", "<u2"), ("gain", "<u2")]))
    row["hz"], row["eta"], row["gain"] = m.hz, log16(m.eta), log16(m.gain)
    at = np.hstack([m.ids[:, None], np.round((m.at - m.com) / m.half * 16384)]).clip(-32768, 32767).astype("<i2")
    return b + row.tobytes() + at.tobytes() + np.round(m.phi / top * 32767).astype("<i2").tobytes()


def read(path=OUT):
    out = {}
    if os.path.exists(path):
        b = open(path, "rb").read()
        o = 6
        for _ in range(struct.unpack_from("<H", b, 4)[0]):
            n = b[o]
            name = b[o + 1:o + 1 + n].decode()
            size, = struct.unpack_from("<I", b, o + 1 + n)
            out[name] = b[o + 5 + n:o + 5 + n + size]
            o += 5 + n + size
    return out


def store(name, body, known):
    """Puts one thing into the file and drops those that the catalogue no longer has."""
    with open("/tmp/things.lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        all_ = {k: v for k, v in read().items() if k in known}
        all_[name] = body
        b = b"THG1" + struct.pack("<H", len(all_))
        for k in sorted(all_):
            b += bytes([len(k)]) + k.encode() + struct.pack("<I", len(all_[k])) + all_[k]
        with open(OUT + ".new", "wb") as f:
            f.write(b)
        os.replace(OUT + ".new", OUT)
    return len(b)


def main():
    import shapes
    from catalogue import THINGS
    names = sys.argv[1:] or sorted(THINGS)
    bad = 0
    for name in names:
        if name not in THINGS:
            print(f"{name}: not in catalogue.py", file=sys.stderr)
            bad += 1
            continue
        t = time.time()
        try:
            m = THINGS[name]().solve().radiate().strikes().tail().breathe()
        except Exception:
            traceback.print_exc()
            print(f"{name}: FAILED", flush=True)
            bad += 1
            continue
        size = store(name, record(m), THINGS)
        os.makedirs(f"{shapes.CACHE}/out", exist_ok=True)
        np.savez_compressed(f"{shapes.CACHE}/out/{name}.npz", hz=m.hz, eta=m.eta, air=m.eta_air, hollow=m.hollow, gain=m.gain, phi=m.phi, at=m.at, nrm=m.nrm,
                            ids=m.ids, mass=m.mass, com=m.com, axis=m.axis, half=m.half, scale=m.scale, inertia=m.inertia,
                            tail=[m.top, m.density, m.grow, m.tail_shape, m.tail_gain, m.tail_eta])
        print(f"{name}: {len(m.x)} nodes, {m.mass * 1e3:.4g} g, density x{m.scale:.3f}, Hz {' '.join(f'{f:.0f}' for f in m.hz[:8])}"
              f", eta {m.eta[0]:.2g}, {time.time() - t:.0f} s; file {size / 1e3:.0f} kB"
              + "".join(f"; air {f:.0f} Hz Q {1 / e:.0f} {abs(p):.3g} Pa/Ns" for f, e, p in m.hollow), flush=True)
    return bad


if __name__ == "__main__":
    sys.exit(main())
