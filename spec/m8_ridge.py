"""Original procedural ridge study for Orbit. GPL-3.0-only. No image inputs."""
from pathlib import Path
import numpy as np
from PIL import Image

rng = np.random.default_rng(642)
w,h = 2144,432
x = np.arange(w)/8
v = np.arange(h)[:,None]/8
gray = np.full((h,w),21.)
for peaks, strength in [([(0,42),(40,27),(66,39),(99,19),(128,37),(195,31),(214,22),(268,44)],.35),
                        ([(0,52),(51,43),(86,27),(100,32),(120,23),(126,24),(150,8),(155,12),(160,12),(182,29),(194,26),(237,46),(268,50)],1.),
                        ([(0,49),(65,40),(76,42),(94,36),(112,42),(148,50),(199,34),(230,41),(268,46)],.22)]:
    line = np.interp(x,*zip(*peaks))
    for step,amp in [(42,1.25),(15,.62),(6,.32),(2,.16)]:
        grid=np.arange(0,w+step,step)
        line+=np.interp(x*8,grid,rng.normal(0,amp,len(grid)))
    depth=v-line
    q=x-.65*(35-v)*np.sign(150-x)+.7*np.sin(v*.5+x*.31)
    face=np.zeros_like(depth)
    for scale,amp in [(9,1),(3,.7),(.95,.55),(.35,.3)]:
        grid=np.arange(-40,310,scale)
        face+=amp*np.interp(q,grid,rng.standard_normal(len(grid)))
    lit=face+np.clip((150-x)/10,-1,1)*.93+(25-v)*.088+rng.normal(0,.42,depth.shape)
    snow=np.clip(lit+.7,0,2)*64+42*np.exp(-np.maximum(depth,0)/2)
    gray=np.where(depth>=0,18+strength*(snow+10)*np.clip((50-v)/24,0,1),gray)
rgb=np.stack([gray,gray,gray+2],axis=-1).astype('uint8')
Image.fromarray(rgb).save(Path('ridge.png'))
