from solid import *
n=1024; k=16; cx,cy,R=31.3*k,31.4*k,28.4*k; y,x=np.mgrid[0:n,0:n]+.5; X,Y=(x-cx)/R,(cy-y)/R; r2=X*X+Y*Y; m=np.clip((1-np.sqrt(r2))*R+.5,0,1); z=np.sqrt(np.clip(1-r2,0,1))
ax=u(-.17,math.cos(math.radians(31)),math.sin(math.radians(31))); off=-.12; w=.132
F=np.dstack([X,Y,z]); B=np.dstack([X,Y,-z]); hf=F@ax-off; hb=B@ax-off
aa=lambda h:np.clip((w-abs(h))*R*.8+.5,0,1)*m
# around the axis, for what is cut in the band
e1=np.cross(ax,[0,0,1.]); e1/=np.linalg.norm(e1); e2=np.cross(ax,e1); 
def band(P,h,side):
    t=np.arctan2(P@e1,P@e2); s=h/w                                   # s: -1..1 across, t: round
    n0=P-ax*(P@ax)[...,None]; n0/=np.linalg.norm(n0,axis=2,keepdims=True)+1e-9
    q=t/(2*np.pi)*27; f=(q-np.round(q))*2*np.pi/27/w; kind=np.round(q).astype(int)%3
    rr=np.hypot(f*.93,s*1.0); d=np.where(kind==0,.62,np.where(kind==1,.42,.2)); g=np.exp(-((rr-d)/.11)**2)*(1.1)            # rings and studs
    edge=np.exp(-((abs(s)-.82)/.07)**2)*.9; H=-(g+edge)+.35*(abs(s)>.88)
    gy,gx=np.gradient(G(H,1.5)); bump=np.dstack([-gx,gy,0*gx])*7
    N=(n0+ax*(s*.42)[...,None])*side+bump; N/=np.linalg.norm(N,axis=2,keepdims=True); return N,np.clip(1+H*.55,.2,1)
IV=[(0,(28,12,4)),(.2,(104,58,12)),(.4,(186,126,30)),(.58,(232,186,84)),(.75,(252,232,172)),(1,(255,253,240))]
b=comp(n,n); over(b,(4,3,8),grow(m,20)*1.)
smoke=noise(n,n,70,8)*.55+noise(n,n,34,9)*.25; d=np.hypot(X*1.0+.02,Y*1.0+.0)
# glass: the dark of the room, the red smoke within, a lavender rim
base=ramp(np.clip(z*1.05,0,1),[(0,(206,196,236)),(.22,(142,130,176)),(.42,(84,76,112)),(.65,(52,44,66)),(1,(40,30,46))]); over(b,base,m)
red=np.clip(1.0-d*1.05+smoke*.16,0,1)**1.5; over(b,ramp(np.clip(.25+red*.75+smoke*.14,0,1),[(0,(70,8,18)),(.5,(150,16,30)),(.8,(206,34,44)),(1,(246,84,76))]),red*m*.93)
N,A=band(B,hb,-1); T=tone(N,A,L=(-.3,.8,.5),base=.25,dif=.5,spec=.35,env=.2); col=ramp(T,IV); veil=np.array([232,70,70])/255
back=col*(.35+.65*np.array([1,.42,.38]))[None,None]; back=back*(1-.45*red[...,None])+veil*.45*red[...,None]; over(b,back,aa(hb)*(.80))
sp=np.clip(noise(n,n,2.2,11)*.5+noise(n,n,9,12)*.5-.9,0,1.5)*np.clip((d-.62)/.3,0,1); over(b,(236,232,255),np.clip(sp,0,1)*.5*m)
N,A=band(F,hf,1); T=tone(N,A,L=(.45,.62,.66),base=.16,dif=.74,spec=.6,sharp=24,env=.25); fb=aa(hf); T*=.34+.66*np.clip((X+1.02)/.62,0,1)
over(b,(10,4,8),np.clip(G(shift(fb,0,16),13),0,1)*.6*m); over(b,(20,10,4),np.clip((w+.018-abs(hf))*R*.8+.5,0,1)*m); over(b,ramp(T,IV),fb)
# what the glass itself shows: lamps and the bright edge
rim=np.clip((d-.80)/.2,0,1)**2.2; up=np.clip(.55+.6*(Y*.9-X*.35),.15,1); over(b,(226,218,255),rim*up*.85*m*(1-.55*fb))
def blob(x0,y0,a,bb,th,s): 
    c,q=math.cos(th),math.sin(th); p=(X-x0)*c+(Y-y0)*q; r=-(X-x0)*q+(Y-y0)*c; return 1/(1+np.exp(((p/a)**2+(r/bb)**2-1)*s))
over(b,(255,255,255),blob(-.40,.60,.25,.10,.62,5)*.92*m); over(b,(255,255,255),blob(-.66,.32,.05,.035,.9,4)*.8*m); over(b,(230,214,255),blob(.36,-.77,.30,.07,.44,2.2)*.75*m)
over(b,(255,160,150),blob(.28,.18,.34,.16,.3,1.2)*.22*m)
save(b,'remembrall',(512,512))
