"""The Snitch on the wing, for the menus: one beat of its wings in 16 pictures, four to a row. `flying-snitch` darts to
the right, for the loading line; `line-snitch` is the same model from the front in thin gold lines, for the column."""
from snitch import *; from snitch import _w
from concurrent.futures import ProcessPoolExecutor
k=16; W,H_=64*k,52*k; n=W; y,x=np.mgrid[0:n,0:n]+.5; cx,cy=32*k,30*k; q=8.3*k/RAD; FRAMES,COLS,SIZE=16,4,(288,234)
SIDE,FRONT=rot(48,16,-8),rot(8,12,0)
def draw(T,N):
    P=np.stack([T[...,0]*q+cx,cy-T[...,1]*q,T[...,2]*q],-1); Z,A=raster(n,P,N); m=(Z>-1e8)*1.; N=A/(np.linalg.norm(A,axis=2,keepdims=True)+1e-9); N=np.where(N[...,2:]<0,-N,N); N[m<.5]=(0,0,1); N=np.dstack([G(N[...,i],.8) for i in range(3)]); return Z,m,N/np.linalg.norm(N,axis=2,keepdims=True)
BALL=[(0,(38,16,2)),(.2,(112,62,8)),(.42,(196,128,26)),(.62,(240,186,64)),(.8,(255,230,140)),(1,(255,252,230))]
WING=[(0,(66,40,14)),(.25,(136,96,40)),(.5,(204,164,88)),(.7,(240,214,150)),(.86,(255,242,206)),(1,(255,253,240))]
def wing(sg,t,R,sweep,wide=.66):
    """The beat starts at the shoulder and runs out to the tip. The spar swept back, in the body's own axes."""
    P=[np.array([sg*.654,.756,0])*RAD*.99]
    for r,rest,lag in ((13,24,0),(19,22,.05),(25.5,17,.11),(31,11,.17)):
        a=np.radians(rest+27*np.cos(2*np.pi*(t-lag))); w=np.radians(sweep*r/31); P.append(np.array([sg*r*np.cos(a)*np.cos(w),r*np.sin(a)*.8+3,-r*np.cos(a)*np.sin(w)])*k/q)
    p=spline(P); return bend(p,(0,1,-.25-sweep/60),wide=wide,thick=1.6,flip=sg)@R.T,p@R.T
def ball(R):
    T,N=globe(body(1)); Z,m,N=draw(T@R.T,N@R.T); r=np.sqrt(np.clip((RAD*q)**2-(x-cx)**2-(y-cy)**2,0,None)); return Z,m,N,np.where(m>.5,np.clip(Z-r,-5,12),0)
def small(b): return Image.fromarray((np.clip(b[:H_],0,1)*255+.5).astype('uint8'),'RGBA').convert('RGBa').resize(SIZE,Image.LANCZOS)
def flying(a):
    i,(Zb,bm,N,D)=a; b=comp(n,n); A=np.clip(1-1.5*np.clip(G(D,4)-D,0,8)/2.6,.12,1); Y=(y-cy)/(RAD*q); W2=[]
    for s in (1,-1): T,_=wing(s,i/FRAMES,SIDE,34); W2.append((T[...,2].mean(),)+draw(T,rounded(T,30)))
    def w(m,Nw):
        over(b,(12,8,6),np.clip(G(grow(m,2),1.2),0,1)*.75); T=tone(Nw,1,L=(-.2,.8,.55),base=.2,dif=.5,spec=.35,sharp=18,env=.22); over(b,ramp(np.where(T>.62,.62+(T-.62)*.6,T),WING),np.clip(G(m,.7),0,1))
    W2.sort(key=lambda w:w[0]); w(*W2[0][2:])
    over(b,(12,8,6),np.clip(G(grow(bm,2),1.2),0,1)*.75); over(b,ramp(tone(N,A,L=(-.3,.82,.5),base=.14,dif=.62,spec=.42,sharp=26,env=.26)-.14*np.clip(Y,0,1),BALL),np.clip(G(bm,.8),0,1))
    w(*W2[1][2:]); return small(b)
def lines(a):
    """Flat gold: the rim, the bands that stand out on the ball, and each wing's edge with a few of its feathers."""
    i,(Zb,bm,N,D)=a; c=C(n); w=3.4; r=np.hypot(x-cx,y-cy); R=RAD*q; ink=np.clip(w/2+.5-abs(r-R),0,1)
    ink=np.maximum(ink,np.clip((G(D,1.2)-G(D,16)-.55)*2.2,0,1)*(r<R*.97)*.85); s0,v0=_w[1],_w[2]
    for sg in (1,-1):
        T,p=wing(sg,i/FRAMES,FRONT,0); Q=np.stack([T[...,0]*q+cx,cy-T[...,1]*q],-1)
        if sg<0: Q=Q[:,::-1]
        S=np.linspace(.14,1,40)*L; I=[np.flatnonzero(abs(s0.ravel()-t)<1.6) for t in S]; top=[Q.reshape(-1,2)[j[v0.ravel()[j].argmax()]] for j in I]; low=np.stack([p[:,0]*q+cx,cy-p[:,1]*q],1)
        top=np.array(top); top=np.stack([G(top[:,m],1.4,mode='nearest') for m in (0,1)],1); top=np.concatenate([top,low[-1:]])
        ink=np.maximum(ink,np.maximum(c.stroke(low,[w/2+.9,w/2+.2]),c.stroke(top,w/2+.5)))
        for f in (.30,.42,.54,.66,.78,.89): a_=low[int(f*(len(low)-1))]; b_=top[int(np.clip((f-.14)/.86,0,1)*39)]; ink=np.maximum(ink,c.stroke(np.array([a_,b_]),w*.4)*.75)
    b=comp(n,n); return small(over(b,(230,191,98),ink))
if __name__=='__main__':
    for name,make,R in (('flying-snitch',flying,SIDE),('line-snitch',lines,FRONT)):
        B=ball(R); s=Image.new('RGBa',(SIZE[0]*COLS,SIZE[1]*(FRAMES//COLS)))
        with ProcessPoolExecutor(8) as ex:
            for i,im in enumerate(ex.map(make,[(i,B) for i in range(FRAMES)])): s.paste(im,(i%COLS*SIZE[0],i//COLS*SIZE[1]))
        s.convert('RGBA').save(os.path.join(sys.argv[1],name+'.png'),optimize=True)
