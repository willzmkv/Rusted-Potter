"""Pictures with real depth, for the art the game drew from solid things: heights and meshes, lit as polished metal.
Each file here draws one picture: python3 tools/icons/relief/ring.py rust/crates/hp2-ui/assets/art
The Snitch and the cup need the model of the Snitch (SNITCH_MODEL=<folder of its .stl files>), the sickle the letters of
Uncial Antiqua (UNCIAL_FONT=<.ttf>, SIL Open Font License); neither is in the repository. Needs numpy, scipy and Pillow."""
import sys,os,math,numpy as np
from PIL import Image,ImageDraw,ImageFont; from scipy.ndimage import gaussian_filter as G,distance_transform_edt as EDT,binary_dilation
def curve(text,k=1,off=(0,0),closed=True,step=14):
    """Points 'x y, x y!' (! is a corner) joined by a Catmull-Rom curve."""
    P=[]
    for t in text.split(','):
        t=t.strip(); c=t.endswith('!'); x,y=map(float,t.rstrip('!').split()); P.append((np.array([x*k+off[0],y*k+off[1]]),c))
    n=len(P); out=[]
    for i in range(n if closed else n-1):
        a,ca=P[i]; b,cb=P[(i+1)%n]; p=P[i-1][0] if closed or i else a; q=P[(i+2)%n][0] if closed or i+2<n else b
        ta=(b-a)*.5 if ca else (b-p)*.5; tb=(b-a)*.5 if cb else (q-a)*.5; l=np.linalg.norm(b-a)
        ta*=min(1,l/(np.linalg.norm(ta)+1e-9)); tb*=min(1,l/(np.linalg.norm(tb)+1e-9))
        for s in np.arange(step)/step: out.append((2*s**3-3*s*s+1)*a+(s**3-2*s*s+s)*ta+(-2*s**3+3*s*s)*b+(s**3-s*s)*tb)
    if not closed: out.append(P[-1][0])
    return np.array(out)
class C:
    def __init__(s,w,h=None): s.w,s.h=w,h or w; s.H=np.zeros((s.h,s.w))
    def blank(s): return np.zeros((s.h,s.w))
    def _d(s,f):
        m=Image.new('L',(s.w*2,s.h*2),0); f(ImageDraw.Draw(m)); return np.asarray(m.resize((s.w,s.h),Image.BOX))/255.
    def poly(s,p): return s._d(lambda d:d.polygon([tuple(q) for q in np.asarray(p)*2],fill=255))
    def stroke(s,p,w):
        """A line of a width, or of widths that change along it, round at its ends."""
        p=np.asarray(p)*2; w=np.interp(np.linspace(0,1,len(p)),np.linspace(0,1,len(np.atleast_1d(w))),np.atleast_1d(w))
        def f(d):
            for a,b,r,q in zip(p,p[1:],w,w[1:]):
                k=max(1,int(np.hypot(*(b-a))/2))
                for t in np.arange(k+1)/k: c=a+(b-a)*t; r_=r+(q-r)*t; d.ellipse((*(c-r_),*(c+r_)),fill=255)
        return s._d(f)
    def disc(s,x,y,r): return s._d(lambda d:d.ellipse((2*(x-r),2*(y-r),2*(x+r),2*(y+r)),fill=255))
def dome(m,r,k=1.):
    """A round edge r wide on a mask, k times as high as it is wide."""
    t=np.clip((EDT(m>.5)-(1-m)*0)/r,0,1); return r*k*np.sqrt(np.clip(1-(1-t)**2,0,1))
def normals(H,s=1.2):
    H=G(H,s); y,x=np.gradient(H); n=np.dstack([-x,y,np.ones_like(H)]); return n/np.linalg.norm(n,axis=2,keepdims=True)
def ao(H,rs=(6,16),k=1.2): return np.clip(1-sum(k*np.clip(G(H,r)-H,0,None)/r for r in rs),.12,1)
def ramp(t,stops):
    t=np.clip(t,0,1); return np.dstack([np.interp(t,[a for a,_ in stops],[c[i] for _,c in stops]) for i in range(3)])/255
GOLD=[(0,(34,16,2)),(.22,(104,58,8)),(.45,(188,122,24)),(.65,(236,180,58)),(.82,(255,226,128)),(1,(255,252,226))]
LEMON=[(0,(30,20,2)),(.22,(104,78,8)),(.45,(190,150,24)),(.65,(238,206,56)),(.82,(254,240,124)),(1,(255,255,222))]
SILVER=[(0,(22,20,16)),(.25,(92,88,78)),(.5,(166,161,148)),(.7,(212,207,194)),(.85,(240,236,224)),(1,(255,254,248))]
def u(*v): v=np.array(v,float); return v/np.linalg.norm(v)
def tone(N,A=1,L=(-.5,.75,.62),base=.1,dif=.5,spec=.5,sharp=30,env=.3):
    """How bright polished metal is: a lamp, its glint, and a room with a bright upper half and a dark floor."""
    L=u(*L); d=np.clip(N@L,0,1); h=u(*(L+np.array([0,0,1]))); s=np.clip(N@h,0,1)**sharp
    ry=2*N[...,2]*N[...,1]; rx=2*N[...,2]*N[...,0]; e=.5+.5*np.sin(np.clip(ry*1.15-rx*.35,-1.4,1.4)*2.2)
    return (base+dif*d+env*e*(.4+.6*d))*A+spec*s*np.sqrt(A)
