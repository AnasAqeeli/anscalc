import math
from statistics import median
import subprocess as sp
from time import perf_counter

def p95(xs):
    return sorted(xs)[math.ceil(.95*len(xs))-1]/1000

for exe in ['dist/anscalc','dist/AnsCalc-x86_64.AppImage']:
    launches, keys, commits, cancellations = [], [], [], []
    for _ in range(31):
        start = perf_counter()
        with sp.Popen(['timeout','8',exe,'--benchmark'],stdout=sp.PIPE,text=True) as p:
            ready = p.stdout.readline().split()
            launches.append((perf_counter()-start)*1000)
            assert ready and ready[0]=='READY', ready
            for i in range(4):
                name, dispatch, frame = p.stdout.readline().split()
                assert name=='KEY'
                keys.append(int(frame))
            commits.append(int(dispatch))
            cancellations.append(int(p.stdout.readline().split()[1]))
            assert p.wait()==0
    print(exe,'scale',ready[1],'ms first/warm median/key snapshot p95/commit p95/cancel snapshot p95',
          launches[0],median(launches[1:]),p95(keys),p95(commits),p95(cancellations))
