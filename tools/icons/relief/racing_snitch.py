from snitch import *; from scipy.ndimage import uniform_filter1d as U
n=1024; k=16; y,x=np.mgrid[0:n,0:n]+.5; b=comp(n,n); q=10.8*k/RAD; cx,cy=40.4*k,32.6*k
ANT=[(0,(16,9,2)),(.18,(70,46,14)),(.38,(146,106,46)),(.56,(206,166,90)),(.74,(246,218,150)),(.88,(255,246,208)),(1,(255,255,246))]
al,be=np.radians(18.5),np.radians(0); PH=np.radians(55)                                         # seen from above: to the right it flies, up is its side
V0=np.array([[0,0,1.],[1,0,0],[0,1,0]]); Ra=np.array([[1,0,0],[0,math.cos(al),math.sin(al)],[0,-math.sin(al),math.cos(al)]]); Rb=np.array([[math.cos(be),0,math.sin(be)],[0,1,0],[-math.sin(be),0,math.cos(be)]]); M3=Rb@Ra@V0
def draw(T,N):
    P=np.stack([T[...,0]*q+cx,cy-T[...,1]*q,T[...,2]*q],-1); Z,A=raster(n,P,N); m=(Z>-1e8)*1.; Nn=A/(np.linalg.norm(A,axis=2,keepdims=True)+1e-9); Nn=np.where(Nn[...,2:]<0,-Nn,Nn); Nn[m<.5]=(0,0,1); Nn=np.dstack([G(Nn[...,i],.8) for i in range(3)]); return Z,m,Nn/np.linalg.norm(Nn,axis=2,keepdims=True)
RX=np.array([[1,0,0],[0,math.cos(PH),-math.sin(PH)],[0,math.sin(PH),math.cos(PH)]]); G0,N0=globe(body(-1)); G0,N0=G0@RX.T,N0@RX.T; Z,bm,N=draw(G0@M3.T,N0@M3.T)
sph=np.sqrt(np.clip((RAD*q)**2-(x-cx)**2-(y-cy)**2,0,None)); D=np.where(bm>.5,np.clip(Z-sph,-6,14),0); A=np.clip(1-1.5*np.clip(G(D,5)-D,0,9)/3.,.1,1)
t=tone(N,A,L=(-.50,.62,.60),base=.12,dif=.64,spec=.6,sharp=22,env=.30)-.30*np.clip(((x-cx)*.85+(y-cy)*.5)/(RAD*q),0,1)
def wing(sg,pts,wide):
    """From its socket, swept back by the speed, which wears away its end."""
    so=M3@RX@np.array([sg*.654,.756,0])*RAD*.99; P=[so]+[((X*k-cx)/q,(cy-Y*k)/q,z) for X,Y,z in pts]; T=bend(spline(P),(-.35,-sg,.25),wide=wide,thick=1.3,flip=sg); Zw,m,Nw=draw(T,rounded(T,30)); return Zw,m,Nw
def lay(Zw,m,Nw,near):
    global b; full=G(np.where(m>.5,1.,0),.7); X=x/k; web=np.clip(G(m,5)*1.5,0,1); D=np.where(m>.5,Zw,0); T=tone(Nw,1-.55*np.clip(web-G(m,2),0,1),L=(-.3,.75,.6),base=.12,dif=.60,spec=.5,sharp=18,env=.30)
    T=np.where(T>.5,.5+(T-.5)*.55,T)*(.92 if near else 1)+.10*near; T=np.where(m>.5,T,.20); a0=np.maximum(full,web*.80)*(web>.25); sm=np.clip((34-X)/16,0,1); S3=(1,70,170)
    f=lambda a:(lambda L:np.where(sm<.5,L[0]*(1-sm*2)+L[1]*sm*2,L[1]*(2-sm*2)+L[2]*(sm*2-1)))([U(a,s,axis=1) if s>1 else a for s in S3])
    MM=f(a0); TT=f(a0*T)/np.maximum(MM,1e-3); r=G(np.random.default_rng(5).standard_normal((n,n)),(2.2,80)); r/=r.std(); fade=np.clip((X-9)/15,0,1); a=np.clip(MM*np.clip(fade+r*.26*sm*fade,0,1),0,1); TT=TT*(1+.12*r*sm)
    edge=np.clip((X-22)/10,0,1); over(b,(0,0,0),G(shift(web,5,9),8)*edge*.5); over(b,(18,10,2),grow((web>.4)*1.,4)*edge); over(b,ramp(TT,ANT),a)
up=wing(1,[(41.2,18.6,10),(37,12.6,8),(30.4,8.8,4),(21,7.2,0),(9,7.4,-4)],.60); dn=wing(-1,[(42.4,41.4,17),(39,47,12),(32.6,52,6),(23,55.4,0),(10,56,-4)],.60)
lay(*up,False); over(b,(0,0,0),G(shift(bm,-6,8),14)*.6); over(b,(14,8,2),grow(bm,5)); 
dm=np.clip(G(dn[1],5)*1.5,0,1); t-=.42*np.clip(G(shift((dm>.3)*1.,7,9),7),0,1); over(b,ramp(t,ANT),np.clip(G(bm,.8),0,1)); lay(*dn,True)
save(b,'racing-snitch',(512,512))
