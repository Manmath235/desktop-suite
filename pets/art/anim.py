import math,numpy as np,cv2,sys,json
from rig import *;from check import faults
RUN_S=50
TAU=2*math.pi;sn=lambda x:math.sin(TAU*x);cs=lambda x:math.cos(TAU*x);ease=lambda t:t*t*(3-2*t)
def mix(a,b,t):
    r={}
    for k in {**a,**b}:
        x,y=a.get(k,BASE[k]),b.get(k,BASE[k]);r[k]=tuple(p+(q-p)*t for p,q in zip(x,y)) if isinstance(x,tuple) else (x+(y-x)*t if k!='mouth' and isinstance(x,(int,float)) and not isinstance(x,bool) else (x if t<.5 else y))
    return r
SIT=dict(rear=44,front=-5,nh=(24,0,0),haunch=16,nofh=True,tail=-14,tilt=-4,hx=-5)
LIE=dict(rear=50,front=52,nh=(16,0,0),nf=(16,0,0),ff=(14,0,0),haunch=10,hy=8,hx=6,tilt=3,tail=-18,nofh=True)
def clips(A,B):
    cat=A.cat;M=0 if cat else 1;T=1 if cat else 1.6;C={}
    tw=lambda t,k=1:dict(tail=7*T*sn(t*k),curl=9*T*sn(t*k-.15))
    def put(name,n,fps,f,loop=True,post='stand'):C[name]=dict(n=n,fps=fps,loop=loop,post=post,q=[{**BASE,'mouth':M,**f(i/n if loop else i/max(n-1,1),i)} for i in range(n)])
    blink=lambda i,at:'shut' if i in(at,at+1) else 'open'
    put('idle',28,11,lambda t,i:dict(breath=sn(t*2),hy=-1.5*sn(t*2-.1),tilt=1.5*sn(t),eyes=blink(i,17),ear=max(0,sn(t*5)) if .1<t<.2 or .8<t<.9 else 0,**tw(t,1 if cat else 3)))
    put('look',24,11,lambda t,i:dict(breath=sn(t*2),tilt=-9*ease(min(1,max(0,math.sin(TAU*t))*1.6))+8*ease(min(1,max(0,-math.sin(TAU*t))*1.6)),hx=3*sn(t),eyes=blink(i,11),mouth=0,**tw(t,2)))
    # a walk: each foot on the ground 5/8 of the time, moving back evenly, then up and forward
    def foot(p,s,h,tip=9):
        p%=1;d=.62
        if p<d:return (s-2*s*p/d,0,0)
        u=(p-d)/(1-d);return (-s+2*s*ease(u),-h*math.sin(math.pi*u),tip*math.sin(math.pi*u)*(1-2*u))
    S=22
    put('walk',16,16,lambda t,i:dict(nh=foot(t,S,15),nf=foot(t+.25+.5,S,17),fh=foot(t+.5,S,8),ff=foot(t+.25,S,15),dy=-2.5*abs(sn(t+.1)),rear=2*sn(t*2),front=2*sn(t*2+.4),tilt=1.8*sn(t*2+.2),hy=2*sn(t*2+.55),ear=.25*max(0,sn(t*2)),**tw(t,1 if cat else 2)))
    # a trot at full speed: a hind leg and the front one across from it together
    d=B.d['legs'];gy=max(B.d['ground'])
    def paw(p,hip,ground,s,lift,kn):
        p%=1;D=.42
        if p<D:
            u=p/D;return (hip[0],hip[1],hip[0]+s-2*s*u,ground-34,-14*max(0,1-4*u)+34*max(0,u-.6)/.4,kn*.4)
        u=(p-D)/(1-D);e=ease(u);return (hip[0],hip[1],hip[0]-s+2*s*e,ground-34-lift*math.sin(math.pi*u**.85),34+(-48)*ease(min(1,u*1.15)),kn*(.4+math.sin(math.pi*u)))
    def run(t,i):
        nh,nf,ff,fh=(d[k][1] for k in('nh','nf','ff','fh'));S=RUN_S
        up=abs(sn(t-.03))
        return dict(gait=dict(nh=paw(t,(nh[0]+8,nh[1]-2),gy-14,S,34,-16),ff=paw(t+.03,(ff[0]-6,ff[1]-8),gy-20,S,40,-14),nf=paw(t+.53,(nf[0]+4,nf[1]),gy,S,42,-14),fh=paw(t+.5,(nh[0]+46,nh[1]),gy-24,S,30,-16)),
            dy=4-12*up,rear=3*sn(t*2),front=-3*sn(t*2),tilt=2.5*sn(t*2+.1),hy=2.5*sn(t*2-.12),tail=(-8 if cat else 0)+7*sn(t*2),curl=11*sn(t*2-.2),ear=.6*up)
    put('run',12,24,run,post='run')
    def air(t,i):       # up with the front, gathered at the top, down with the front paws reaching
        g=math.sin(math.pi*t)
        return dict(rot=-15+27*ease(t),nh=(34*g,-4*g,-6*g),fh=(20*g,-4*g,0),nf=(-12*g+14*t,-10*g,8*g),ff=(-10*g,8*g,8*g),front=-5+5*t,ear=.4+.5*g,mouth=1,tail=-10+18*t,curl=10*sn(t))
    put('air',9,16,air,False,'run')
    put('land',5,18,lambda t,i:dict(rear=(1-t)*16,front=(1-t)*24,hy=(1-t)*8,hs=.03*(1-t)),False)
    put('crouch',12,14,lambda t,i:dict(rear=16,front=34,nf=(12,0,0),ff=(10,0,0),hy=14,hx=6+2*sn(t*2),sway=5*sn(t*2),dx=2*sn(t*2),tail=12*sn(t*2),curl=14*sn(t*2-.2),mouth=0),post='crouch')
    put('bow',16,15,lambda t,i:dict(rear=-14+2*sn(t*2),front=42,nf=(30,0,0),ff=(26,0,0),hy=10+2*sn(t*2),hx=9,tilt=4*sn(t),mouth=1,eyes='smile' if .5<t<.8 else 'open',sway=3*sn(t*2),tail=(18 if cat else 0)+16*sn(t*(2 if cat else 4)),curl=12*sn(t*(2 if cat else 4)-.2)),post='bow')
    put('stretch',22,11,lambda t,i:mix({},dict(rear=-16,front=44,nf=(36,0,0),ff=(32,0,0),hy=6,hx=12,tilt=-7,eyes='shut',mouth=2 if .35<t<.7 else 0,tail=24,curl=10),ease(min(1,3.2*min(t,1-t)))),False)
    put('happy',12,16,lambda t,i:dict(eyes='smile',mouth=1,tilt=6*sn(t),sway=4*sn(t),dy=-3*abs(sn(t)),breath=sn(t*2),tail=(10 if cat else 22)*sn(t*(1 if cat else 3)),curl=12*sn(t*(1 if cat else 3)-.2)))
    put('nuzzle',20,12,lambda t,i:dict(eyes='smile',hx=7+4*sn(t),hy=4+3*sn(t*2),tilt=5+4*sn(t),front=5,rear=-2,dx=4*sn(t),mouth=0,**tw(t,1 if cat else 4)))
    put('boop',10,14,lambda t,i:dict(hx=12*math.sin(math.pi*t),hy=6*math.sin(math.pi*t),tilt=8*math.sin(math.pi*t),front=8*math.sin(math.pi*t),eyes='shut' if .3<t<.75 else 'open',mouth=0,**tw(t,1)),False)
    put('held',12,14,lambda t,i:dict(nh=(6*sn(t),10+5*sn(t),6*sn(t)),nf=(6*sn(t+.5),12+5*sn(t+.5),6*sn(t+.5)),ff=(6*sn(t+.2),12+5*sn(t+.2),0),fh=(4*sn(t+.7),6+4*sn(t+.7),0),breath=1.5,tilt=4*sn(t),mouth=1,tail=10*sn(t),curl=14*sn(t-.2),ear=.6))
    CR=dict(rear=16,front=34,nf=(12,0,0),ff=(10,0,0),hy=14,hx=6,mouth=0);BO=dict(rear=-14,front=42,nf=(30,0,0),ff=(26,0,0),hy=10,hx=9,mouth=1)
    put('crouchdown',4,18,lambda t,i:mix({},CR,ease((i+1)/5)),False,'crouch')
    put('bowdown',5,18,lambda t,i:mix({},BO,ease((i+1)/6)),False,'bow')
    put('doze',7,9,lambda t,i:mix(LIE,{**LIE,'hy':15,'tilt':7,'eyes':'shut','mouth':0,'tail':-20},ease(t)),False,'sleep')
    put('sitdown',6,16,lambda t,i:mix({},{**SIT},ease(t)),False,'sit')
    sway=lambda t:dict(tail=SIT['tail']+9*T*sn(t*(1 if cat else 3)),curl=10*T*sn(t*(1 if cat else 3)-.2))
    put('sit',28,11,lambda t,i:{**SIT,'breath':sn(t*2),'tilt':-4+2*sn(t),'eyes':blink(i,8),'ear':max(0,sn(t*6)) if .55<t<.66 else 0,**sway(t)},post='sit')
    put('sitlook',24,11,lambda t,i:{**SIT,'breath':sn(t*2),'tilt':-4-10*ease(min(1,max(0,math.sin(TAU*t))*1.6))+9*ease(min(1,max(0,-math.sin(TAU*t))*1.6)),'eyes':blink(i,11),'mouth':0,**sway(t)},post='sit')
    put('yawn',18,10,lambda t,i:{**SIT,'tilt':-4-9*math.sin(math.pi*t),'hy':-3*math.sin(math.pi*t),'eyes':'open' if t<.1 or t>.92 else 'shut','mouth':2 if .25<t<.75 else 0,'breath':2*math.sin(math.pi*t)},False,'sit')
    put('sithappy',12,14,lambda t,i:{**SIT,'eyes':'smile','mouth':1,'tilt':-4+5*sn(t),'hy':-2*abs(sn(t)),**sway(t)},post='sit')
    put('paw',18,14,lambda t,i:{**SIT,'paw':(34-52*ease(min(1,6*min(t,1-t)))+14*sn(t*3)*ease(min(1,5*min(t,1-t))),2,8-28*ease(min(1,6*min(t,1-t)))) if .03<t<.97 else None,'tilt':-7,'mouth':1,'eyes':'smile' if .3<t<.8 else 'open',**sway(t)},False,'sit')
    put('swat',10,18,lambda t,i:dict(paw=(30-62*math.sin(math.pi*min(1,t*1.25)),6*math.sin(math.pi*t),-14*math.sin(math.pi*t)) if .1<t<.92 else None,hx=6*math.sin(math.pi*t),tilt=4*math.sin(math.pi*t),front=-4*math.sin(math.pi*t),mouth=1,ear=.3,**tw(t,1)),False)
    put('liedown',7,14,lambda t,i:mix(SIT,LIE,ease(t)),False,'lie')
    put('lie',28,10,lambda t,i:{**LIE,'breath':sn(t*2),'hy':8-1.5*sn(t*2-.1),'eyes':blink(i,20),'tail':-18+8*T*sn(t),'curl':10*T*sn(t-.2)},post='lie')
    put('sleep',24,7,lambda t,i:{**LIE,'breath':1.6*sn(t),'hy':15-2.2*sn(t-.08),'tilt':7+sn(t-.1),'eyes':'shut','mouth':0,'tail':-20+2*sn(t),'curl':3*sn(t),'ear':max(0,sn(t*7)) if .6<t<.68 else 0},post='sleep')
    return C
