import sys,json,numpy as np
for a in sys.argv[1:]:
    f,x,y,z=a.split(','); T=np.array([float(x),float(y),float(z)]); d=json.load(open(f))
    for m in [e for e in d['events'] if e[0]==4]:
        mp=np.array(m[6:9]); h=[e for e in d['events'] if e[0]==6 and e[1]>m[1]][0]; u=np.array(h[6:9])-mp; u/=np.linalg.norm(u); v=T-mp; L=np.linalg.norm(v); w=v/L
        up=np.degrees(np.arcsin(u[1])-np.arcsin(w[1])); side=np.degrees(np.arctan2(u[2],u[0])-np.arctan2(w[2],w[0]))
        print(f"{f.split('/')[-1]:14s} target {T} {L:.1f} m: shot at {m[1]:.2f}s went {up:+.2f} deg up ({np.tan(np.radians(up))*L*100:+.0f} cm), {side:+.2f} deg to his right ({np.tan(np.radians(side))*L*100:+.0f} cm)")
