"""The clock's hand, a black blade with its soft shade, and the glow a ring of the flying lessons gives when flown through."""
from solid import *
W,H_=512,1024; k=16; c=C(W,H_); b=comp(W,H_); y,x=np.mgrid[0:H_,0:W]+.5
P=np.array([(16.2,5.),(16.9,9.5),(20.,28.2),(19.3,30.2),(12.9,30.2),(12.2,28.2),(15.5,9.5)])*k; m=c.poly(P)
near0=np.clip(np.minimum(np.minimum(x,W-x),np.minimum(y,H_-y))/(5*k),0,1); near0=near0*near0*(3-2*near0)      # no shade is left where the picture ends
far=G(shift(m,.6*k,1.2*k),26)*.62+G(shift(m*(y/k>20),.4*k,3.2*k),22)*.45+G(m,14)*.4; over(b,(0,0,0),np.clip(far,0,1)*near0)
body=G(m,5.5)*np.clip((y/k-5.)/5.,.0,1)**.6; over(b,(0,0,0),np.clip(body*1.25,0,1))
over(b,(46,45,48),G(np.clip(m-shift(m,.9*k,0),0,1),9)*.5*G(m,6)); save(b,'clock-hand',(256,512))
n=512; k=4; y,x=np.mgrid[0:n,0:n]+.5; X,Y=(x/k-63.4)/23.5,(y/k-64)/27.5; r=(abs(X)**2.1+abs(Y)**2.1)**(1/2.1); s=abs(Y)/np.maximum(np.hypot(X,Y),1e-6)
a=np.exp(-((r-1)/np.where(r<1,.44+.08*s**2,.46))**2)*(.36+.29*s*s*(3-2*s))*np.clip((2.1-r)/.7,0,1)**2      # gone well before the picture ends
a=np.clip(a+(np.random.default_rng(2).random((n,n))-.5)/255*(a>.004),0,1)                                      # a grain too fine to see, so that so faint a shade has no steps
b=np.dstack([a*1.02,a*1.02,a*.87,a]); save(b,'ring-glow',(512,512))
