"""Packs the retargeted clips for the trainer, one frame for every beat of the controller: python train/clips.py clips.npz clips.bin"""
import struct, sys
import numpy as np

FROM, TO = 60.0, 50.0
z = np.load(sys.argv[1])
with open(sys.argv[2], "wb") as f:
    f.write(struct.pack("<I", len(z.files)))
    for k in z.files:
        assert len(k) <= 24, k
        x = z[k].astype(np.float64)
        for i in range(1, len(x)):
            if x[i, 3:7] @ x[i - 1, 3:7] < 0: x[i, 3:7] *= -1
        t = np.arange(0, (len(x) - 1) / FROM, 1 / TO) * FROM
        i = np.minimum(t.astype(int), len(x) - 2)
        u = (t - i)[:, None]
        y = x[i] * (1 - u) + x[i + 1] * u
        y[:, 3:7] /= np.linalg.norm(y[:, 3:7], axis=1, keepdims=True)
        f.write(struct.pack("<24sI", k.encode(), len(y)) + y.astype("<f4").tobytes())
