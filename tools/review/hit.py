import sys,json,os
from look import load,SEG; import numpy as np
M=[m['id'] for m in json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../spec/materials.json')))]
for f in sys.argv[1:]:
    d,t,b=load(f); print('==',f.split('/')[-1])
    mz=[e for e in d['events'] if e[0]==4]; 
    for m in mz[:3]:
        mp=np.array(m[6:9]); k=np.searchsorted(t,m[1]+0.026); sh=b[k,-1,SEG.index('uarm_l'),:3] if b.shape[1]<3 else b[k,1,SEG.index('uarm_l'),:3]
        first=[e for e in d['events'] if e[0]==6 and e[1]>m[1]][:3]
        for e in first[:3]:
            h=np.array(e[6:9]); u=(h-mp)/np.linalg.norm(h-mp); miss=np.linalg.norm(np.cross(sh-mp,u)); 
            s=np.dot(sh-mp,u); at=mp+u*s
            print(f"  muzzle {m[1]:.3f}s {np.round(mp,2)}, bullet_hit {e[1]:.3f}s {M[int(e[5])] if 0<=int(e[5])<len(M) else e[5]} at {np.round(h,2)} outcome {int(e[15])}; line passes left shoulder joint by {miss*100:.0f} cm (dx,dy,dz cm {np.round((at-sh)*100,0)})")
    print('   wounds',[(SEG[int(e[12])],round(e[1],3),round(e[13])) for e in d['events'] if e[0]==10])
