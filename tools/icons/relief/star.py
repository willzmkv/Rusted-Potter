"""The mark of a task: a bevelled star, a flat yellow face with ten sloping sides of orange and red, each catching the light its own way."""
from solid import *
n=1024; k=32; c=C(n); b=comp(n,n); y,x=np.mgrid[0:n,0:n]+.5; cx,cy=16.5*k,15.7*k
def star(R,r): return [(cx+q*k*math.sin(i*math.pi/5),cy-q*k*math.cos(i*math.pi/5)) for i in range(10) for q in [r if i%2 else R]]
def soft(p,r): m=c.poly(p); return np.clip((G(m,r)-.5)*r*2.2+.5,0,1)      # its points a little blunt
O,I=star(9.0,5.9),star(6.0,3.75); outer,face=soft(O,13),soft(I,8)
# the sides from the top point clockwise, as the game's pixels have them
SIDE=[(176,88,26),(238,116,34),(150,44,24),(255,118,24),(196,58,22),(186,54,22),(172,48,24),(214,84,26),(255,124,32),(255,140,40)]
SIDE=[np.array(s,float) for s in SIDE]; col=np.zeros((n,n,3))
a=np.degrees(np.arctan2(x-cx,cy-y))%360; which=(a//36).astype(int)
for i,s in enumerate(SIDE): col[which==i]=s
r=np.hypot(x-cx,y-cy); w=np.zeros((n,n))                                   # 0 at the rim, 1 at the face
for i in range(10):
    f=[]
    for P in (O,I):
        (x1,y1),(x2,y2)=P[i],P[(i+1)%10]; nx,ny=y2-y1,x1-x2; f.append((nx*(x1-cx)+ny*(y1-cy))/(nx*(x-cx)+ny*(y-cy)+1e-6))
    w=np.where(which==i,np.clip((f[0]-1)/np.where(abs(f[0]-f[1])<1e-6,1,f[0]-f[1]),0,1),w)
over(b,(0,0,0),G(grow(outer,26),24)*.92); over(b,(40,10,2),grow(outer,5))
col=np.dstack([G(col[...,i],1.2) for i in range(3)])*(.80+.30*w)[...,None]
over(b,np.clip(col/255,0,1),outer)
edge=lambda m,q:np.clip(m-shift(m,*q),0,1)
over(b,(255,206,120),G(edge(outer,(5,6)),2)*.75*outer); over(b,(70,12,4),G(edge(outer,(-5,-6)),3)*.55*outer)
# the ridges where two sides meet
for i in range(10): over(b,(255,196,96) if i in (0,8,9,1) else (246,120,44),G(c.stroke(np.array([O[i],I[i]]),4),1.5)*outer*(1-face)*.55)
over(b,(110,26,4),G(grow(face,5),4)*(1-face)*.55*outer)
g=np.clip(1.-(r/(6.1*k))*.62-(y-cy)/(24*k),0,1)
over(b,ramp(g,[(0,(255,176,34)),(.3,(255,206,24)),(.62,(255,234,24)),(1,(255,246,92))]),face)
over(b,(255,255,214),G(edge(face,(4,5)),1.6)*.9*face); over(b,(214,112,10),G(edge(face,(-4,-5)),2.4)*.6*face)
save(b,'star',(256,256))
