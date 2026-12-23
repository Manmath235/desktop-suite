"""Films what examples/record.rs prints: film.py <record> <out.mp4> [sheet.png]"""
import sys,cv2,numpy as np,subprocess,json,os
from anim import hearts
H=os.path.dirname(os.path.abspath(__file__));S=[dict(np.load(f'{H}/{n}.npz')) for n in('cat','dog')];K=hearts();W,HT,G=900,440,400
bg=np.zeros((HT,W,3),np.float32);t=np.linspace(0,1,HT)[:,None,None];bg[:]=np.array([246,226,206])*(1-t)+np.array([232,206,226])*t;bg[G:]=(74,58,52);bg[G:G+2]=(110,90,82)
def put(im,s,x,y,al=1):
    x,y=int(round(x)),int(round(y));h,w=s.shape[:2];x0,y0,x1,y1=max(x,0),max(y,0),min(x+w,W),min(y+h,HT)
    if x1<=x0 or y1<=y0:return
    q=s[y0-y:y1-y,x0-x:x1-x].astype(np.float32);a=q[...,3:]/255*al;r=im[y0:y1,x0:x1];r[:]=q[...,:3]*al+r*(1-a)
NAME=dict(greet='Saying hello',chase='Chase',ball='Ball',wrestle='Play fight',highfive='High five',sneak='Sneaking up',nap='Nap time')
def frame(l):
    a,rest=l.split(' ',1);v=l.split();im=bg.copy();front=int(v[1]);P=[(float(v[2+6*i]),float(v[3+6*i]),float(v[4+6*i]),v[5+6*i],int(v[6+6*i]),v[7+6*i][1:-1]) for i in(0,1)];b=v[14:]
    for x,y,*_ in P:
        k=1-min(y/260,.7);o=im.copy();cv2.ellipse(o,(int(x),G+3),(int(72*k),int(7*k)),0,0,360,(40,30,26),-1,cv2.LINE_AA);im=im*.65+o*.35
    for i in(1-front,front):
        x,y,d,c,f,m=P[i];s=S[i][c][f];s=s if d>0 else s[:,::-1];put(im,s,x-(110 if d>0 else 114),G+4-204-y)
    for x,y,d,c,f,m in P:
        for q in filter(None,m.split(',')):
            n,age,side=q.split(':');age=float(age);side=float(side);h={'sleep':125,'lie':130}.get(c,180);k=K[dict(Heart='heart',Z='z',Bang='bang',Note='note',Spark='spark')[n]]
            if n=='Spark':sx,sy=x+d*74,G-60-20*age
            else:sx,sy=x+d*30+side*(18+6*np.sin(age*4)),G-h-y-34*age
            put(im,k.astype(np.float32),sx-k.shape[1]/2,sy-k.shape[0],min(1,(1.8-age)*2.5,age*8))
    if b[0]!='-':
        x,y,t,al=map(float,b);s=K['ball%d'%(int(round(t/(2*np.pi/8)))%8)];put(im,s,x-26,G+4-52-y,al)
    im=np.clip(im,0,255).astype(np.uint8);cv2.putText(im,NAME.get(a,a),(22,36),cv2.FONT_HERSHEY_DUPLEX,.8,(96,66,70),1,cv2.LINE_AA);return a,im
if __name__=='__main__':
    L=open(sys.argv[1]).read().splitlines();p=subprocess.Popen(f'ffmpeg -loglevel error -y -f rawvideo -pix_fmt bgr24 -s {W}x{HT} -r 30 -i - -c:v libx264 -crf 17 -pix_fmt yuv420p -movflags +faststart {sys.argv[2]}'.split(),stdin=subprocess.PIPE);sh={}
    for l in L:
        a,im=frame(l);p.stdin.write(im.tobytes());sh.setdefault(a,[]).append(im)
    p.stdin.close();p.wait()
    if len(sys.argv)>3:
        for a,v in sh.items():
            k=np.linspace(0,len(v)-1,24).astype(int);t=[cv2.resize(v[i][140 if a!='chase' else 0:],None,fx=.55,fy=.55,interpolation=cv2.INTER_AREA) for i in k];cv2.imwrite(sys.argv[3]+a+'.png',np.vstack([np.hstack(t[r*4:r*4+4]) for r in range(6)]))
