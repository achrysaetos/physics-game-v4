import sys; import os; H=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,H)
from look import load,SEG; import numpy as np
for f in sys.argv[1:]:
    d,t,b=load(f); w=[(SEG[int(e[12])],round(e[1],2),round(e[13])) for e in d['events'] if e[0]==10]; print('==',f,'wounds',w)
    for p,pid in enumerate(d['people']):
        X=b[:,p,:,:3]; v=np.linalg.norm(np.diff(X,axis=0),axis=2)*240; vm=v.max(1); mv=np.where(vm>0.03)[0]
        h=X[:,0,1]; last=t[mv[-1]+1] if len(mv) else t[0]; dr=np.linalg.norm(X[-1]-X[-240],axis=1).max()*1000
        # hardest change of speed of the hips and head while falling, and jitter once down
        down=np.where(h<h[0]*0.55)[0]; td=t[down[0]] if len(down) else None
        s=f"   {pid}: hips {h[0]:.2f}->{h[-1]:.2f} m, down at {td if td is None else round(td,2)}, last movement over 3 cm/s at {last:.2f} of {t[-1]:.1f} s, drift in last second {dr:.1f} mm, head end {X[-1,5,1]:.2f}, lowest segment {X[-1,:,1].min():.2f}"
        print(s)
