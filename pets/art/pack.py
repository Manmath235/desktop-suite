"""Packs the frames into res/pets.bin: 256 colours a set, each frame cut to size."""
import numpy as np,zlib,struct,json,os
from sklearn.cluster import MiniBatchKMeans
from anim import hearts
from PIL import Image
H=os.path.dirname(os.path.abspath(__file__));os.makedirs(H+'/../res',exist_ok=True)
def pre(a):a=a.astype(np.float32);al=a[...,3:]/255;return np.concatenate([a[...,:3]*al,a[...,3:]],-1)
sets=[]
for n in('cat','dog'):
    z=np.load(f'{H}/{n}.npz');sets.append([f for c in json.load(open(f'{H}/{n}.json')) for f in z[c]])
K=hearts();sets.append([K[k].astype(np.uint8) for k in('heart','z','bang','note','spark')]+[K['ball%d'%i].astype(np.uint8) for i in range(8)])
head=b'';body=b''
for S in sets:
    P=[np.where(pre(f)[...,3:]<10,0,pre(f)) for f in S];px=np.concatenate([p[p[...,3]>0] for p in P]);r=np.random.default_rng(1);u=px[r.integers(0,len(px),60000)]
    km=MiniBatchKMeans(min(255,len(np.unique(px.round(),axis=0))),random_state=1,n_init=1,batch_size=8192,max_iter=60).fit(u);pal=np.zeros((256,4),np.uint8);c=km.cluster_centers_.round().clip(0,255)
    c[c[:,3]>247,3]=255;c[:,:3]=np.minimum(c[:,:3],c[:,3:]);pal[1:1+len(c)]=c
    head+=struct.pack('<I',len(S))+pal.tobytes()
    for p in P:
        m=p[...,3]>0;ys,xs=np.where(m);y0,y1,x0,x1=ys.min(),ys.max()+1,xs.min(),xs.max()+1;q=p[y0:y1,x0:x1];i=np.zeros(q.shape[:2],np.uint8);k=q[...,3]>0;i[k]=1+km.predict(q[k].astype(np.float32))
        d=zlib.compress(i.tobytes(),9);head+=struct.pack('<IIHHHH',len(body),len(d),x0,y0,x1-x0,y1-y0);body+=d
open(H+'/../res/pets.bin','wb').write(struct.pack('<I',len(head))+head+body);print(len(body)//1024,'KB')
# the icon: both faces
c,d=sets[0][0],sets[1][0];I=lambda f:Image.fromarray(f[...,[2,1,0,3]])
im=Image.new('RGBA',(256,256));a=I(d).crop((45,4,200,136));b=I(c).crop((48,16,208,138))
a=a.resize((int(a.width*1.12),int(a.height*1.12)),Image.NEAREST);b=b.resize((int(b.width*1.12),int(b.height*1.12)),Image.NEAREST).transpose(Image.FLIP_LEFT_RIGHT)
im.alpha_composite(a,(0,0));im.alpha_composite(b,(256-b.width,256-b.height));im.save(H+'/../res/pets.ico',sizes=[(s,s) for s in(16,20,24,32,48,64,256)]);im.save(H+'/z.png')
