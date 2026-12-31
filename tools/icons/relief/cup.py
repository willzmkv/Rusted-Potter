from solid import *
W,Hh=1024,2048; k=8; c=C(W,Hh); y,x=np.mgrid[0:Hh,0:W]+.5; X,Y=x/k,y/k
b=comp(W,Hh)
def part(H,M,L=(-.35,.7,.62),d=0,sm=1.6): N=normals(H,sm); return tone(N,ao(H,(6,18),.8),L=L,base=.27,dif=.56,spec=.42,sharp=22,env=.26)+d
P=[]                                                                       # (mask, tone), from the back forward
from snitch import globe,body
el=32.; R3=rot(0,el,0); se,ce=math.sin(math.radians(el)),math.cos(math.radians(el)); GY=209.8
def lay3(T,N,part_of=None,L=(-.42,.66,.62),d=0.,**kw):
    V=T@R3.T; Q=np.stack([(V[...,0]+60.5)*k,(GY-V[...,1])*k,V[...,2]*k],-1); Zz,A=raster(Hh,Q,N@R3.T); Zz,A=Zz[:,:W],A[:,:W]; m=(Zz>-1e8)*1.; Nn=A/(np.linalg.norm(A,axis=2,keepdims=True)+1e-9); Nn=np.where(Nn[...,2:]<0,-Nn,Nn); Nn[m<.5]=(0,0,1)
    Nn=np.dstack([G(Nn[...,q],1.) for q in range(3)]); Nn/=np.linalg.norm(Nn,axis=2,keepdims=True); return Zz,m,Nn
def surf(F,nu,nv):
    """A net of quads from a function of two parameters, both 0 to 1."""
    U,V=np.meshgrid(np.linspace(0,1,nu),np.linspace(0,1,nv),indexing='ij'); P=F(U,V); a,b_,c_,d_=P[:-1,:-1],P[1:,:-1],P[1:,1:],P[:-1,1:]; return np.concatenate([np.stack([a,b_,c_],-2).reshape(-1,3,3),np.stack([a,c_,d_],-2).reshape(-1,3,3)])
# the foot, as the game's own cup has it: a star of four points, each with its ridge, on a thin sole
LEN,r0,top=39.8,5.2,25.; a0=math.atan2(-11.9,38.); tips=[a0+q*np.pi/2 for q in range(5)]
def rout(t):
    q=(t-a0)/(np.pi/2); f=q-np.floor(q); A_=np.array([LEN,0.]); val=.47*LEN*np.array([math.cos(np.pi/4),math.sin(np.pi/4)]); f=np.where(f>.5,1-f,f); ang=f*np.pi/2; c_,s_=np.cos(ang),np.sin(ang); e=val-A_; v_=(A_[0]*e[1]-A_[1]*e[0])/(c_*e[1]-s_*e[0]); back=np.clip(1-abs((t-(a0+1.5*np.pi)+np.pi)%(2*np.pi)-np.pi)/(np.pi/4),0,1); return v_*(1-.42*back)
def foot3(U,V): t=a0+U*2*np.pi; ro=r0+(rout(t)-r0)*V; h=2.2+top*(1-V)**1.75; return np.stack([ro*np.cos(t),h,ro*np.sin(t)],-1)
def sole(U,V): t=a0+U*2*np.pi; ro=rout(t); return np.stack([ro*np.cos(t),2.2*(1-V),ro*np.sin(t)],-1)
F3=surf(foot3,257,40); S3=surf(sole,257,3)
hs=lambda Y:(GY-Y)/ce
SY=[131,134,137,140,144,150,156,162.6,163.4,164.6,167,169,169.8,178,184,186.4,187.4,189.4,190.4]; SR=[13.2,12.2,10.6,9,7.2,5.7,5.1,4.9,5.7,6.1,6.1,5.7,4.9,5.0,5.3,5.6,6.5,6.5,5.6]
def stem3(U,V): Y=131+V*(191.5-131); r=np.interp(Y,SY,SR); t=U*2*np.pi; return np.stack([r*np.cos(t),hs(Y),r*np.sin(t)],-1)
S4=surf(stem3,97,150)
def add(T,cr,d=0.,bright=0.):
    Zz,m,N=lay3(T,rounded(T,cr)); D=np.where(m>.5,Zz,Zz[m>.5].min()); A=np.clip(1-.05*np.clip(G(D,8)-D,0,10),.45,1); P.append((np.clip(G(m,.7),0,1),tone(N,A,L=(-.62,.45,.60),base=.20,dif=.50,spec=.30,sharp=16,env=.20)+d)); return Zz,m,N
