"""Packs fitted clips into one file the gym reads. python pack.py CLIP_DIR OUT.bin [name...]"""
import glob, os, struct, sys
import numpy as np

names = sys.argv[3:] or sorted(os.path.basename(f)[:-4] for f in glob.glob(sys.argv[1] + '/*.npz'))
with open(sys.argv[2], 'wb') as f:
    f.write(b'CLP1' + struct.pack('<I', len(names)))
    for n in names:
        d = np.load(f'{sys.argv[1]}/{n}.npz')
        T = len(d['c'])
        x = np.concatenate([d['root'], d['rot'], d['c'].reshape(T, 63), d['contact'].astype(np.float32)], 1).astype('<f4')
        f.write(struct.pack('<I', len(n)) + n.encode() + struct.pack('<I', T) + x.tobytes())
