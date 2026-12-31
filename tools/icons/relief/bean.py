"""A Bertie Bott's bean, cherry red: smooth sugar in a black outline, two soft lights on it."""
from solid import *
n=1024; k=16; c=C(n); b=comp(n,n); y,x=np.mgrid[0:n,0:n]+.5; X,Y=x/k,y/k
p=curve('41 8.1, 48.6 11, 53.2 18.6, 53.4 26.6, 49.6 36.4, 42.4 45.6, 33 53.6, 25.6 56.3, 16.8 54.2, 11.2 47.6, 10.3 40.4, 13.7 34.2, 20.2 29.7, 25.8 24.5, 29.4 17, 34 10.4',k)
out=c.poly(p); m=1-grow(1-out,1.45*k); m=np.clip((G(m,3)-.5)*3+.5,0,1); over(b,(0,0,0),out)
H=dome(m,11.5*k,.5); H=G(H,10); N=normals(H,1.7); t=N@u(-.30,.42,.86); rim=np.clip(1-N[...,2],0,1)
over(b,ramp(np.clip(.10+.72*t-.10*np.clip((Y-30)/26,-.4,1)+noise(n,n,40,2)*.008,0,1),[(0,(84,4,8)),(.25,(150,8,18)),(.55,(206,14,28)),(.76,(234,30,46)),(.92,(246,58,72)),(1,(255,140,148))]),m)
def spot(X0,Y0,L,W,a,p=2.):
    ca,sa=math.cos(math.radians(a)),math.sin(math.radians(a)); q=(X-X0)*ca+(Y-Y0)*sa; r=-(X-X0)*sa+(Y-Y0)*ca; return np.exp(-((q/L)**2+(r/W)**2)**p)
# light come through the sugar along the far side
arc=np.exp(-((np.hypot((X-28.5)/1.,(Y-23.5)/1.)-19.6)/1.7)**2)*np.exp(-((np.arctan2(Y-23.5,X-28.5)-.62)/.52)**2); over(b,(255,150,150),G(arc,6)*.85*m)
for s in (spot(40.4,22.4,8.4,2.7,-78,1.),spot(24.8,39.8,4.8,2.7,-12,1.)): over(b,(255,176,150),s*.80*m)
for s in (spot(40.7,21.4,6.4,1.55,-78),spot(24.9,39.6,3.3,1.5,-12)): over(b,(255,246,222),G(s,4)*.95*m)
save(b,'bean',(512,512))
