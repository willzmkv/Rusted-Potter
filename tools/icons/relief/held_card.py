"""A card Harry has, seen from its back: a five-sided slab of blue enamel, bevelled, lit from the upper left."""
from solid import *
n=512; k=16; c=C(n); b=comp(n,n)
P=np.array([(16.6,.9),(31.5,11.7),(26.2,31.5),(6.6,31.5),(.5,13)])*k; m=c.poly(P); mid=P.mean(0); y,x=np.mgrid[0:n,0:n]+.5
E=[(P[i],P[(i+1)%5]) for i in range(5)]; d=np.stack([((q[0]-p[0])*(y-p[1])-(q[1]-p[1])*(x-p[0]))/np.hypot(*(q-p)) for p,q in E]); i=d.argmin(0); r=d.min(0)
T=np.array([.52,.30,.22,.50,.93])[i]; T=G(T,1.); face=np.clip((r-2.7*k)/1.5+.5,0,1); w=np.clip(r/(2.7*k),0,1)
BL=[(0,(18,14,52)),(.3,(52,44,120)),(.5,(98,88,176)),(.7,(150,140,216)),(.86,(214,206,246)),(1,(252,250,255))]
over(b,(16,14,40),grow(m,3)); over(b,ramp(T*(.80+.28*np.sin(w*np.pi*.9))+noise(n,n,(3,3),2)*.012,BL),m)
g=.52-.10*((x-mid[0])*.4+(y-mid[1]))/(12*k)+noise(n,n,40,4)*.012+noise(n,n,1.5,5)*.008; gl=np.exp(-(((x-9*k)*.55+(y-10*k)*.83)/(2.6*k))**2)*.10
over(b,ramp(np.clip(g+gl,0,1),[(0,(40,36,100)),(.5,(74,72,142)),(.75,(108,104,184)),(1,(160,154,226))]),face*m)
over(b,(20,16,60),np.exp(-((r-2.9*k)/3.)**2)*.65*m); over(b,(170,162,232),np.exp(-((r-3.35*k)/2.)**2)*np.where((i==0)|(i==4),.15,.55)*m)
save(b,'held-card',(256,256))
