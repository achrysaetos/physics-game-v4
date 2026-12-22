"""down.py TRACK.json ...: who ends on the floor, when, how fast and how far from where he stood (the shooter is left out)."""
import sys
from look import load,SEG; import numpy as np
H,P=SEG.index('head'),SEG.index('pelvis'); tot={}
for f in sys.argv[1:]:
    d,t,b=load(f); o=[]
    for i in range(1,b.shape[1]):
        pel=b[:,i,P,1]-(b[0,i,P,1]-0.95); fl=np.where(pel<0.35)[0]
        if len(fl):
            k=fl[0]; v=(pel[k]-pel[k-24])/(t[k]-t[k-24]); mv=np.linalg.norm(b[k,i,P,[0,2]]-b[0,i,P,[0,2]])
            o.append(f"{d['people'][i]} on the floor at {t[k]:.1f} s (hips drop {-v:.1f} m/s, moved {mv:.1f} m, at {np.round(b[k,i,P,[0,2]],1)}; end hips {pel[-1]:.2f} head {b[-1,i,H,1]:.2f})")
    print('/'.join(f.split('/')[-2:]),'|',' | '.join(o) or 'all stand')
