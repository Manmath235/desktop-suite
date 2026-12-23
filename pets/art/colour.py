import numpy as np,cv2
from cut import cut
RAMP={ # shadow, dark, stripe, base, light
'grey':['2b2f3a','4a5163','6b7489','a3adbf','c9d1de'],
'black':['0f1118','1c202b','2a303e','3d4557','5a6478'],
'cream':['7a5a48','b08a6c','cfa986','f0d9b8','fdf0d8'],
'orange':None,
'brown':['2c1710','4a2718','6b3a22','8f5430','b87848'],
'golden':['6b4312','a06a1c','cf9432','f0c45c','ffe08e'],
'blacktan':['101014','1c1c22','28282f','3a3a42','565660']}
hexs=lambda h:np.array([int(h[i:i+2],16) for i in(4,2,0)],np.float32)
def recolour(col,ramp,keep):
    """The orange fur in other colours; keep: where nothing changes (eyes, mouth)."""
    if RAMP[ramp] is None:return col
    hsv=cv2.cvtColor(np.clip(col,0,255).astype(np.uint8),cv2.COLOR_BGR2HSV).astype(np.float32);h,s,v=hsv[...,0],hsv[...,1],hsv[...,2]
    r=lambda a,b,x:np.clip((x-a)/(b-a),0,1)
    hue=r(5,8,h)*r(32,27,h);m=hue*np.maximum(r(75,125,s),r(150,90,v)*r(40,80,s))*r(38,60,v)*(1-keep)
    L=col@np.array([.114,.587,.299],np.float32);xs=[60,95,128,176,205];c=np.stack([np.interp(L,xs,[hexs(q)[i] for q in RAMP[ramp]]) for i in range(3)],-1)
    return (col*(1-m[...,None])+c*m[...,None]).astype(np.float32)
def keep(name,sh):
    from rig import D,E,P
    d=D[name];k=np.zeros(sh,np.float32)
    for c,(rx,ry) in d['eyes']:k=np.maximum(k,E(sh,c,(rx-5,ry-5)))
    ears={'dogS':[[(112,52),(135,55),(160,80),(180,112),(176,122),(160,135),(150,162),(136,164),(124,140),(108,118),(108,68)],[(360,46),(376,50),(384,75),(384,120),(374,142),(362,142),(345,125),(326,116),(328,92),(345,62)]],
     'dogW':[[(195,54),(220,56),(245,80),(262,118),(250,132),(232,150),(214,166),(202,150),(190,120),(188,75)],[(424,42),(444,42),(454,75),(452,125),(440,138),(424,128),(402,114),(404,85),(414,62)]]}
    for e in ears.get(name,[]):k=np.maximum(k,P(sh,e))
    nx,ny=d['nose'];cat='cat' in name
    return np.maximum(k,E(sh,(nx,ny+(20 if cat else 40)),(52,30) if cat else (56,62)))
if __name__=='__main__':
    import sys
    rows=[]
    for n,rs in(('catS',['grey','black','cream','orange']),('dogS',['orange','brown','golden','blacktan'])):
        col,al=cut(n);row=[]
        for r in rs:
            c=recolour(col,r,keep(n,al.shape));cv=np.zeros((620,520,3),np.float32)+np.array([236,231,226]);h,w=al.shape;y,x=600-h,(520-w)//2;q=cv[y:y+h,x:x+w];q[:]=c*al[...,None]+q*(1-al[...,None]);row.append(cv)
        rows.append(np.hstack(row))
    im=np.vstack(rows).astype(np.uint8)
    im=cv2.resize(im,None,fx=.8,fy=.8,interpolation=cv2.INTER_AREA);w=int(520*.8);h=int(620*.8)
    for j,names in enumerate((['A  Grey tabby','B  Black','C  Cream','D  Orange (yours)'],['1  Orange (yours)','2  Brown','3  Golden','4  Black'])):
        for i,t in enumerate(names):cv2.putText(im,t,(i*w+14,j*h+26),cv2.FONT_HERSHEY_DUPLEX,.7,(60,45,40),2,cv2.LINE_AA)
    cv2.imwrite('colours.png',im)
