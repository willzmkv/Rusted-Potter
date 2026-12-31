"""The Snitch put together: globe, and the model's own wings bent along a spar from each socket. Body axes: x to its side, y up, z forward."""
from solid import *
def load(n):
    b=open(os.path.join(os.environ['SNITCH_MODEL'],n),'rb').read(); k=int.from_bytes(b[80:84],'little'); assert len(b)==84+50*k,n
    return np.frombuffer(b[84:],dtype=np.dtype([('n','<3f4'),('v','<9f4'),('c','<u2')]))['v'].reshape(-1,3,3).astype(float)
CEN=np.array([1.01,-18.12,19.5]); RAD=19.26; UP=u(0,.847,.532)
def body(fwd): F=u(0,-.532,.847)*fwd; X=np.cross(UP,F); return np.array([X,UP,F])
def split(T,l):
    while True:
        e=np.stack([np.linalg.norm(T[:,(i+1)%3]-T[:,i],axis=1) for i in range(3)],1); k=e.argmax(1); big=e.max(1)>l
        if not big.any(): return T
        B=T[big]; j=k[big]; r=np.arange(len(B)); a,b,c=B[r,j],B[r,(j+1)%3],B[r,(j+2)%3]; m=(a+b)/2; T=np.concatenate([T[~big],np.stack([a,m,c],1),np.stack([m,b,c],1)])
def wing(file,root,sgn):
    T=split(load(file),2.2); s=(root-T[...,0])*sgn; v=T[...,1]-T[...,1].min(); return T,s,v,T[...,2]-.7     # along the spar, across, through
_w=wing('Wing_2.stl',-6.9,-1)
L=float(_w[1].max())
def bend(path,back,wide=1.,thick=1.,flip=1,base=1.6):
    """path: points of the spar; back: which way its feathers trail, at each."""
    T,s,v,h=_w; p=np.asarray(path,float); t=np.linspace(0,1,len(p)); d=np.gradient(p,axis=0); d/=np.linalg.norm(d,axis=1)[:,None]; b=np.asarray(back,float)*np.ones_like(p); b-=(b*d).sum(1)[:,None]*d; b/=np.linalg.norm(b,axis=1)[:,None]; n=np.cross(d,b)
    q=np.clip(s/L,0,1); I=lambda a:np.stack([np.interp(q,t,a[:,i]) for i in range(3)],-1)
    O=I(p)+I(b)*((v-base)*wide)[...,None]+I(n)*(h*thick)[...,None]; return O if flip>0 else O[:,::-1]
def globe(B): T=load('Golden_snitch_whole.stl'); return (T-CEN)@B.T,rounded(T)@B.T
def spline(P,m=60):
    P=np.asarray(P,float); t=np.linspace(0,1,len(P)); from scipy.interpolate import PchipInterpolator as Q; return Q(t,P)(np.linspace(0,1,m))