def noise(h,w,s,seed=1):
    r=np.random.default_rng(seed).standard_normal((h,w)); g=G(r,s,mode='wrap'); return g/g.std()
def comp(w,h): return np.zeros((h,w,4))
def over(b,rgb,a):
    rgb=np.broadcast_to(np.asarray(rgb,float)/(255. if np.max(rgb)>1.5 and np.ndim(rgb)==1 else 1),b.shape[:2]+(3,)); a=np.broadcast_to(a,b.shape[:2])[...,None]; o=a+b[...,3:]*(1-a)
    b[...,:3]=np.where(o>1e-6,(rgb*a+b[...,:3]*b[...,3:]*(1-a))/np.maximum(o,1e-6),0); b[...,3:]=o; return b
def grow(m,r): d=EDT(m<.5); return np.clip(r+.5-d,0,1)
def shift(m,x,y): return np.roll(np.roll(m,round(y),0),round(x),1)
def save(b,name,size=None):
    im=Image.fromarray((np.clip(b,0,1)*255+.5).astype('uint8'),'RGBA')
    if size: im=im.convert('RGBa').resize(size,Image.LANCZOS).convert('RGBA')
    im.save(os.path.join(sys.argv[1],name+'.png'),optimize=True)

def rot(y,x,z):
    y,x,z=np.radians([y,x,z]); c,s=np.cos,np.sin
    Y=np.array([[c(y),0,s(y)],[0,1,0],[-s(y),0,c(y)]]); X=np.array([[1,0,0],[0,c(x),-s(x)],[0,s(x),c(x)]]); Z=np.array([[c(z),-s(z),0],[s(z),c(z),0],[0,0,1]]); return Z@X@Y
def rounded(T,crease=40):
    f=np.cross(T[:,1]-T[:,0],T[:,2]-T[:,0]); k=np.linalg.norm(f,axis=1)+1e-12; u=f/k[:,None]
    q=np.unique(np.round(T.reshape(-1,3),3),axis=0,return_inverse=True)[1].reshape(-1); o=np.argsort(q); b=np.split(o,np.flatnonzero(np.diff(q[o]))+1); N=np.zeros((len(T)*3,3)); cc=np.cos(np.radians(crease))
    for g in b:
        t=g//3; w=(u[t]@u[t].T>cc); N[g]=(w[...,None]*f[t][None]).sum(1)
    return (N/(np.linalg.norm(N,axis=1)[:,None]+1e-12)).reshape(-1,3,3)
def raster(n,P,attr):
    """P: tri x 3 x (x right, y down, z near) in pixels; attr: tri x 3 x k. Gives depth and attributes."""
    Z=np.full((n,n),-1e9); A=np.zeros((n,n,attr.shape[2]))
    for p,a in zip(P,attr):
        lo=np.maximum(np.floor(p[:,:2].min(0)),0).astype(int); hi=np.minimum(np.ceil(p[:,:2].max(0))+1,n).astype(int)
        if (hi<=lo).any(): continue
        ar=(p[1,0]-p[0,0])*(p[2,1]-p[0,1])-(p[1,1]-p[0,1])*(p[2,0]-p[0,0])
        if abs(ar)<1e-9: continue
        x,y=np.meshgrid(np.arange(lo[0],hi[0])+.5,np.arange(lo[1],hi[1])+.5)
        w1=((x-p[0,0])*(p[2,1]-p[0,1])-(y-p[0,1])*(p[2,0]-p[0,0]))/ar; w2=((p[1,0]-p[0,0])*(y-p[0,1])-(p[1,1]-p[0,1])*(x-p[0,0]))/ar; w0=1-w1-w2
        m=(w0>=-1e-6)&(w1>=-1e-6)&(w2>=-1e-6)
        if not m.any(): continue
        z=w0*p[0,2]+w1*p[1,2]+w2*p[2,2]; s=(slice(lo[1],hi[1]),slice(lo[0],hi[0])); m&=z>Z[s]
        Z[s][m]=z[m]; A[s][m]=(w0[...,None]*a[0]+w1[...,None]*a[1]+w2[...,None]*a[2])[m]
    return Z,A