def hearts():
    """Small signs, in the same blocks."""
    X={'heart':["0110110","1221221","1222221","1222221","0122210","0012100","0001000"],
       'z':["11110","00010","00100","01000","11110"],'note':["001110","001010","001010","001000","011000","111000","011000"],'bang':["11","11","11","00","11"],'spark':["00100","00100","11111","00100","00100"]}
    pal={'heart':[(110,20,50),(255,92,130)],'z':[(96,112,190)]*2,'note':[(70,90,190)]*2,'bang':[(230,90,40)]*2,'spark':[(255,205,70)]*2};o={}
    for k,r in X.items():
        a=np.zeros((len(r),len(r[0]),4),np.float32)  # small signs
        for y,l in enumerate(r):
            for x,c in enumerate(l):
                if c!='0':a[y,x]=[*pal[k][int(c)-1][::-1],255]
        o[k]=cv2.resize(a,None,fx=4,fy=4,interpolation=cv2.INTER_NEAREST)
    n=13;b=np.zeros((n,n,4),np.float32)
    for f in range(8):
        for y in range(n):
            for x in range(n):
                dx,dy=x-6,y-6;r=math.hypot(dx,dy);b[y,x]=0
                if r<=6.3:
                    an=(math.atan2(dy,dx)+f*TAU/8)%TAU;c=(232,66,62) if int(an/(TAU/6))%2 else (255,244,228)
                    if r<1.6:c=(255,205,70)
                    if r>5.2:c=(40,10,14)
                    elif dx+dy>4:c=tuple(v*.8 for v in c)
                    b[y,x]=[*c[::-1],255]
        o['ball%d'%f]=cv2.resize(b,None,fx=4,fy=4,interpolation=cv2.INTER_NEAREST)
    return o
