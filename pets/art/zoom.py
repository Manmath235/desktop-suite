import numpy as np,cv2,sys
from rig import on
rows=[]
for w,L in(('dog',[('leap',0),('tuck',0),('paw',5),('swat',4),('sit',9),('sleep',3)]),('cat',[('leap',0),('tuck',0),('paw',5),('swat',4),('sit',9),('sleep',3)])):
    z=np.load(w+'.npz');rows.append(np.hstack([on(z[n][i].astype(np.float32)) for n,i in L]))
v=np.vstack(rows);cv2.imwrite('z.png',cv2.resize(v,None,fx=1.5,fy=1.5,interpolation=cv2.INTER_NEAREST))
