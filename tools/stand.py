#!/usr/bin/env python3
"""Who stays up while handling the pistol, over three people and four targets, and how steady the muzzle is.

    cd sim && cargo build --profile quick --example shoot && python3 ../tools/stand.py BRAIN=1 BRAIN=0

Each argument is a set of environment settings for examples/shoot.rs. DRILL picks the drill (hold), END how long it runs (6 s).
"""
import subprocess,sys,os,csv
from concurrent.futures import ThreadPoolExecutor as T
cases=[(w,t) for w in ["shooter","p01","p02"] for t in ["TX=0","TX=2","TX=-2","TY=1"]]
drill=os.environ.get("DRILL","hold")
def go(a):
    v,(who,t),n=a; f=f"/tmp/st{n}.csv"
    e=dict(os.environ,CSV=f,END=os.environ.get("END","6"),WHO=who,**dict(x.split('=') for x in (v+" "+t).split()))
    subprocess.run(["./target/quick/examples/shoot",drill,"-"],env=e,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    r=[(float(x['t']),float(x['yaw']),float(x['pitch']),float(x['com_y']),float(x['foot_l'])) for x in csv.DictReader(open(f))]
    os.remove(f)
    down=next((x[0] for x in r if x[3]<0.75),None)
    s=[x for x in r if x[0]>2.5 and (down is None or x[0]<down-0.6)]
    m=lambda k: (sum(x[k]**2 for x in s)/max(len(s),1))**.5
    return down,m(1),m(2)
for v in sys.argv[1:]:
    with T(4) as ex: o=list(ex.map(go,[(v,c,i) for i,c in enumerate(cases)]))
    up=[x for x in o if x[0] is None]
    print(f"{v:30s} stood {len(up)}/{len(o)}  rms yaw {sum(x[1] for x in up)/max(len(up),1):.2f} pitch {sum(x[2] for x in up)/max(len(up),1):.2f}  falls at",[round(x[0],1) for x in o if x[0]])
