from solid import *
W,Hh=2048,512; k=8; c=C(W,Hh); y,x=np.mgrid[0:Hh,0:W]+.5; X,Y=x/k,y/k; b=comp(W,Hh); L_=lambda t,w,cl=False:c.stroke(curve(t,k,closed=cl),w)
E=lambda cx,cy,rx,ry,p=2.:np.clip((1-(abs((X-cx)/rx)**p+abs((Y-cy)/ry)**p)**(1/p))*ry*k+.5,0,1)
out=E(128.5,30.7,67.9,29.1,2.08); inn=E(128.5,30.7,66.7,27.7,2.08); lawn=np.where(Y<25.6,E(128.5,25.6,63.2,20.3,2.06),E(128.5,25.6,63.6,22.6,2.0)); rough=noise(Hh,W,(3,7),1); fine=noise(Hh,W,1.6,2); broad=noise(Hh,W,(16,60),3)
over(b,(20,24,30),G(out,9)*.55)
over(b,ramp(np.clip((Y-3)/40,0,1),[(0,(158,166,140)),(.4,(214,210,176)),(1,(240,232,200))]),out)                                     # the pale line round it, brighter in front
over(b,ramp(np.clip(.4+.16*rough+.1*broad,0,1),[(0,(10,18,2)),(.5,(28,38,8)),(1,(66,62,20))]),inn)                                  # its dark side
# the bank in front, of earth and wood, standing round: only the near half of it is seen
edge=25.2+22.6*np.sqrt(np.clip(1-((X-128.5)/64.4)**2,0,1)); low=edge+8.0*np.clip(1-((X-128.5)/66)**2,0,1)**.35+.12*rough; wall=np.clip((Y-edge)*k*.6+.5,0,1)*np.clip((low-Y)*k*.10+.5,0,1)*(Y>30.5)*inn; v=np.clip((Y-edge)/np.maximum(low-edge,.5),0,1); t=(X-128.5)/64.4
blocks=noise(Hh,W,(9,34),8)*.75+noise(Hh,W,(5,14),9)*.3; N=np.dstack([t,.35-.7*v,np.sqrt(np.clip(1-t*t,.02,1))]); N/=np.linalg.norm(N,axis=2,keepdims=True); hx=np.gradient(G(blocks,2),axis=1)*7; N[...,0]-=hx; N/=np.linalg.norm(N,axis=2,keepdims=True)
sheen=np.exp(-((t+.52)/.22)**2)*.20+np.exp(-((t-.66)/.24)**2)*.17; T=.10+.40*np.clip(N@u(-.1,.5,.85),0,1)+sheen+.055*blocks+.008*fine-.30*np.clip((v-.62)/.38,0,1)+.10*np.exp(-((v-.22)/.16)**2)
over(b,ramp(T,[(0,(36,28,4)),(.25,(88,68,18)),(.45,(146,104,36)),(.62,(196,140,58)),(.8,(228,178,92)),(1,(255,226,160))]),wall)
# the grass, flat and worn, darker under the far edge
marks=np.clip(noise(Hh,W,(2.4,11),21)*.5+noise(Hh,W,(5,20),22)*.6-1.15,0,1); blades=noise(Hh,W,(2.6,1.2),7)
g=.56+.018*blades+.030*rough+.030*broad+.10*np.clip(abs(X-128.5)/62,0,1)**3+.06*np.exp(-(((X-104)/38)**2+((Y-15)/8)**2)); over(b,ramp(np.clip(g-.22*marks,0,1),[(0,(48,56,20)),(.35,(80,94,42)),(.56,(104,120,64)),(.75,(120,138,72)),(1,(160,180,104))]),lawn)
rim=np.clip(1-G(shift(lawn,0,13),9),0,1)*lawn; over(b,(26,36,6),np.clip(rim*1.3-.12,0,1)*np.clip((30-Y)/12,0,1)*.95); over(b,(62,54,18),np.clip(1-G(lawn,6),0,1)*lawn*np.clip((Y-30)/8,0,1)*.8*np.clip(.8+.3*rough,0,1))
P_=(192,199,168); worn=np.clip(.88+.10*rough,.4,1); over(b,P_,L_('128.3 6.6, 128.3 46.8',4.0)*worn*.92)
ring=np.concatenate([np.stack([132.2+4.6*np.sin(a),24.6-4.7*np.cos(a)],0)[None] for a in np.linspace(0,np.pi,40)]+[np.stack([124.4-4.6*np.sin(a),24.6+4.7*np.cos(a)],0)[None] for a in np.linspace(0,np.pi,40)]+[np.array([[132.2,19.9]])])*k; over(b,P_,c.stroke(ring,4.0)*worn*.92)
# the bright lip of the bank
lip=c.stroke(np.stack([(xs:=np.linspace(68.5,181.5,200)),25.2+22.7*np.sqrt(1-((xs-128.5)/64.4)**2)],1)*k,[2.5,7,9,10,11,10,9,7,2.5]); over(b,(70,46,16),np.clip(G(shift(lip,0,8),3),0,1)*.55); lh=dome(lip,7,.9); over(b,ramp(tone(normals(lh,1.2),1,L=(-.2,.8,.55),base=.42,dif=.42,spec=.3,env=.10)+.04*rough,[(0,(120,92,58)),(.5,(204,176,136)),(.8,(240,220,192)),(1,(255,248,236))]),lip)
# the ground before the goals, and the goals: three posts of different heights, a hoop on each, seen dark against it
for sx in(-1,1):
    f=lambda p:np.stack([p[:,0] if sx<0 else 257*k-p[:,0],p[:,1]],1)
    ar=G(c.poly(f(curve('86.6 14.4!, 90.8 18, 92.8 23.4, 91.4 28.4, 87.4 32.4, 82.6 36!, 79 34.8, 75.4 31, 73.8 26, 75.8 21.4, 80.6 17.4',k))),1.6); sand=noise(Hh,W,(5,7),30+sx)*.10+noise(Hh,W,2,33)*.05
    over(b,ramp(np.clip(.52+sand+.004*(26-Y),0,1),[(0,(118,128,96)),(.4,(146,154,124)),(.7,(164,170,146)),(1,(190,196,174))]),ar*.94)
    for X0,Y0,X1,Y1 in ((80.4,30.6,78.0,22.2),(82.8,28.6,81.0,16.8),(86.0,24.6,84.6,17.8)):
        d=np.array([X1-X0,Y1-Y0]); l=np.hypot(*d); d/=l; r_=1.35; top=np.array([X1,Y1]); post=f(np.array([(X0,Y0),tuple(top-d*-0+np.array([0,r_*1.15]))])*k); a_=np.linspace(0,2*np.pi,50); hoop=f(np.stack([top[0]+1.05*np.cos(a_),top[1]+r_*np.sin(a_)],1)*k)
        m=np.maximum(c.stroke(post,[4.2,2.8]),c.stroke(hoop,2.7)); over(b,(196,200,176),np.clip(shift(grow(m,1.),2.4,-1.2)-m,0,1)*.55); over(b,ramp(np.clip(.4+.02*(X0*k-x)*(-sx),0,1),[(0,(34,44,12)),(1,(74,86,34))]),m)
over(b,(255,255,226),lawn*np.exp(-(((X-100)/30)**2+((Y-13)/5)**2))*.09)
save(b,'pitch',(1024,256))
