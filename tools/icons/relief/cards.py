"""The wizard cards' plain parts: the tray their ten pieces go in, a card still to be found, and the gold border."""
from solid import *
def sides(P,x,y): return np.stack([((q[0]-p[0])*(y-p[1])-(q[1]-p[1])*(x-p[0]))/np.hypot(*(q-p)) for p,q in zip(P,np.roll(P,-1,0))])
def blunt(m,r): return np.clip((G(m,r)-.5)*r*1.6+.5,0,1)
# the tray
n=1024; k=16; c=C(n); b=comp(n,n); y,x=np.mgrid[0:n,0:n]+.5
P=np.array([(32,2.4),(61.8,26.6),(50.8,59.8),(13.2,59.8),(2.4,26.6)])*k; out=blunt(c.poly(P),9); d=sides(P,x,y).min(0); m=np.clip((d-1.9*k)/1.5+.5,0,1)*out; o=np.array([31.6,34.8])*k
Q=P+(o-P)*np.array([[.075]]*5); ends=[]
for i in range(5): ends+=[Q[i],(Q[i]+Q[(i+1)%5])/2]
rib=np.max([c.stroke(np.array([o,e]),1.05*k) for e in ends],0); rib=np.maximum(rib,c.disc(o[0],o[1],1.1*k)) if hasattr(c,'disc') else rib
over(b,(0,0,0),out); g=noise(n,n,(1.6,60),3)*.030+noise(n,n,(5,120),4)*.022+noise(n,n,2,5)*.008
well=G(np.maximum(rib,1-m),13); lit=np.clip(shift(rib,7,9)-rib,0,1)
over(b,ramp(np.clip(.52+g-well*.34+(x+y-n)/(n*9),0,1),[(0,(34,33,28)),(.3,(68,67,60)),(.55,(104,103,93)),(1,(152,150,138))]),m)
over(b,(0,0,0),G(lit,3)*.40*m*(1-rib)); Hr=dome(rib,.55*k,1.); over(b,ramp(tone(normals(Hr,1.4),1,L=(-.4,.75,.55),base=.30,dif=.55,spec=.2,sharp=14,env=.1),[(0,(88,82,74)),(.35,(150,142,130)),(.65,(214,205,192)),(1,(250,244,234))]),rib*m)
b[...,3]*=np.clip(1-.38*m*(1-rib)-.16*m*rib,0,1)                                   # the game shows through it
save(b,'card-tray',(512,512))
# a card still to be found: white, for the game tints it
n=512; k=16; c=C(n); b=comp(n,n); y,x=np.mgrid[0:n,0:n]+.5
P=np.array([(16.6,1.),(31.2,12.3),(25.9,30.7),(7.6,30.7),(.9,12.7)])*k; m=blunt(c.poly(P),9); S5=sides(P,x,y); i=S5.argmin(0); d=S5.min(0); w=np.clip(d/(1.5*k),0,1); f=np.clip((d-1.5*k)/1.6+.5,0,1)
T=G(np.array([.90,.84,.88,.97,1.])[i],1.); over(b,(40,40,44),grow(m,3)*.75); over(b,np.repeat((T*(.93+.07*np.sin(w*np.pi)))[...,None],3,2),m)
over(b,np.repeat(np.clip(.905-.02*((x+y)/n-1)+noise(n,n,30,4)*.004,0,1)[...,None],3,2),f*m); over(b,(150,150,156),np.exp(-((d-1.55*k)/2.2)**2)*.55*m); over(b,(255,255,255),np.exp(-((d-1.9*k)/1.6)**2)*.7*m)
save(b,'blank-card',(256,256))
# the border
n=1024; k=16; c=C(n); b=comp(n,n); y,x=np.mgrid[0:n,0:n]+.5
P=np.array([(30.9,13.2),(51.2,27.2),(43.9,50.4),(19.9,50.4),(11.6,28.)])*k; d=sides(P,x,y).min(0)
def ring(w,r): a=np.clip((d+w)/1.5+.5,0,1); return blunt(a,r)*np.clip((w-d)/1.5+.5,0,1)
over(b,(0,0,0),ring(2.6*k,16)); m=ring(1.5*k,9); H=G(dome(m,1.5*k,1.),2)+noise(n,n,14,6)*.5+noise(n,n,40,7)*1.2; N=normals(H,1.15)
over(b,ramp(tone(N,ao(H,(4,12),.6),L=(-.25,.80,.55),base=.16,dif=.52,spec=.45,sharp=18,env=.24)+noise(n,n,60,8)*.02,[(0,(44,32,4)),(.2,(104,82,20)),(.42,(168,138,44)),(.62,(220,188,78)),(.8,(250,226,130)),(1,(255,250,210))]),m)
save(b,'card-border',(512,512))