if __name__=='__main__':
    from multiprocessing import Pool
    which=sys.argv[1];A,B=Rig(which+'S'),Rig(which+'W');A.borrow(B);B.leg_art(A);C=clips(A,B)
    def one(j):
        n,i=j;r=B if C[n]['post']=='run' else A;x=r.draw(C[n]['q'][i],(672,672),(330,612));ro=C[n]['q'][i].get('rot',0)
        if ro:x=cv2.warpAffine(x,cv2.getRotationMatrix2D((330,440),-ro,1),(672,672),flags=cv2.INTER_LINEAR)
        return n,i,small(x,3),faults(x)
    only=sys.argv[2:];jobs=[(n,i) for n in C for i in range(C[n]['n']) if not only or n in only]
    with Pool(2) as p:R=p.map(one,jobs,8)
    bad=[(n,i,f) for n,i,_,f in R if f[0] or f[1]];print(which,len(R),'frames; faults:',len(bad),bad[:12])
    F={}
    for n,i,x,_ in R:F.setdefault(n,[]).append(x)
    if only:cv2.imwrite(which+'_z.png',np.vstack([np.hstack([on(v) for v in F[n]][k:k+6]) for n in F for k in range(0,len(F[n])-5,6)]));sys.exit()
    np.savez_compressed(which+'.npz',**{n:np.array(np.clip(np.round(v),0,255),np.uint8) for n,v in F.items()})
    if which=='cat':open('../src/clips.rs','w').write('// Written by art/anim.py.\nuse crate::world::{Clip, Post};\n#[rustfmt::skip]\npub const CLIPS: &[Clip] = &[\n'+''.join('    Clip { name: "%s", n: %d, fps: %d., looped: %s, post: Post::%s },\n'%(n,c['n'],c['fps'],str(c['loop']).lower(),c['post'].capitalize()) for n,c in C.items())+'];\n')
    json.dump({n:{k:c[k] for k in('n','fps','loop','post')} for n,c in C.items()},open(which+'.json','w'))
    rows=[]
    for n in F:
        k=np.linspace(0,len(F[n])-1,8).astype(int);r=np.hstack([on(cv2.resize(F[n][q],None,fx=.75,fy=.75,interpolation=cv2.INTER_AREA)[25:]) for q in k]);cv2.putText(r,n,(4,14),0,.45,(0,0,0),1);rows.append(r)
    h=(len(rows)+1)//2
    while len(rows)<2*h:rows.append(rows[-1]*0)
    cv2.imwrite(which+'_sheet.png',np.hstack([np.vstack(rows[:h]),np.vstack(rows[h:])]))