add(np.concatenate([S3,F3]),24); add(S4,50)
# our Snitch on the top of it
bx,by,r=61,120,17.2; G0,N0=globe(body(1)); q_=r/19.26; yaw=rot(-16,20,0)
T3=(G0@yaw.T)*q_; V=T3@rot(0,0,0).T; Q=np.stack([(V[...,0]+bx)*k,(by-V[...,1])*k,V[...,2]*k],-1); Zz,A=raster(Hh,Q,(N0@yaw.T)); Zz,A=Zz[:,:W],A[:,:W]; m=(Zz>-1e8)*1.; N=A/(np.linalg.norm(A,axis=2,keepdims=True)+1e-9); N[m<.5]=(0,0,1); N=np.dstack([G(N[...,q],.8) for q in range(3)]); N/=np.linalg.norm(N,axis=2,keepdims=True)
sph=np.sqrt(np.clip((r*k)**2-(x-bx*k)**2-(y-by*k)**2,0,None)); D=np.where(m>.5,np.clip(Zz-sph,-5,12),0); A=np.clip(1-1.5*np.clip(G(D,4.5)-D,0,8)/2.8,.15,1)
P.append((np.clip(G(m,.7),0,1),tone(N,A,L=(-.35,.80,.50),base=.17,dif=.60,spec=.5,sharp=20,env=.28)-.10*np.clip((Y-118)/10,0,1)))
# wings: feathers laid one over another
def feather(root,tip,w,bend=0.):
    a,z=np.array(root,float),np.array(tip,float); v=z-a; l=np.linalg.norm(v); t=np.linspace(0,1,26); nrm=np.array([-v[1],v[0]])/l
    m=a+np.outer(t,v)+np.outer(np.sin(np.pi*t)*bend,nrm); return m*k, np.interp(t,[0,.12,.55,.86,1],[.5,.75,1,.62,.1])*w*k
def wing(sil,F,flip=1):
    sm=c.poly(curve(sil,k)); H=dome(sm,30,.7)
    for a,z,w,be in F:
        q,wd=feather(a,z,w,be); m=c.stroke(q,wd); e=dome(m,max(8,w*k*.8),.62); mid=G(c.stroke(q,1.6),1.2)
        sh=np.clip(G(m,7)-m,0,1); H=np.where(m>.5,np.maximum(H*.30,0)+e*1.15+12-mid*3,H-sh*16)
    barb=np.sin((X*.55*flip+Y)*2.6)*.05
    return sm,part(H*1.0+barb,sm)
RW='72 104!, 72.6 92, 73.8 78, 76 58, 77.6 40, 79.4 25, 81.8 20.4, 84.6 21.2, 86.4 28, 88 42, 90.4 58, 94.4 70, 100 82, 103.6 94, 103.8 104, 100.6 112, 94.6 117.6, 88 119.2, 80 117.4, 74.4 113'
RF=[((78,100),(82,20.6),5.4,-1.2),((82,98),(87.4,38),5,-1.8),((78,104),(80,50),4.6,-1),((86,100),(92,60),4.8,-1.8),((81,108),(86,68),5,-1.8),((88,104),(97.4,75),5,-1.8),((78,110),(81.4,76),4.8,-1),((85,110),(92.4,84),5.2,-1.6),((90,109),(102.6,88),5.2,-2),((80,114),(87.6,94),4.8,-1.8),((86,115),(103.6,99),5,-2.4),((78,113),(93.6,103.4),4.2,-2.4),((82,117),(101,109.6),4.2,-2),((76,110),(83,106),3.2,-1)]
LW='47.6 109!, 45.2 104, 44.8 92, 45.8 74, 46.8 56, 47.6 40, 46.6 26, 43.6 20.6, 40.6 21.4, 39.4 28, 39.2 42, 37.6 58, 35.4 72, 32.8 84, 31.8 96, 33.2 107, 37.4 114, 42.6 117.6, 46.6 114'
LF=[((41,98),(43.2,21),4.4,.6),((44,100),(46,36),3.2,.4),((39,100),(39.6,46),3.2,.6),((42,104),(44.4,58),3.4,.4),((38,104),(36.4,70),3.4,.4),((41,108),(41.6,72),3.6,.4),((36,108),(33.4,86),3.6,.6),((40,112),(39.6,88),3.8,.6),((43.6,112),(44.4,86),3,.2),((43,115),(35,99),3.6,1.2),((45,114),(41.4,102),3,.6)]
P.append(wing(RW,RF)); P.append(wing(LW,LF,-1))
m1,t1=P[-2]; P[-2]=(m1,t1+.42*np.clip(1-(X-np.interp(Y,[20,60,80,100,112],[79,75.6,73.4,72,73]))/6.5,0,1)*np.clip((Y-50)/30,0,1)*np.clip((116-Y)/8,0,1))   # the light on its near edge
sil=np.max([m for m,_ in P],0); over(b,(0,0,0),G(shift(sil,44,20),9)*.42); over(b,(0,0,0),G(grow(sil,3),6)*.5); over(b,(74,46,12),grow(sil,5))
CUP=[(0,(76,46,12)),(.2,(148,104,48)),(.42,(212,168,92)),(.62,(242,206,120)),(.8,(255,238,160)),(1,(255,254,238))]
done=c.blank()
for m,T in P:
    if m is P[2][0]: over(b,(50,26,4),G(shift(m,0,30),12)*done*.6)
    over(b,(60,32,6),np.clip(G(m,9)*1.3-m,0,1)*done*.75); over(b,ramp(T,CUP),m); done=np.maximum(done,m)
save(b,'cup',(512,1024))
