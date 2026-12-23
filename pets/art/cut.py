import cv2,numpy as np
import os
SRC=cv2.imread(os.path.join(os.path.dirname(os.path.abspath(__file__)),'reference.png')).astype(np.float32)
BOX=dict(catS=(80,40,560,580,1),catW=(60,690,570,1200,0),dogS=(730,5,1170,580,1),dogW=(640,625,1160,1200,0))
def cut(name):
    x0,y0,x1,y1,fl=BOX[name];a=SRC[y0:y1,x0:x1].copy();a=a[:,::-1].copy() if fl else a
    d=255-a.min(2);soft=(d<26).astype(np.uint8);n,lab=cv2.connectedComponents(soft,connectivity=4)
    ids=(set(lab[0])|set(lab[-1])|set(lab[:,0])|set(lab[:,-1]))-{0};out=np.isin(lab,list(ids))
    n,l2,st,_=cv2.connectedComponentsWithStats((~out).astype(np.uint8),connectivity=8);big=1+np.argmax(st[1:,4])
    keep=l2==big
    for i in range(1,n):
        if i!=big and st[i,4]>12:keep|=l2==i          # broken whiskers
    out=~keep
    rim=(cv2.dilate(out.astype(np.uint8),np.ones((5,5),np.uint8))>0)&~out
    s=a.sum(2);best=np.full(s.shape,1e9,np.float32);c=a.copy()
    for dy in range(-3,4):
        for dx in range(-3,4):
            g=np.roll(np.where(out,1e8,s),(dy,dx),(0,1));q=np.roll(a,(dy,dx),(0,1));m=g<best;best[m]=g[m];c[m]=q[m]
    al=np.where(out,0,np.where(rim,np.clip((765-s)/np.maximum(765-best,60),0,1),1)).astype(np.float32)
    return np.where(rim[...,None],c,a),al
def grid(name,out,s=2,step=20):
    c,al=cut(name);a=(c*al[...,None]+np.array([255,0,255])*(1-al[...,None])).astype(np.uint8);a=cv2.resize(a,None,fx=s,fy=s,interpolation=cv2.INTER_AREA)
    for x in range(0,a.shape[1]//s,step):
        cv2.line(a,(x*s,0),(x*s,a.shape[0]),(255,140,0) if x%100 else (0,0,255),1);cv2.putText(a,str(x),(x*s+1,9),0,.32,(0,0,0),1)
    for y in range(0,a.shape[0]//s,step):
        cv2.line(a,(0,y*s),(a.shape[1],y*s),(255,140,0) if y%100 else (0,0,255),1);cv2.putText(a,str(y),(1,y*s-2),0,.32,(0,0,0),1)
    cv2.imwrite(out,a)
if __name__=='__main__':
    for n in BOX:grid(n,n+'_g.png')
