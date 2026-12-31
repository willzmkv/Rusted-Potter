"""Cut stones: the menu's purple arrows and the red tick, in the light the game gives each side."""
from solid import *
def shade(col,k,tri,rgb):
    """fills a triangle of col, its colour running from corner to corner"""
    n=col.shape[0]; (x0,y0),(x1,y1),(x2,y2)=[(p[0]*k,p[1]*k) for p in tri]; y,x=np.mgrid[0:n,0:n]+.5; D=(y1-y2)*(x0-x2)+(x2-x1)*(y0-y2)
    a=((y1-y2)*(x-x2)+(x2-x1)*(y-y2))/D; q=((y2-y0)*(x-x2)+(x0-x2)*(y-y2))/D; w=np.stack([a,q,1-a-q]); m=w.min(0)>-1e-6
    col[m]=(np.clip(w,0,1)[...,None]*np.array(rgb,float)[:,None,None]).sum(0)[m]
h=lambda t:tuple(int(t[i:i+2],16) for i in (0,2,4))
n=1024; k=16; c=C(n); b=comp(n,n)
A=[]                                                                       # outline, then each side: corners and their colours
T,E,B,N_,I,M=(2.2,2.3),(29.7,15.7),(2.2,29.7),(6.1,15.6),(10.2,15.4),(12.5,7.3)
A.append(([T,E,B,N_],[((T,M,I),('ffbcff','ea9cea','a84ea2')),((M,E,I),('ea9cea','ee94ea','aa52a4')),((T,I,N_),('6a2468','84308a','7c2680')),((B,E,I),('66205f','8a2c8a','74206f')),((B,I,N_),('e07cdc','b45aac','ae48aa'))]))
T,E,B,N_,I,M=(61.8,2.3),(34.2,15.8),(61.8,29.8),(57.9,15.6),(53.8,15.4),(49.,8.6)
A.append(([T,E,B,N_],[((T,M,I),('d676d6','e696e6','aa52a4')),((M,E,I),('e696e6','f8bcf6','b05cac')),((T,I,N_),('6a2468','84308a','7c2680')),((B,E,I),('66205f','8a2c8a','74206f')),((B,I,N_),('dc76d6','b45aac','ae48aa'))]))
L,R,D,N_,I=(35.9,33.9),(61.,33.9),(48.4,47.1),(48.4,36.),(48.4,38.8)
A.append(([L,N_,R,D],[((L,I,D),('c25cbc','bc66b8','fabcf6')),((R,D,I),('6a1c68','7e2280','72186a')),((L,N_,I),('b850b0','741c70','842a80')),((R,N_,I),('d880d4','843084','8a348a'))]))
L,R,D,N_,I=(2.9,61.7),(28.1,61.8),(15.4,49.),(15.2,60.),(15.2,57.2)
A.append(([L,D,R,N_],[((L,I,D),('c060bc','b05cae','fcb8fa')),((R,I,D),('7a1e78','741e74','84288a')),((L,N_,I),('ac48a6','6c1868','78207a')),((R,N_,I),('c260bc','8c388a','843084'))]))
blunt=lambda m,r:np.clip((G(m,r)-.5)*r*1.6+.5,0,1)
y,x=np.mgrid[0:n,0:n]+.5; ink=np.zeros((n,n)); fill=ink.copy(); col=np.zeros((n,n,3))
for P,sides in A:
    q=np.array(P+P[:2],float)*k; ink=np.max([ink,c.stroke(q,3.0*k),c.poly(q[:-2])],0); m=c.poly(q[:-2]); one=np.zeros((n,n,3))
    for t,v in sides: shade(one,k,t,[h(z) for z in v])
    near=EDT(one.sum(2)==0,return_distances=False,return_indices=True); one=one[near[0],near[1]]   # so that the rim takes its side's colour and not black
    col=np.where((grow(m,4)>0)[...,None],one,col); fill=np.maximum(fill,m)
col=np.dstack([G(col[...,i],2.4) for i in range(3)])/255*(1+noise(n,n,14,3)*.018)[...,None]
ink=blunt(ink,13); fill=np.minimum(blunt(fill,7)*1.,1); over(b,(0,0,0),G(ink,10)*.6); over(b,(0,0,0),ink); over(b,np.clip(col,0,1),np.clip((G(fill,3.5)-.5)*2.4+.5,0,1))
save(b,'arrows',(512,512))
n=1024; k=32; c=C(n); b=comp(n,n)
P=[(3.6,16.1),(10.8,12.5),(14.4,16.4),(22.2,7.4),(27.,3.8),(29.1,3.8),(29.1,12.9),(21.9,17.3),(15.7,23.),(14.3,22.9)]
m=c.poly(np.array(P)*k); m=np.clip((G(m,8)-.5)*14+.5,0,1); H=G(dome(m,1.7*k,1.),5); N=normals(H,1.25); y,x=np.mgrid[0:n,0:n]+.5
over(b,(110,0,0),grow(m,4)*.8); t=N@u(-.35,.80,.50); f=(N[...,2]>.96)*1.
over(b,ramp(np.clip(t+noise(n,n,30,3)*.01,0,1),[(0,(176,0,0)),(.25,(214,2,2)),(.46,(255,8,6)),(.72,(255,70,64)),(.88,(255,150,146)),(1,(255,206,202))]),m)
over(b,(255,236,234),G(np.clip(m-shift(m,5,9),0,1),3)*.55*m); over(b,(255,110,100),np.exp(-(((x-25*k)/(3.4*k))**2+((y-9.6*k)/(1.6*k))**2))*.35*m)
save(b,'tick',(256,256))
