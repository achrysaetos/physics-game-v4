"""Finds the cloth that nobody sees because another garment lies over it: hidden.py ID LOWER UPPER MARGIN REACH, both in metres.

Triangles of LOWER under UPPER, farther than MARGIN from where it ends, go to /tmp/people/soft/ID/LOWER.drop for leaveout.mjs.
Needs the person unpacked (unpack.mjs). For p04: hidden.py p04 top vest .008 .08"""
import sys, numpy as np
from scipy.spatial import cKDTree
pid,lo,up,margin,reach=sys.argv[1],sys.argv[2],sys.argv[3],float(sys.argv[4]),float(sys.argv[5])
d=f'/tmp/people/soft/{pid}'
r=lambda f,t,w: np.fromfile(f'{d}/{f}',t).reshape(-1,w)
v,n,t=r(lo+'.v','<f4',3).astype(float),r(lo+'.n','<f4',3).astype(float),r(lo+'.t','<u4',3)
V,T=r(up+'.v','<f4',3).astype(float),r(up+'.t','<u4',3)
a,e,f=V[T[:,0]],V[T[:,1]]-V[T[:,0]],V[T[:,2]]-V[T[:,0]]
n/=np.maximum(np.linalg.norm(n,axis=1,keepdims=True),1e-9)
def hit(o,d):
    k=np.flatnonzero(np.linalg.norm(mid-o,axis=1)<reach+.10)
    p=np.cross(np.broadcast_to(d,(len(k),3)),f[k]); det=(e[k]*p).sum(1); ok=np.abs(det)>1e-12
    k,p,det=k[ok],p[ok],det[ok]; s=o-a[k]; u=(s*p).sum(1)/det; q=np.cross(s,e[k]); w=(q*d).sum(1)/det; h=(f[k]*q).sum(1)/det
    return ((u>=-1e-3)&(w>=-1e-3)&(u+w<=1.001)&(h>0)&(h<reach)).any()
cover=np.zeros(len(v),bool)
mid=(V[T].min(1)+V[T].max(1))/2; tree=cKDTree(mid)
for i in range(len(v)):
    o=v[i]-n[i]*.012
    k=np.array(tree.query_ball_point(v[i],reach+.10),int)
    if not len(k): continue
    p=np.cross(np.broadcast_to(n[i],(len(k),3)),f[k]); det=(e[k]*p).sum(1); ok=np.abs(det)>1e-12
    k,p,det=k[ok],p[ok],det[ok]; s=o-a[k]; u=(s*p).sum(1)/det; q=np.cross(s,e[k]); w=(q*n[i]).sum(1)/det; h=(f[k]*q).sum(1)/det
    cover[i]=((u>=-1e-3)&(w>=-1e-3)&(u+w<=1.001)&(h>0)&(h<reach)).any()
# the edges of a placket or a pocket face sideways: for them what lies outward from the trunk counts
out=v*[.5,0,1]; out/=np.maximum(np.linalg.norm(out,axis=1,keepdims=True),1e-9)
for i in np.flatnonzero(~cover&((n*out).sum(1)<.8)&(abs(v[:,0])<abs(V[:,0]).max())): cover[i]=hit(v[i]-out[i]*.012,out[i])
tr=cKDTree(v); deep=np.array([cover[i] and cover[tr.query_ball_point(v[i],margin)].all() for i in range(len(v))])
# an island that a ray missed is as hidden as what lies round it
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
_,weld=np.unique(np.round(v,5),axis=0,return_inverse=True); weld=weld.ravel(); m=weld.max()+1
open_=np.zeros(m,bool); open_[weld[~deep]]=True
E=np.r_[weld[t[:,:2]],weld[t[:,1:]],weld[t[:,::2]]]; E=E[open_[E].all(1)]
_,c=connected_components(coo_matrix((np.ones(len(E)),E.T),(m,m)),directed=False)
size=np.bincount(c[open_],minlength=c.max()+1)
P=np.zeros((m,3)); P[weld]=v; isle=np.zeros(m,bool)
for k in np.flatnonzero(size):
    of=(c==k)&open_
    if of.sum()>=200: continue
    at=P[of].mean(0); out=np.array([at[0]*.5,0,at[2]]); out/=np.linalg.norm(out)
    # buttons, pockets and scraps: hidden when the garment above hides their middle and all their corners
    if all(hit(x-out*.012,out) for x in [at,*P[of][::max(1,of.sum()//12)]]): isle|=of; print('island',of.sum(),'points at',at.round(3))
deep|=isle[weld]
drop=deep[t].all(1)
print(pid,lo,'covered',cover.sum(),'deep',deep.sum(),'of',len(v),'dropped triangles',drop.sum(),'of',len(t),'y range',v[deep][:,1].min() if deep.any() else None, v[deep][:,1].max() if deep.any() else None, 'upper y',V[:,1].min(),V[:,1].max())
key=np.sort(t[drop],1); np.savetxt(f'{d}/{lo}.drop',key,'%d')
