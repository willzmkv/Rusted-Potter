"""The racing broom that shows how fast Harry can still go: twigs bound to a bent shaft, all of it gilt."""
from solid import *
W,H_=2048,512; k=8; c=C(W,H_); y,x=np.mgrid[0:H_,0:W]+.5; b=comp(W,H_); X,Y=x/k,y/k
AM=[(0,(52,28,2)),(.2,(116,70,4)),(.4,(182,120,10)),(.58,(224,160,24)),(.76,(250,204,74)),(1,(255,246,190))]
ax=curve('86 38.6, 104 38.7, 111 38.6, 117 37.2, 122.6 33.6, 128 28.6, 134.4 23.4, 139.6 18.3!, 150 17.7, 176 17.6, 206 17.6',k,closed=False); wd=np.interp(np.linspace(0,1,len(ax)),[0,.3,1],[1.75,1.7,1.75])*k
sh=c.stroke(ax,wd); Hs=dome(sh,1.7*k,1.)+noise(H_,W,(1.6,22),3)*.8
fl=c.poly(curve('204 15.6!, 236.6 15.6!, 232.4 23, 228.4 28.4!, 222 27.6, 213 22.6, 207.4 19.4!',k)); Hf=dome(fl,1.9*k,.9)+noise(H_,W,(2,16),4)*.8
b0=grow(np.maximum(sh,fl),4)
sil=c.poly(curve('16.6 38.6!, 26 33.6, 38 29.6, 50 28.6, 60 30.6, 70 34, 72.6 34.8!, 72.6 42!, 66 43.6, 56 48, 46 50.4, 36 48.6, 26 43.6',k)); Hh=dome(sil,40,.5); rng=np.random.default_rng(7); M=sil.copy()
for i in rng.permutation(120):
    f=(i/119-.5)*2; ln=rng.uniform(.62,1.06)*(1-.10*abs(f)); r=np.array([71.6,38.4+f*3.2]); tip=np.array([71.6-54*ln,38.7+f*(8.6+rng.uniform(-3,2.4))*(1-.35*ln)]); mid=np.array([71.6-26*ln,38.6+f*10.6+rng.uniform(-.8,.8)])
    p=curve(','.join(f'{v[0]} {v[1]}' for v in (r,(r+mid)/2+np.array([0,f*1.]),mid,(mid+tip)/2+np.array([0,f*.8]),tip)),k,closed=False); m=c.stroke(p,[4.6,5.2,4.6,3.2,.8]); e=dome(m,4.8,1.); Hh=np.where(m>.5,Hh*.55+e*1.5+rng.uniform(4,10),Hh-np.clip(G(m,3)-m,0,1)*3); M=np.maximum(M,m)
band=c.blank(); Hb=c.blank()
for i in range(4): m=c.stroke(np.array([(74.2+i*3.9,33.9+i*.35),(74.2+i*3.9,43.2-i*.35)])*k,1.75*k); band=np.maximum(band,m); Hb=np.maximum(Hb,dome(m,1.75*k,1.))
core=c.poly(np.array([(71.6,34.4),(88,35.6),(88,41.6),(71.6,42.8)])*k); cord=c.stroke(curve('80 43, 78.6 46.6, 76.4 51.6',k,closed=False),[6,5,2])
everything=np.max([sh,fl,M,band,core,cord],0); over(b,(0,0,0),G(grow(everything,3),6)*.5); over(b,(46,26,2),grow(everything,3.5))
def put(m,H,d=0.,s=1.1): over(b,ramp(tone(normals(H,s),ao(H,(4,12),.6),L=(-.25,.85,.5),base=.22,dif=.46,spec=.42,sharp=18,env=.24)+d,AM),m)
put(cord,dome(cord,5,1.)); put(sh,Hs,-.02); put(fl,Hf); gl=c.poly(curve('213 19, 222 18.6, 232 18.4!, 228 23.6, 221 23.4',k)); over(b,(255,250,214),G(gl,7)*np.clip(.65+noise(H_,W,(2,12),6)*.4,0,1)*.85*fl)
put(M,Hh); over(b,(70,40,2),core*.95); put(band,Hb,.04)
over(b,(255,236,150),np.exp(-((Y-17.0)/.42)**2)*sh*(X>141)*.55); save(b,'broom',(1024,256))
