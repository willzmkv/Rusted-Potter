"""The Snitch beside the counters: from the front, its wings held out, red gold beneath."""
from snitch import *
W,H_=1024,512; k=16; n=W; y,x=np.mgrid[0:n,0:n]+.5; b=comp(n,n); cx,cy=29.8*k,17.6*k; q=8.3*k/RAD; el=rounded
from solid import rot
RX=rot(8,14,0)
def draw(T,N):
    P=np.stack([T[...,0]*q+cx,cy-T[...,1]*q,T[...,2]*q],-1); Z,A=raster(n,P,N); m=(Z>-1e8)*1.; Nn=A/(np.linalg.norm(A,axis=2,keepdims=True)+1e-9); Nn=np.where(Nn[...,2:]<0,-Nn,Nn); Nn[m<.5]=(0,0,1); Nn=np.dstack([G(Nn[...,i],.8) for i in range(3)]); return Z,m,Nn/np.linalg.norm(Nn,axis=2,keepdims=True)
RG=[(0,(70,12,2)),(.2,(156,62,6)),(.4,(222,142,20)),(.58,(248,196,58)),(.76,(254,226,140)),(1,(255,252,228))]
def wing(sg,pts):
    so=RX@np.array([sg*.654,.756,0])*RAD*.99; P=[so]+[((X*k-cx)/q,(cy-Y*k)/q,z) for X,Y,z in pts]; T=bend(spline(P),(0,1,-.25),wide=.62,thick=1.6,flip=sg); return draw(T,rounded(T,30))
R=wing(1,[(41,16.6,4),(48,14.4,2),(55,11.4,0),(60.6,9.2,-2)]); L=wing(-1,[(18.6,15,4),(11.6,13.,2),(5.6,9.8,0),(2.2,6.4,-2)])
G0,N0=globe(body(1)); Z,bm,N=draw(G0@RX.T,N0@RX.T); sph=np.sqrt(np.clip((RAD*q)**2-(x-cx)**2-(y-cy)**2,0,None)); D=np.where(bm>.5,np.clip(Z-sph,-5,12),0); A=np.clip(1-1.5*np.clip(G(D,4)-D,0,8)/2.6,.12,1)
sil=np.maximum(bm,np.maximum(G(R[1],4)>.12,G(L[1],4)>.12)*1.); over(b,(20,14,10),G(grow(sil,5),9)*.6); over(b,(58,18,4),grow(sil,5))
for Zw,m,Nw in (R,L):
    web=np.clip(G(m,5)*1.6,0,1); T=tone(Nw,1,L=(-.2,.8,.55),base=.16,dif=.46,spec=.35,sharp=18,env=.22); T=np.where(T>.55,.55+(T-.55)*.6,T); spar=np.clip(G(shift(m,0,-10),4)-G(m,4),0,1)
    over(b,ramp(np.where(m>.5,T,.17),RG),np.maximum(np.clip(G(m,.7),0,1),web*.9*(web>.3)))
Y=(y-cy)/(RAD*q); t=tone(N,A,L=(-.25,.82,.50),base=.14,dif=.62,spec=.55,sharp=22,env=.28)-.16*np.clip(Y,0,1); over(b,ramp(t,RG),np.clip(G(bm,.8),0,1)); over(b,(236,70,8),np.exp(-(((x-cx)/(.42*RAD*q))**2+((Y-.48)/.26)**2))*bm*.60*np.clip(A,.3,1))
save(b[:H_],'snitch',(512,256))
