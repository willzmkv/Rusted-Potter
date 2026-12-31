"""The rings of the flying lessons, as light: red where one was missed, green for the next. Broad brush strokes, thin at the sides."""
from solid import *
n=1024; k=16; y,x=np.mgrid[0:n,0:n]+.5; cx,cy=31.8*k,31.6*k; X,Y=(x-cx)/k,(y-cy)/k; th=np.arctan2(Y,X)
ro=1/np.sqrt((X/np.maximum(np.hypot(X,Y),1e-6)/25.6)**2+(Y/np.maximum(np.hypot(X,Y),1e-6)/31.2)**2); R=np.hypot(X,Y)
s=abs(np.sin(th)); thick=2.6+5.4*s**.6                                      # broad above and below
def draw(name,ST,seed,hot):
    b=comp(n,n); t=(ro-R)/thick                                              # 0 at the outer edge, 1 at the inner
    rng=np.random.default_rng(seed); a=(th/(2*np.pi)*2048).astype(int)%2048
    v=np.zeros((512,2048)); g=rng.standard_normal(v.shape)
    st=G(g,(30,95),mode=('nearest','wrap')); st/=st.std(); f=G(rng.standard_normal(v.shape),(13,60),mode=('nearest','wrap')); f/=f.std(); f2=G(rng.standard_normal(v.shape),(60,40),mode=('nearest','wrap')); f2/=f2.std()
    from scipy.ndimage import map_coordinates as MC
    at=lambda q:MC(q,[np.clip((t+.2)/1.4*511,0,511),(th/(2*np.pi)%1)*2048],order=1,mode='grid-wrap')
    S1,S2,S3=at(st),at(f),at(f2); ends=np.exp(-(np.sin(th)/.17)**2)          # the paint gives out at the sides
    e1,e2=[f2[r,a] for r in (90,400)]; lo,hi=.03+.03*e1,.95+.05*e2; m=np.clip((t-lo)*thick*k*.35+.5,0,1)*np.clip((hi-t)*thick*k*.35+.5,0,1)*(1-ends*np.clip(.72+.55*S2+(X>0)*.28,0,1)); m=np.clip(m,0,1)
    lit=np.exp(-((th+2.62)/.30)**2)*.55+np.exp(-((th+.62)/.34)**2)*.34+np.exp(-((th-1.8)/.42)**2)*.26; body=np.sin(np.clip(t,0,1)*np.pi)
    T=np.clip(.34+.16*S1+.11*S2+.05*S3+lit*(.35+.75*body)*np.clip(1+.4*S2,.3,1.6),0,1)
    over(b,hot,G(m,16)*.5); over(b,ramp(T,ST),m); over(b,(255,255,255),np.clip(lit*body-.22,0,1)*np.clip(.6+.5*S2,0,1)*m*.75); save(b,name,(512,512))
draw('ring-missed',[(0,(214,14,0)),(.3,(255,44,8)),(.55,(255,96,56)),(.78,(255,158,120)),(1,(255,232,216))],4,(255,40,10))
draw('ring-next',[(0,(0,150,10)),(.24,(16,240,6)),(.42,(110,252,24)),(.58,(232,255,16)),(1,(255,255,150))],9,(50,255,30))
