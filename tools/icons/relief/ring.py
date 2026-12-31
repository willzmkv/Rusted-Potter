from solid import *
n=1024; k=16; c=C(n); cx,cy=29.7*k,29*k; y,x=np.mgrid[0:n,0:n]+.5; r=np.hypot(x-cx,y-cy)/k
R0,R1=15.1,19.7; m=np.clip((R1-r)*k+.5,0,1)*np.clip((r-R0)*k+.5,0,1); mid=(R0+R1)/2; w=(R1-R0)/2; t=(r-mid)/w
bead=np.clip(1-((t+.52)/.48)**2,0,1); H=w*k*(.62*np.sqrt(bead)+np.where(t>-.1,.50*np.clip((1-t)/.55,0,1)**.7,0))                              # a round bar bent to a ring
a=np.arctan2(y-cy,x-cx)
wear=noise(n,n,13,3)*.55+noise(n,n,4,4)*.45; H=H+m*np.where(t>-.1,1,.25)*(wear*.8+noise(n,n,30,5)*1.4)
N=normals(H,1.6); T=tone(N,ao(H*m,(8,),.5),L=(-.35,.85,.45),base=.06,dif=.52,spec=.6,sharp=26,env=.26)-np.where(t>-.1,.16+.09*np.clip(noise(n,n,16,6),-1,2),-.10)-.30*np.exp(-((t+.06)/.09)**2)
OR=[(0,(36,10,2)),(.2,(104,46,6)),(.42,(176,98,12)),(.62,(228,154,28)),(.8,(255,206,84)),(1,(255,246,196))]
b=comp(n,n); over(b,(0,0,0),G(shift(m,34,44),26)*.55); over(b,(0,0,0),G(shift(grow(m,2),26,30),5)*.92); over(b,(24,8,2),grow(m,7)); over(b,ramp(T,OR),m); save(b,'ring',(512,512))
