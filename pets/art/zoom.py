import numpy as np,cv2,sys
from rig import on
rows=[]
for w in('dog','cat'):
    L=[('air',i) for i in(0,2,4,6,8)]+[('run',0)]
    z=np.load(w+'.npz');rows.append(np.hstack([on(z[n][i].astype(np.float32)) for n,i in L]))
v=np.vstack(rows);cv2.imwrite('z.png',cv2.resize(v,None,fx=1.5,fy=1.5,interpolation=cv2.INTER_NEAREST))
