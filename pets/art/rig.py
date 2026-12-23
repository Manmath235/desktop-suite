import numpy as np,cv2,math
from cut import cut
DARK=np.array([2,6,24],np.float32)
def P(sh,pts,soft=0):
    m=np.zeros(sh,np.uint8);cv2.fillPoly(m,[np.array(pts,np.int32)],255);m=m.astype(np.float32)/255
    return cv2.GaussianBlur(m,(0,0),soft) if soft else m
def E(sh,c,r,soft=0):
    m=np.zeros(sh,np.uint8);cv2.ellipse(m,tuple(map(int,c)),tuple(map(int,r)),0,0,360,255,-1);m=m.astype(np.float32)/255
    return cv2.GaussianBlur(m,(0,0),soft) if soft else m
def fill(col,mask,block=8):
    """Fur over a hole: from what is around it, in blocks like the rest."""
    m=mask>.02;k=(~m).astype(np.float32);acc=np.zeros_like(col);wt=np.zeros_like(k)
    for s,w in((5,1),(14,.02),(35,.0005)):acc+=w*cv2.GaussianBlur(col*k[...,None],(0,0),s);wt+=w*cv2.GaussianBlur(k,(0,0),s)
    f=acc/np.maximum(wt,1e-9)[...,None];rng=np.random.default_rng(2);h,w=k.shape
    n=cv2.resize(rng.normal(0,5,(h//block+1,w//block+1)).astype(np.float32),(w//block*block+block,h//block*block+block),interpolation=cv2.INTER_NEAREST)[:h,:w]
    f=np.clip(f+n[...,None],0,255);return col*(1-mask[...,None])+f*mask[...,None]
def tint(col,m,c):return col*(1-m[...,None])+np.array(c[::-1],np.float32)*m[...,None]
def arc(sh,pts,w):
    """A curve in 4px blocks."""
    p=np.array(pts,float);q=np.linspace(0,1,60);t=np.linspace(0,1,len(p));f=[np.polyfit(t,p[:,i],len(p)-1) for i in(0,1)]
    m=np.zeros((sh[0]//4+1,sh[1]//4+1),np.uint8);xy=np.stack([np.polyval(f[0],q),np.polyval(f[1],q)],1)/4
    cv2.polylines(m,[np.round(xy*16).astype(np.int32)],False,255,w,cv2.LINE_8,4)
    return cv2.resize(m,(m.shape[1]*4,m.shape[0]*4),interpolation=cv2.INTER_NEAREST)[:sh[0],:sh[1]].astype(np.float32)/255
D={}
D['catS']=dict(ground=(518,512,512,505),head=[(95,0),(95,260),(118,262),(118,290),(130,309),(145,313),(160,323),(172,337),(195,346),(240,348),(300,350),(355,343),(362,332),(480,326),(480,0)],
 tail=[(0,250),(114,262),(116,302),(98,312),(82,335),(74,355),(71,400),(74,432),(0,440)],tpiv=(82,392),tail_len=150,
 legs=dict(nh=([(60,432),(165,440),(160,456),(168,500),(170,520),(66,525)],(115,415)),nf=([(192,430),(278,432),(282,470),(301,480),(303,512),(290,532),(205,532),(204,500),(198,480)],(238,400)),
  ff=([(283,448),(360,432),(368,460),(385,470),(385,522),(300,522),(302,480),(285,470)],(328,415)),fh=([(158,446),(185,440),(197,455),(204,480),(208,506),(165,506),(165,470)],(180,420))),
 bottom=[(50,452),(160,456),(200,450),(280,448),(380,440)],neck=(260,335),rear=115,front=300,eyes=[((237,233),(38,38)),((368,208),(30,36))],nose=(331,254),fur=(236,126,36),dark=(196,84,18),cream=(255,236,214),pawtop=466,box=(150,330))
D['dogS']=dict(ground=(561,543,552,538),head=[(60,0),(60,240),(100,270),(112,300),(126,316),(145,328),(170,343),(200,350),(250,355),(300,360),(345,352),(365,340),(440,330),(440,0)],
 tail=[(0,280),(100,285),(100,308),(85,315),(62,338),(42,362),(0,366)],tpiv=(66,342),tail_len=70,
 legs=dict(nh=([(30,460),(122,472),(125,540),(120,552),(30,552)],(85,440)),nf=([(145,472),(240,470),(244,492),(263,512),(263,545),(250,566),(168,566),(160,540),(152,500)],(198,430)),
  ff=([(270,480),(360,457),(366,490),(383,505),(383,556),(298,558),(283,530),(283,497)],(322,435)),fh=([(122,480),(145,470),(158,495),(166,540),(122,540)],(140,455))),
 bottom=[(10,478),(125,486),(150,486),(240,488),(280,492),(390,478)],neck=(230,345),rear=90,front=270,eyes=[((214,228),(33,35)),((345,219),(28,33))],nose=(294,258),fur=(244,150,50),dark=(204,98,24),cream=(255,240,222),pawtop=492,box=(150,330))
D['catW']=dict(ground=(491,459,440,466),head=[(150,0),(150,250),(168,262),(182,277),(195,291),(225,301),(250,304),(300,308),(375,303),(390,299),(512,290),(512,0)],
 tail=[(0,190),(115,190),(115,250),(92,262),(97,288),(86,305),(71,325),(64,340),(0,345)],tpiv=(84,308),tail_len=130,
 legs=dict(nh=([(15,385),(50,350),(100,345),(138,395),(135,416),(102,430),(94,468),(15,470)],(108,372)),nf=([(216,398),(302,396),(312,430),(341,450),(341,500),(245,500),(235,462),(218,430)],(256,370)),
  ff=([(318,388),(375,345),(430,372),(434,445),(350,446),(318,412)],(335,372)),fh=([(143,410),(205,414),(222,440),(222,472),(158,472),(143,440)],(172,398))),
 bottom=[(30,362),(100,416),(145,410),(205,414),(225,412),(300,400),(330,388),(385,352)],neck=(290,295),rear=110,front=300,eyes=[((287,199),(36,37)),((409,181),(27,34))],nose=(372,222),fur=(236,126,36),dark=(196,84,18),cream=(255,236,214),pawtop=440,box=(150,330))
D['dogW']=dict(ground=(561,530,512,526),head=[(150,0),(150,190),(175,215),(175,285),(192,300),(205,318),(230,335),(275,347),(300,353),(350,359),(400,353),(420,346),(520,330),(520,0)],
 tail=[(40,255),(135,262),(138,300),(115,310),(92,330),(78,352),(40,356)],tpiv=(98,326),tail_len=70,
 legs=dict(nh=([(10,440),(45,415),(110,400),(150,455),(140,472),(102,490),(88,540),(10,540)],(112,428)),nf=([(207,462),(300,452),(306,490),(341,512),(341,566),(240,566),(228,526),(212,482)],(250,425)),
  ff=([(350,442),(400,402),(430,425),(485,438),(485,505),(440,520),(390,507),(350,468)],(368,425)),fh=([(150,466),(205,476),(224,490),(226,532),(178,532),(150,490)],(180,452))),
 bottom=[(40,418),(100,478),(150,466),(205,478),(300,480),(350,466),(420,398)],neck=(310,340),rear=100,front=330,eyes=[((298,227),(33,34)),((425,216),(27,32))],nose=(382,254),fur=(244,150,50),dark=(204,98,24),cream=(255,240,222),pawtop=495,box=(150,330))
def rgba(col,a):return np.dstack([col*a[...,None],a*255]).astype(np.float32)
def biggest(img):
    """Only the largest piece of a layer: no crumbs of its neighbours."""
    n,l,st,_=cv2.connectedComponentsWithStats((img[...,3]>40).astype(np.uint8),connectivity=8)
    if n>2:
        k=1+np.argmax(st[1:,4]);m=cv2.dilate((l==k).astype(np.uint8),np.ones((3,3),np.uint8));img=img*m[...,None]
    return img
RAMPS=dict(cat='grey',dog='brown')
class Rig:
    def __init__(s,name):
        import colour
        d=s.d=D[name];s.name=name;s.cat='cat' in name;col,al=cut(name);sh=s.sh=al.shape;H,W=sh
        raw=col;ramp=RAMPS['cat' if s.cat else 'dog'];col=colour.recolour(col,ramp,colour.keep(name,sh));d=s.d=dict(d)
        R=colour.RAMP[ramp];d['dark']=tuple(colour.hexs(R[1])[::-1]);ink=tuple(colour.hexs(R[0])[::-1]*.8)
        if name=='catS':     # white left between the tail and the back
            z=P(sh,[(60,290),(130,290),(130,440),(60,440)])*(raw.min(-1)>120);z=cv2.dilate(z,np.ones((7,7),np.uint8));col=tint(col,z,ink)
        head=P(sh,d['head']);tail=P(sh,d['tail'])*(1-head)
        top=P(sh,[(0,0)]+[(0,d['bottom'][0][1])]+d['bottom']+[(W,d['bottom'][-1][1]),(W,0)])
        ba=al*(1-head)*(1-tail)*top
        polys={k:P(sh,p)*(1-head)*(1-tail) for k,(p,h) in d['legs'].items()}
        # the body goes on under the head, well inside its outline
        inside=head*cv2.erode(al,np.ones((25,61),np.uint8))
        nk=inside*cv2.dilate(ba,cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(111,111)))
        src=col.copy();hole=np.clip(head+(1-al)+tail,0,1);c=fill(src,(hole>0).astype(np.float32));c=np.where((head>0)[...,None],c,col)
        # and down behind the tops of the legs, so none can come away from it
        low=np.zeros(sh,np.float32)
        for k,(p,h) in d['legs'].items():
            y0=min(q[1] for q in p);xs=[q[0] for q in p if q[1]<y0+30];low=np.maximum(low,E(sh,((min(xs)+max(xs))/2,y0-4),((max(xs)-min(xs))/2-7,26)))
        low=low*(1-head)*(1-tail)*al;low=low*(np.arange(H)[:,None]<max(q[1] for q in d['bottom'])+18)
        w=np.maximum(np.maximum(ba,nk),low);o=cv2.morphologyEx((w>.5).astype(np.uint8),cv2.MORPH_OPEN,cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(25,25)));w=w*cv2.dilate(o,np.ones((7,7),np.uint8))
        s.body=biggest(rgba(c,w));s.body2=s.body
        chest=dict(dogS=[(258,600),(258,476),(300,466),(340,446),(368,420),(386,392),(470,392),(470,600)],catS=[(288,600),(288,440),(320,432),(350,414),(372,392),(470,392),(470,600)]).get(name)
        if chest:s.body2=biggest(s.body*(1-P(sh,chest))[...,None])
        ext=E(sh,(d['tpiv'][0]+8,d['tpiv'][1]),(27,27))*(1-head);t=tint(col,ext*(1-tail),d['dark']);s.tail=biggest(rgba(t,np.maximum(al*tail,ext*(1-tail))))
        s.legs={}
        for k,(poly,hip) in d['legs'].items():
            m=polys[k].copy();y0=min(p[1] for p in poly)
            for o in dict(nh=(),nf=('nh',),ff=('nf',),fh=('nh','nf'))[k]:m*=(1-polys[o])
            if k in('nh','nf'):
                m=m*np.clip((np.arange(H)[:,None]-y0)/24.,0,1);img=rgba(col,al*m)
            else:
                xs=[q[0] for q in poly if q[1]<y0+30];cx=(min(xs)+max(xs))/2;w=(max(xs)-min(xs))/2-4
                up=np.maximum(P(sh,[(hip[0]-w*.8,hip[1]-14),(hip[0]+w*.8,hip[1]-14),(cx+w,y0+30),(cx-w,y0+30)]),0)*(1-(al*m>.5));img=rgba(tint(col,up,d['dark']),np.maximum(al*m,up))
            s.legs[k]=(biggest(img),hip,poly)
        # faces
        f=col.copy()
        for c0,r in d['eyes']:f=fill(f,E(sh,c0,(r[0]+4,r[1]+4),1.5));f=tint(f,E(sh,c0,(r[0]+1,r[1]+1),5)*.7,tuple(colour.hexs(R[3])[::-1]))
        def eyes(style):
            k=f.copy()
            for (cx,cy),(rx,ry) in d['eyes']:
                rx=rx*.82;b={'shut':9,'smile':-15}[style];y=cy+(6 if style=='shut' else 5)
                k=tint(k,arc(sh,[(cx-rx,y),(cx-rx*.4,y+b),(cx+rx*.4,y+b),(cx+rx,y)],2),ink)
            return k
        halfc=col.copy()
        for (cx,cy),(rx,ry) in d['eyes']:
            u=E(sh,(cx,cy),(rx,ry),1)*P(sh,[(0,0),(W,0),(W,cy-6),(0,cy-6)]);halfc=halfc*(1-u[...,None])+f*u[...,None];halfc=tint(halfc,arc(sh,[(cx-rx*.92,cy-1),(cx-rx*.3,cy-7),(cx+rx*.3,cy-7),(cx+rx*.92,cy-1)],2),ink)
        s.heads={}
        nx,ny=d['nose']
        for e,k in dict(open=col,half=halfc,shut=eyes('shut'),smile=eyes('smile')).items():
            for m in(0,1,2):   # 0 calm, 1 happy (open), 2 a yawn
                q=k
                if s.cat and m:
                    cx,cy,rx,ry=(nx-1,ny+(40 if m==1 else 45),17 if m==1 else 22,12 if m==1 else 22)
                    o=E(sh,(cx,cy),(rx+4,ry+4));o=o*P(sh,[(0,ny+27),(W,ny+27),(W,H),(0,H)]);i=E(sh,(cx,cy),(rx,ry))*P(sh,[(0,ny+31),(W,ny+31),(W,H),(0,H)])
                    q=tint(q,o,(104,40,30));q=tint(q,i,(120,24,30));q=tint(q,i*E(sh,(cx,cy+ry*.65),(rx*.8,ry*.6)),(244,104,112))
                if not s.cat and m!=1:
                    # the mouth closed, or wide for a yawn
                    if m==0:
                        r=P(sh,[(nx-48,ny+24),(nx+48,ny+22),(nx+46,ny+60),(nx+36,ny+91),(nx-40,ny+91),(nx-46,ny+58)]);q=tint(q,r,d['cream'])
                        q=tint(q,arc(sh,[(nx-48,ny+30),(nx-30,ny+46),(nx-10,ny+44),(nx,ny+28)],2),(92,36,20));q=tint(q,arc(sh,[(nx,ny+28),(nx+10,ny+44),(nx+28,ny+45),(nx+44,ny+30)],2),(92,36,20))
                    else:
                        o=E(sh,(nx-1,ny+62),(31,38))*P(sh,[(0,ny+32),(W,ny+32),(W,H),(0,H)]);q=tint(q,o,(50,8,10));q=tint(q,E(sh,(nx-1,ny+78),(21,17)),(240,92,100))
                s.heads[e,m]=rgba(q,al*head)
        s.cache={}
    def leg_art(s,src):
        """One straight leg for all four in the run: the near front one of the standing picture."""
        img,hip,poly=src.legs['nf'];img=img.copy();H,W=img.shape[:2];y0=min(p[1] for p in poly);y1=max(np.where(img[...,3]>128)[0])+1
        full=src.body.copy();a=full[...,3:]/255
        # the top of the leg goes on into the shoulder, so that it can swing out of it
        cx=float(np.mean([p[0] for p in poly if p[1]>y1-60]));top=y1-150
        up=P((H,W),[(cx-40,top),(cx+40,top),(cx+42,y0+26),(cx-42,y0+26)],2);col=np.where(img[...,3:]>200,img[...,:3]*255/np.maximum(img[...,3:],1),full[...,:3]*255/np.maximum(full[...,3:],1));base=np.dstack([col,np.maximum(img[...,3]*(img[...,3]>200),up*255*(full[...,3]>200))]).astype(np.float32)
        yy=np.arange(H)[:,None];base[...,3]*=np.clip((yy-top)/26.,0,1);b=biggest(base);b[...,:3]*=b[...,3:]/255
        m=(b[...,3]>128).astype(np.uint8);e=(m-cv2.erode(m,np.ones((9,9),np.uint8)))*(yy>top+62);b[e>0]=np.array([*DARK,255]);s.leg=(b,cx,top,y1-34.)
        f=b.copy();f[...,:3]=np.where((b[...,:3].sum(-1)>90)[...,None],b[...,:3]*.8,b[...,:3]);s.farleg=(f,cx,top,y1-34.)
    def borrow(s,w):
        img,hip,poly=w.legs['ff'];s.raised=(img,(hip[0]-6,hip[1]+4),None)
    def cells(s,key,img,step=12):
        if key in s.cache:return s.cache[key]
        ys,xs=np.where(img[...,3]>4);x0,y0,x1,y1=xs.min(),ys.min(),xs.max()+1,ys.max()+1
        gx=np.arange(x0,x1+step,step);gy=np.arange(y0,y1+step,step);use=[(i,j) for j in range(len(gy)-1) for i in range(len(gx)-1) if (img[gy[j]:gy[j]+step+1,gx[i]:gx[i]+step+1,3]>4).any()]
        s.cache[key]=(gx,gy,use);return s.cache[key]
    def warp(s,out,key,img,fn,off):
        gx,gy,use=s.cells(key,img);X,Y=np.meshgrid(gx,gy);v=fn(np.stack([X.ravel(),Y.ravel()],1).astype(np.float64)).reshape(len(gy),len(gx),2)+off
        lay=np.zeros_like(out);H,W=out.shape[:2];pad=cv2.copyMakeBorder(img,0,14,0,14,cv2.BORDER_CONSTANT,value=0)
        for i,j in use:
            src=np.float32([(gx[i],gy[j]),(gx[i+1],gy[j]),(gx[i+1],gy[j+1]),(gx[i],gy[j+1])]);dst=np.float32([v[j,i],v[j,i+1],v[j+1,i+1],v[j+1,i]])
            for t in((0,1,2),(0,2,3)):
                a,b=src[list(t)],dst[list(t)];lo=np.floor(b.min(0)).astype(int)-1;hi=np.ceil(b.max(0)).astype(int)+2;lo=np.maximum(lo,0);hi=np.minimum(hi,(W,H))
                if (hi<=lo).any():continue
                so=np.maximum(a.min(0).astype(int)-2,0);M=cv2.getAffineTransform(a-so.astype(np.float32),b-lo.astype(np.float32));w,h=hi-lo
                p=cv2.warpAffine(pad[so[1]:so[1]+17,so[0]:so[0]+17],M,(int(w),int(h)),flags=cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)
                m=np.zeros((h,w),np.uint8);cv2.fillConvexPoly(m,np.round((b-lo)*16).astype(np.int32),1,cv2.LINE_8,4);r=lay[lo[1]:hi[1],lo[0]:hi[0]];r[m>0]=p[m>0]
        a=lay[...,3:]/255;out[:]=lay+out*(1-a)
    def draw(s,q,size=(640,640),foot=(320,600)):
        """q: see BASE."""
        d=s.d;g=max(d['ground']);xc=(d['legs']['nh'][1][0]+d['legs']['ff'][1][0])/2;off=np.array([foot[0]-xc,foot[1]-g]);out=np.zeros((size[1],size[0],4),np.float32)
        rear,front=d['rear'],d['front'];by=d['pawtop']
        sm=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
        def body(p):
            x,y=p[:,0],p[:,1];t=np.clip((x-rear)/(front-rear),0,1);dy=(q['rear']+(q['front']-q['rear'])*t)*np.where(q['rear']+(q['front']-q['rear'])*t>0,np.clip((g-6-y)/(g-6-by+75),.0,1),1);up=np.clip((g-10-y)/(g-10-(d['neck'][1]-20)),0,1)
            cx=(rear+front)/2;b=q['breath'];nx=cx+(x-cx)*(1+.012*b+.0011*np.maximum(dy,0))+q['sway']*up+q['haunch']*np.clip((y-by+75)/75,0,1)*np.clip(1-t*2.2,0,1);ny=y+dy-b*3.2*up
            # rolls about its middle
            return np.stack([nx+q['dx'],ny+q['dy']],1)
        def rotm(p,c,a,sx=1,sy=1):
            r=math.radians(a);v=(p-c)*np.array([sx,sy]);return np.stack([v[:,0]*math.cos(r)-v[:,1]*math.sin(r),v[:,0]*math.sin(r)+v[:,1]*math.cos(r)],1)
        def limb(k):
            img,hip,poly=s.legs[k];hip=np.array(hip,float);h1=body(hip[None])[0];ax,ay,ar=q[k];pt=max(p[1] for p in poly);pw=np.array([np.mean([p[0] for p in poly if p[1]>pt-45]),pt-24.])
            def f(p):
                w=sm(hip[1]+6,pw[1]-10,p[:,1])[:,None];A=body(p);B=pw+np.array([ax,ay])+rotm(p,pw,ar);return A*(1-w)+B*w
            s.warp(out,k,img,f,off)
        def stride(k,far):      # hip, a knee, and a paw that keeps its own angle
            img,cx,top,an=s.farleg if far else s.leg;hx,hy,ax,ay,ar,kn=q['gait'][k];Hp=body(np.array([[hx,hy]],float))[0];An=np.array([ax,ay],float);mid=(Hp+An)/2;v=An-Hp;L=np.hypot(*v);K=mid+np.array([v[1],-v[0]])/max(L,1)*kn
            def f(p):
                t=np.clip((p[:,1]-top)/(an-top),0,1)[:,None];B=(1-t)**2*Hp+2*t*(1-t)*K+t*t*An;T=2*(1-t)*(K-Hp)+2*t*(An-K);a=np.degrees(np.arctan2(T[:,1],T[:,0]))-90
                w=sm(.55,1.,t[:,0]);a=np.radians(a*(1-w)+ar*w);x=(p[:,0]-cx)*.86;y=np.maximum(p[:,1]-an,0)*.95
                return B+np.stack([x*np.cos(a)-y*np.sin(a),x*np.sin(a)+y*np.cos(a)],1)
            s.warp(out,'farleg' if far else 'leg',img,f,off)
        # tail, bending along its length
        tp=np.array(d['tpiv'],float);t1=body(tp[None])[0]
        def tail(p):
            r=np.linalg.norm(p-tp,axis=1)/d['tail_len'];a=q['tail']+q['curl']*np.clip(r,0,1.3)**1.0;a=np.radians(a);v=p-tp
            return t1+np.stack([v[:,0]*np.cos(a)-v[:,1]*np.sin(a),v[:,0]*np.sin(a)+v[:,1]*np.cos(a)],1)
        s.warp(out,'tail',s.tail,tail,off);
        if q['gait']:stride('fh',1);stride('ff',1);s.warp(out,'body',s.body,body,off);stride('nh',0);stride('nf',0)
        elif not q['nofh']:limb('fh')
        if q['gait']:pass
        elif q['paw'] is None:limb('ff')
        else:      # the raised paw, from the walking picture
            img,hip,piv=s.raised;h=body(np.array(d['legs']['ff'][1],float)[None])[0];a,ex,ey=q['paw'];hp=np.array(hip,float)
            s.warp(out,'raised',img,lambda p:h+rotm(p,hp,a)+np.array([ex,ey]),off)
        if not q['gait']:s.warp(out,'body' if q['paw'] is None else 'body2',s.body if q['paw'] is None else s.body2,body,off);limb('nh');limb('nf')
        n=np.array(d['neck'],float);n1=body(n[None])[0]
        ear=q['ear']
        def head(p):
            x=p.copy()
            if ear:      # the near ear flicks
                w=sm(d['eyes'][0][0][1]-60,40,p[:,1])*(p[:,0]<d['eyes'][0][0][0]+15);x[:,0]=x[:,0]-ear*w*12;x[:,1]=x[:,1]+abs(ear)*w*8
            return n1+rotm(x,n,q['tilt'],1+q['hs'],1-q['hs'])+np.array([q['hx'],q['hy']])
        s.warp(out,'head',s.heads[q['eyes'],q['mouth']],head,off)
        # an outline wherever a limb left one out
        a=(out[...,3]>150).astype(np.uint8);k=cv2.getStructuringElement(cv2.MORPH_RECT,(13,13));solid=cv2.morphologyEx(a,cv2.MORPH_OPEN,k)
        solid=cv2.morphologyEx(solid,cv2.MORPH_CLOSE,np.ones((5,5),np.uint8));e=solid-cv2.erode(solid,np.ones((11,11),np.uint8))
        e=(e>0)&(a>0);out[e]=np.array([*DARK,255]);
        # narrow slits are closed with outline
        sol=cv2.morphologyEx((out[...,3]>128).astype(np.uint8),cv2.MORPH_OPEN,k);cl=cv2.morphologyEx(sol,cv2.MORPH_CLOSE,cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(15,15)))
        gap=cv2.morphologyEx(((cl>0)&(out[...,3]<128)).astype(np.uint8),cv2.MORPH_CLOSE,np.ones((13,13),np.uint8));gap=(cv2.dilate(gap,np.ones((3,3),np.uint8))>0)&(cl>0);out[gap]=np.array([*DARK,255])
        # nothing shows through: pinholes are closed with the shade beside them
        a=(out[...,3]>128).astype(np.uint8);n,l,st,_=cv2.connectedComponentsWithStats(1-a,connectivity=4)
        for i in range(1,n):
            if i!=l[0,0] and st[i,4]<1400:
                m=cv2.dilate((l==i).astype(np.uint8),np.ones((5,5),np.uint8))>0;out[m]=np.array([*DARK,255])
        n,l,st,_=cv2.connectedComponentsWithStats((out[...,3]>40).astype(np.uint8),connectivity=8)
        for i in range(1,n):
            if st[i,4]<90 and st[i,1]>330:out[l==i]=0
        return out
BASE=dict(gait=None,rot=0,haunch=0,rear=0,front=0,breath=0,sway=0,dx=0,dy=0,tail=0,curl=0,tilt=0,hx=0,hy=0,hs=0,ear=0,eyes='open',mouth=0,nh=(0,0,0),nf=(0,0,0),ff=(0,0,0),fh=(0,0,0),paw=None,nofh=False)
def small(img,k=4):
    h,w=img.shape[:2];return cv2.resize(img,(w//k,h//k),interpolation=cv2.INTER_AREA)
def on(img,bg=(235,228,222)):
    a=img[...,3:]/255;return np.clip(img[...,:3]+np.array(bg,np.float32)*(1-a),0,255).astype(np.uint8)
