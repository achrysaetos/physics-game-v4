# Slip of loaded feet from the simulation's own slide events: per 1/240 s the force-weighted mean slip speed of a foot's contact points; slower than 0.04 m/s is noise. Counts only while the foot carries over 150 N.
import sys,io,numpy as np
from collections import defaultdict
from look import load,SEG
def one(f):
    d,t,b=load(f); T=defaultdict(lambda:[0.,0.]); o=io.StringIO(); print('==',f.split('/')[-1],file=o)
    for e in d['events']:
        if e[0]!=2 or e[1]<t[0]: continue
        k=min(len(t)-1,np.searchsorted(t,e[1])); p=np.array(e[6:9]); c=[(np.linalg.norm(b[k,w,SEG.index(s),:3]-p),w,s[-1]) for w in range(b.shape[1]) for s in ('foot_l','foot_r','toes_l','toes_r')]; q=min(c)
        if q[0]>0.2 or p[1]>b[k,q[1],0,1]-0.3: continue
        a=T[(q[1],q[2],int(e[1]*240))]; a[0]+=e[12]; a[1]+=e[12]*e[13]
    S_=defaultdict(list)
    for (w,s,k),(n,nv) in sorted(T.items()):
        if n<150 or nv/n<0.04: continue
        r=S_[(w,s)]
        if r and k-r[-1][1]<=5: r[-1][1]=k; r[-1][2]+=nv/n/240; r[-1][3]=max(r[-1][3],n)
        else: r.append([k,k,nv/n/240,n])
    for (w,s),r in sorted(S_.items()):
        r.sort(key=lambda x:-x[2]); big=[x for x in r if x[2]>0.015]
        print('  ',d['people'][w],s,f'{len(big)} slips over 1.5 cm;',[f'{x[2]*100:.1f} cm at {x[0]/240:.2f}-{x[1]/240:.2f}s, up to {x[3]:.0f} N' for x in big[:4]],file=o)
    return o.getvalue()
for f in sys.argv[1:]: sys.stdout.write(one(f))
