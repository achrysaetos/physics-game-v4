"""Packs the retargeted clips for the trainer: python train/clips.py clips.npz clips.bin"""
import struct, sys
import numpy as np

z = np.load(sys.argv[1])
with open(sys.argv[2], "wb") as f:
    f.write(struct.pack("<I", len(z.files)))
    for k in z.files:
        assert len(k) <= 24, k
        f.write(struct.pack("<24sI", k.encode(), len(z[k])) + z[k].astype("<f4").tobytes())
