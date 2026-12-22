import json,sys,numpy as np
import os; H=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,H); from look import qrot
P=[x['node'] for x in json.load(open(H+'/../../spec/pistol.json'))['parts']]; N=['frame']+P
d=json.load(open(sys.argv[1])); t=np.array([f['t'] for f in d['frames']]); G=[]
for f in d['frames']:
    g=f['guns']; n=int(g[1]); G.append(np.array(g[2:2+n*7]).reshape(n,7))
G=np.array(G); print('parts',G.shape)
inv=lambda q:q*np.array([-1,-1,-1,1])
def rel(k): 
    i=N.index(k); return np.array([qrot(inv(g[0,3:]),g[i,:3]-g[0,:3]) for g in G])
sl=rel('slide'); z=(sl[:,2]-sl[200:210,2].mean())*1000; st=rel('slide_stop'); hm=rel('hammer'); 
mz=[e[1] for e in d['events'] if e[0]==4]; print('shots',len(mz))
fr=np.array([g[0,3:] for g in G]); fwd=np.array([qrot(q,np.array([0,0,1.])) for q in fr]); pit=np.degrees(np.arcsin(fwd[:,1])); yaw=np.degrees(np.arctan2(fwd[:,2],fwd[:,0]))
for k,m in enumerate(mz):
    a=np.searchsorted(t,m); e=min(len(t)-1,a+300); w=z[a:e]; back=w.min(); ib=w.argmin(); home=np.where(w[ib:]>-0.5)[0]; rise=pit[a:a+200]-pit[a-1]
    ej=[x for x in d['events'] if x[0]==5 and m<=x[1]<m+0.2]
    print(f"{k+1:2d} at {m:.3f}s slide back {-back:.1f} mm after {ib} ms, home after {ib+home[0] if len(home) else 'never (stays %.1f mm back)'%(-z[-1])} ms; muzzle up {rise.max():.1f} deg after {rise.argmax()} ms, after 200 ms {rise[-1]:+.1f} deg, sideways {yaw[a+int(rise.argmax())]-yaw[a-1]:+.1f}")
print('contacts after last shot:',[ (round((x[1]-mz[-1])*1000,1),int(x[15])) for x in d['events'] if x[0]==5 and x[1]>mz[-1]][:40])
print('empty rounds',len([1 for i in range(0,len(d['frames'][-1]['rounds']),9) if d['frames'][-1]['rounds'][i]==1]))
