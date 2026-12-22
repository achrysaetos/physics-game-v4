import json,sys,numpy as np
import os; S=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../spec/people/')
def qrot(q,v): x,y,z,w=q; u=np.array([x,y,z]); return v+2*np.cross(u,np.cross(u,v)+w*v)
def points(pid):
    d=json.load(open(S+pid+'.json')); j=d['joints']; o={}
    for s in 'lr':
        a=np.array(j['foot_'+s]); t=np.array(j['toes_'+s]); tip=np.array(d['tips']['toes_'+s])
        o[s]=dict(heel=('foot_'+s,np.array([a[0],0,a[2]-0.045])-a), ball=('foot_'+s,np.array([t[0],0,t[2]])-a), toe=('toes_'+s,np.array([tip[0],0.0,tip[2]])-t))
    return d,o
SEG='pelvis abdomen thorax chest neck head clav_l uarm_l farm_l hand_l clav_r uarm_r farm_r hand_r thigh_l shank_l foot_l toes_l thigh_r shank_r foot_r toes_r'.split()
def load(f):
    d=json.load(open(f)); t=np.array([x['t'] for x in d['frames']]); b=np.array([x['bones'] for x in d['frames']]).reshape(len(t),len(d['people']),22,7); return d,t,b
def slide(d,t,b,p,down=0.006):
    """longest slip (m) of any foot point while the foot carries: path of the least moving low point per window"""
    _,o=points(d['people'][p]); out=[]
    for s in 'lr':
        P={}
        for k,(seg,off) in o[s].items():
            i=SEG.index(seg); P[k]=np.array([b[n,p,i,:3]+qrot(b[n,p,i,3:],off) for n in range(len(t))])
        names=list(P); lows=np.array([P[k][:,1] for k in names]); base=np.percentile(lows.min(0),5)
        vel=np.array([np.r_[0,np.linalg.norm(np.diff(P[k][:,[0,2]],axis=0),axis=1)] for k in names])
        vel[lows-base>down]=np.inf; m=vel.min(0); on=np.isfinite(m); m[~on]=0
        # stance runs
        run=0; st=None; runs=[]
        for n in range(len(t)):
            if on[n]:
                if st is None: st=n; run=0
                run+=m[n] if m[n]>0.0002 else 0   # 0.05 m/s at 240 Hz
            elif st is not None: runs.append((run,t[st],t[n])); st=None
        if st is not None: runs.append((run,t[st],t[-1]))
        runs.sort(reverse=True); out.append((s,[(round(r*100,1),round(a,2),round(e,2)) for r,a,e in runs[:4]]))
    return out
if __name__=='__main__':
    for f in sys.argv[1:]:
        d,t,b=load(f); print('==',f.split('/')[-1],d['hash'])
        for p,pid in enumerate(d['people']):
            h=b[:,p,0,1]; hd=b[:,p,5,1]; print(f"  {pid}: pelvis {h[0]:.2f} low {h.min():.2f} at {t[h.argmin()]:.2f}s end {h[-1]:.2f}; head end {hd[-1]:.2f}; slide cm (path, from, to) {slide(d,t,b,p)}")
