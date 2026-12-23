"""The Lantern Snail (负灯者). Faces +Y, z up. `build(g, base)` fills a Geo."""
from buildings import *
from mathutils.bvhtree import BVHTree
from mathutils import Vector
W_=2.6; K=math.log(W_)/(2*pi); D0=1.42; PH0=math.radians(6); C0=np.array([0,-.62,1.60]); TH=17.3
def spiral(th,be,off=0.0,pinch=1.0):
    """point on the shell; th = angle from the aperture, be = angle around the tube (0 = crest)"""
    th,be=np.broadcast_arrays(np.asarray(th,float),np.asarray(be,float)); ph=PH0+th; D=D0*np.exp(-K*th); a=D*.47; fl=np.clip(-th/.30,0,1)**1.6; a=a*(1+.24*fl)
    rib=1+.012*np.cos(th*2*pi/.31)*np.clip(th*3+1,0,1); a=a*rib+off; er=np.stack([0*ph,np.cos(ph),np.sin(ph)],-1); ax=1.30-.02*np.clip(th/6,0,1)
    x=np.sin(be)*a*ax; r=D+a*np.cos(be)*(1+.03*np.cos(2*be)); return C0+er*r[...,None]*np.array([1,1,1])+np.stack([x,0*x,0*x],-1)
def sframe(th,be,off=0.0):
    e=1e-3; p=spiral(th,be,off); t=spiral(th+e,be,off)-spiral(th-e,be,off); b=spiral(th,be+e,off)-spiral(th,be-e,off); n=np.cross(b,t); n/=np.linalg.norm(n); 
    c=C0+np.array([0,np.cos(PH0+th),np.sin(PH0+th)])*D0*math.exp(-K*th)
    if n@(p-c)<0: n=-n
    return p,t/np.linalg.norm(t),b/np.linalg.norm(b),n
# body spline: y, z of the centre, half width, half height
ST=np.array([(-3.30,.075,.035,.040),(-3.0,.10,.12,.075),(-2.6,.16,.24,.13),(-2.0,.25,.41,.20),(-1.2,.35,.56,.28),(-.3,.42,.63,.33),(.6,.45,.62,.35),(1.25,.50,.56,.36),(1.72,.72,.47,.35),(2.06,1.10,.40,.32),(2.28,1.55,.355,.29),(2.42,1.95,.33,.27),(2.52,2.20,.30,.25)])
class CubicSpline:
    """natural cubic spline, numpy only (Blender ships without scipy)"""
    def __init__(s,x,y):
        n=len(x); h=np.diff(x); A=np.eye(n); b=np.zeros_like(y)
        for i in range(1,n-1): A[i,i-1:i+2]=h[i-1],2*(h[i-1]+h[i]),h[i]; b[i]=6*((y[i+1]-y[i])/h[i]-(y[i]-y[i-1])/h[i-1])
        s.x,s.y,s.h,s.m=x,y,h,np.linalg.solve(A,b)
    def __call__(s,t,d=0):
        t=np.asarray(t,float); i=np.clip(np.searchsorted(s.x,t,'right')-1,0,len(s.h)-1); h=s.h[i][...,None]; a=(s.x[i+1]-t)[...,None]; b=(t-s.x[i])[...,None]; m0,m1,y0,y1=s.m[i],s.m[i+1],s.y[i],s.y[i+1]
        if d: return -m0*a*a/(2*h)+m1*b*b/(2*h)+(y1-y0)/h-(m1-m0)*h/6
        return m0*a**3/(6*h)+m1*b**3/(6*h)+(y0/h-m0*h/6)*a+(y1/h-m1*h/6)*b
_s=np.concatenate([[0],np.cumsum(np.hypot(np.diff(ST[:,0]),np.diff(ST[:,1])))]); _s/=_s[-1]; SP=CubicSpline(_s,ST)
def body(s,ang,off=0.0):
    """ang: 0 = up (back), +-pi = belly"""
    s,ang=np.broadcast_arrays(np.asarray(s,float),np.asarray(ang,float)); q=SP(s); d=SP(s,1); t=d[...,:2]/np.linalg.norm(d[...,:2],axis=-1,keepdims=True); n=np.stack([-t[...,1],t[...,0]],-1)
    sn,cs=np.sin(ang),np.cos(ang); x=np.sign(sn)*np.abs(sn)**.86*(q[...,2]+off); h=np.sign(cs)*np.abs(cs)**.92*np.where(cs>0,1,.86)*(q[...,3]+off); return np.stack([x,q[...,0]+n[...,0]*h,np.maximum(q[...,1]+n[...,1]*h,.015)],-1)
def shell_mesh(g):
    n,m=g.n(820),g.n(96); th=np.concatenate([np.linspace(-.30,0,14),np.linspace(0,TH,n)[1:]]); v=np.linspace(0,1,m+1); P=spiral(th[:,None],2*pi*(v-.5)[None]); uv=np.stack(np.broadcast_arrays(np.clip(th,0,None)[:,None]/TH*1.0,v[None]),-1).copy(); uv[...,0]=np.where(th[:,None]<0,-th[:,None]/TH,uv[...,0]); g.grid('shell',P,uv=uv)
    t2=np.linspace(-.29,1.3,30); g.grid('nacre',spiral(t2[:,None],2*pi*(v-.5)[None],-.035)[::-1]); lip=spiral(-.295,np.linspace(-pi,pi,120,endpoint=False),-.016); g.tube('brass',lip,.034,10,closed=True); g.tube('gold',spiral(-.24,np.linspace(-pi,pi,120,endpoint=False),.006),.011,6,closed=True)
    for i in range(44): b=i*2*pi/44; p,t,_,nn=sframe(-.262,b,.012); g.ball('brass',.015,8,T(*p))
    for sx in(-1,1):   # gilded suture where one whorl rests on the next
        t3=np.linspace(6.3,TH-1,g.n(420)); Q=spiral(t3-2*pi,sx*2.02); sc=np.exp(-K*(t3-2*pi)); g.tube('gold',Q,.0125*sc+.002,6)
    # mantle: soft nacre curtain between the lip and the body
    k=g.n(180); b=np.linspace(-pi,pi,k,endpoint=False); top=spiral(-.20,b,-.07); y0=1.02-.80*np.cos(b)*-1; low=np.stack([.60*np.sin(b),.98+.62*np.cos(b),0*b],-1); low[:,2]=.74+.13*np.cos(b)*(np.cos(b)>0)-.10*np.abs(np.sin(b)); L=[]
    for e in np.linspace(0,1,g.n(22)): q=top*(1-e)+low*e; bul=math.sin(e*pi)*.13; q=q+np.stack([np.sin(b),np.cos(b),0*b],-1)*(bul+.030*e*np.sin(b*17+3*e))[:,None]; L.append(q)
    L=np.array(L); g.grid('nacre',L,cv=True); g.tube('gold',L[-3]+(0,0,.0),.008,5,closed=True)
    for e in(5,10,15): g.tube('gold',L[int(e*(len(L)-1)/21)],.004,5,closed=True)
    # gilt brass bands hugging the whorls
    for th0 in(.62,1.24,3.10,4.65,6.2,7.75,9.3,10.85):
        b=np.linspace(-2.35,2.35,g.n(70)); sc=math.exp(-K*th0); P=np.stack([spiral(th0+e*sc**0*.045,b,o*sc) for e,o in((-1,-.01),(-.9,.016),(-.3,.021),(.3,.021),(.9,.016),(1,-.01))],1); g.grid('brass',P)
        for e in(-.7,.7): g.tube('gold',spiral(th0+e*.045,b,.022*sc),.0055*sc,5)
        for q in np.linspace(-2.2,2.2,21): p,_,_,nn=sframe(th0,q,.020*sc); g.ball('gold',.0125*sc,7,T(*p))
def rosewindow(g,sx):
    """clockwork rose in the umbilicus"""
    ps=spiral(np.linspace(9.0,11.2,40),np.full(40,sx*pi/2)); x=np.abs(ps[:,0]).max(); M=T(sx*(x+.02),C0[1],C0[2])@R('y',sx*pi/2); r=.205
    g.cyl('iron',r*1.02,.05,40,M@T(0,0,-.05)); g.lathe('brass',[(r*.98,0),(r*1.16,0),(r*1.18,.02),(r*1.10,.045),(r*1.0,.045)],56,M,caps=False); g.torus('gold',r*1.09,.009,56,6,M@T(0,0,.046))
    for i in range(24): g.ball('gold',.0095,7,M@R('z',i*pi/12)@T(r*1.145,0,.03))
    g.cyl('glow',r*.97,.006,40,M)
    for i in range(12):
        m=M@R('z',i*pi/6); g.box('brass',r*.60,.010,.016,m@T(r*.68,0,.004)); a=np.linspace(0,2*pi,18,endpoint=False); g.tube('brass',np.column_stack([r*.78+r*.15*np.cos(a),r*.15*np.sin(a),0*a+.012]),.006,5,m@R('z',pi/12),closed=True)
    keep=g.node; g.node='Gear'+('L' if sx<0 else 'R'); g.piv[g.node]=tuple((M@np.array([0,0,.03,1]))[:3]); g.gear('brass',r*.50,20,.018,M@T(0,0,.022)); g.gear('gold',r*.27,12,.016,M@T(0,0,.044)); star(g,M@T(0,0,.068),r*.24); g.node=keep
def portholes(g):
    for sx in(-1,1):
        for i in range(15):
            th=.98+i*.62
            if th>9.4: break
            sc=math.exp(-K*th)*1.42; p,t,b,n=sframe(th,sx*1.02,-.004); r=.078*sc; M=frame(p,n,t); g.cyl('iron',r*1.02,.03,24,M@T(0,0,-.022)); g.cyl('glow',r*.96,.006,24,M@T(0,0,.004)); g.lathe('brass',[(r*.90,.004),(r*1.24,-.012),(r*1.28,.012),(r*1.12,.026),(r*.92,.022)],30,M,caps=False); g.torus('gold',r*1.0,.0045*sc,30,5,M@T(0,0,.026))
            for a in(0,pi/2): g.box('brass',r*1.9,.009*sc,.010,M@R('z',a+.4)@T(0,0,.006),.002)
            for k in range(8): g.ball('brass',.0075*sc,6,M@R('z',k*pi/4)@T(r*1.19,0,.014))
def crawler(g):
    ang=np.linspace(-pi,pi,g.n(64),endpoint=False); s=np.linspace(0,1,g.n(150)); g.grid('iron',body(s[:,None],ang[None],-.030),cv=True)
    N=38; sp=np.linspace(.012,.975,N+1); a=np.linspace(-2.12,2.12,g.n(56))
    for i in range(N):
        s0,s1=sp[i],sp[i+1]; ds=s1-s0; mat='verdigris' if i%4==2 else 'brass'; w=SP(s0)[2]/.6; lo=s0-ds*.42; q=np.linspace(0,1,7)
        out=np.stack([body(np.clip(s1+(lo-s1)*e,0,1),a*(1-.03*e),-.004+.046*e*(.35+.65*w)) for e in q]); inn=np.stack([body(np.clip(s1+(lo-s1)*e,0,1),a*(1-.03*e),-.018+.046*e*(.35+.65*w)) for e in q[::-1]]); g.grid(mat,np.concatenate([out,inn]),cu=True)
        edge=body(np.clip(lo,0,1),a*.97,.036*(.35+.65*w)); g.tube('gold' if i%2 else 'brass',edge,.0095*(.4+.6*w),6)
        k=11
        for b in np.linspace(-1.86,1.86,k): p=body(np.clip(lo+ds*.20,0,1),b,.045*(.35+.65*w)-.006); g.ball('gold',.0135*(.35+.65*w),7,T(*p))
        if i%2==0 and (i<13 or i>27):   # little finials along the spine
            p=body(np.clip(lo+ds*.5,0,1),0,.03*w); d=body(np.clip(lo+ds*.5,0,1),0,.2)-p; M=frame(p,d); f=.45+.55*w; g.lathe('gold',[(.026*f,0),(.030*f,.010*f),(.012*f,.028*f),(.019*f,.046*f),(.006*f,.085*f),(0,.105*f)],10,M)
        if 4<i<24:                      # engraved side medallions
            for sx in(-1,1):
                b=sx*1.30; m0=np.clip((s0+lo)/2+ds*.25,0,1); p=body(m0,b,.026*w+.006); n=body(m0,b,.3)-p; M=frame(p,n); r=.036*w; g.cyl('porcelain' if i%2 else 'indigo',r,.012,16,M@T(0,0,-.004)); g.torus('gold',r,.006*w,18,5,M@T(0,0,.004)); star(g,M@T(0,0,.010),r*.62)
    M2=30; sq=np.linspace(.60,.985,M2+1); a2=np.linspace(2.02,2*pi-2.02,g.n(30)); a2=(a2+pi)%(2*pi)-pi
    for i in range(M2):
        lo,hi=sq[i],sq[i+1]; ds=hi-lo; q=np.linspace(0,1,5); out=np.stack([body(np.clip(lo+(ds*1.30)*e,0,1),a2,-.012+.024*e) for e in q]); inn=np.stack([body(np.clip(lo+(ds*1.30)*e,0,1),a2,-.026+.024*e) for e in q[::-1]]); g.grid('porcelain' if i%5 else 'indigo',np.concatenate([out,inn]),cu=True); g.tube('gold',body(np.clip(lo+ds*1.30,0,1),a2,.012),.0058,5)
    # ruffled nacre foot
    L=g.n(420); y=np.linspace(0,1,L); yy=-3.42+y*5.35; w=np.interp(yy,ST[:,0],ST[:,2]); w=np.where(yy>1.25,.56*np.sqrt(np.clip(1-((yy-1.25)/.70)**2,0,1)),w); w=np.where(yy<-3.0,.12*np.sqrt(np.clip(1-((yy+3.0)/.43)**2,0,1)),w)
    for lay,(mat,ext,amp,fr) in enumerate((('nacre',.26,.050,62),('porcelain',.17,.036,48))):
        ring=np.concatenate([np.stack([w,yy],-1),np.stack([-w,yy],-1)[::-1][1:-1]]); d=np.gradient(ring,axis=0); n=np.stack([-d[:,1],d[:,0]],-1); n/=np.linalg.norm(n,axis=1,keepdims=True)+1e-9; n=n*np.sign((n*ring*np.array([1,.02])).sum(1).mean()); arc=np.concatenate([[0],np.cumsum(np.hypot(*np.diff(ring,axis=0).T))]); taper=np.clip(np.interp(ring[:,1],[-3.42,-2.2,1.0,1.95],[.35,1,1,.75]),0,1); P=[]
        for e,z in((-.55,.02),(0,.02),(.35,.022),(.7,.026),(1,.030)):
            q=ring+n*(e*ext*taper)[:,None]; rf=amp*max(0,e)**1.4*taper*np.sin(arc*fr/2.0+.8*np.sin(arc*3.1)); P.append(np.column_stack([q,z+.030*lay+.055*(1-max(0,e))*lay+np.maximum(rf,-.010)+amp*.55*max(0,e)*taper]))
        P=np.stack([np.column_stack([ring[:,0]*.02,ring[:,1]*.96-.03,0*ring[:,1]+.024+.03*lay])]+P); g.grid(mat,np.concatenate([P,P[::-1]-np.array([0,0,.012])]),cu=True,cv=True)
        g.tube('gold',P[-1]+np.array([0,0,-.004]),.0058,5,closed=True)
HP=np.array([0,2.50,2.02]); HS=1.30   # the head group is scaled about the collar
def head(g):
    keep=g.node; g.pre=T(*HP)@S(HS)@T(*-HP); g.node='Head'; g.piv['Head']=(0,2.42,1.95); c=np.array([0,2.66,2.30]); a=np.linspace(-pi/2,pi/2,g.n(44)); b=np.linspace(0,2*pi,g.n(64),endpoint=False)
    A,B=np.meshgrid(a,b,indexing='ij'); d=np.stack([np.cos(A)*np.sin(B),np.cos(A)*np.cos(B),np.sin(A)],-1); fr=np.clip(d[...,1],0,1); lo=np.clip(-d[...,2],0,1)
    P=d*np.array([.345,.43,.33]); P[...,2]-=.075*fr**2; P[...,1]+=.055*fr**3; P[...,0]*=1-.20*fr**2+.07*np.exp(-((d[...,2]+.25)/.3)**2)*fr; P[...,2]*=1-.10*lo; g.grid('porcelain',P+c,cv=True)
    def on(dx,dz,o=0.0):   # point on the face by direction
        q=np.array([dx,math.sqrt(max(0,1-dx*dx-dz*dz)),dz]); f=q[1]; p=q*np.array([.345,.43,.33]); p[2]-=.075*f*f; p[1]+=.055*f**3; p[0]*=1-.20*f*f+.07*math.exp(-((dz+.25)/.3)**2)*f; p[2]*=1-.10*max(0,-dz); return p*(1+o)+c
    t=np.linspace(-1,1,33); g.tube('ink',[on(.44*x,-.30+.17*x*x,.004) for x in t],.0125*(1-.72*np.abs(t)**3)+.002,7)
    for sx in(-1,1):   # cobalt brushwork, inlaid
        for cx,cz,R0,tn,w0 in((.86,.06,.20,1.9,.0085),(.80,.36,.13,1.7,.0065),(.64,.52,.09,1.5,.005)):
            q=np.linspace(0,1,g.n(60)); an=q*tn*2*pi+2.2; rr=R0*(1-q)**.8+.006; g.tube('indigo',[on(np.clip(sx*(cx-.10+r_*math.cos(x)),-.99,.99),cz-.10+r_*math.sin(x),.003) for x,r_ in zip(an,rr)],w0*(1.15-.8*q),6)
        for k in range(3): g.tube('indigo',[on(sx*(.93-.03*k-.25*e),-.34-.07*k+.06*math.sin(e*3),.003) for e in np.linspace(0,1,16)],.0052*np.sin(np.linspace(.3,pi-.1,16))+.0012,5)
        g.grid('blush',np.array([[on(sx*(.51+.115*r_*math.cos(x)),-.20+.075*r_*math.sin(x),.0035-.004*r_**6) for x in np.linspace(0,2*pi,28,endpoint=False)] for r_ in np.linspace(.02,1,7)]),cv=True)
    for sx in(-1,1):
        g.ball('ink',.013,8,T(*on(sx*.44,-.13,.004))); 
        for k in range(3): g.ball('gold',.0075,7,T(*on(sx*(.70+.06*k),-.30+.10*k,.004)))
    g.tube('gold',[on(.02*math.sin(z*7),z,.004) for z in np.linspace(.10,.92,18)],.007,6); r=np.random.default_rng(5)
    for st,di in((.30,1),(.52,-1),(.70,1)):
        x,z=0.0,st; L=[on(x,z,.004)]
        for _ in range(9): x+=di*.055; z+=r.normal(.010,.045); L.append(on(x,z,.004))
        g.tube('gold',L,np.linspace(.0065,.002,len(L)),5)
    # collar and bell
    m=frame((0,2.45,2.03),(0,.28,1)); g.lathe('brass',[(.30,-.05),(.40,-.045),(.43,-.01),(.40,.03),(.31,.045)],56,m,caps=False); g.torus('gold',.425,.012,56,7,m@T(0,0,-.010)); g.lathe('indigo',[(.31,.02),(.27,.05),(.20,.09),(.16,.16)],56,m,caps=False)
    for i in range(40): a_=i*2*pi/40; g.tube('gold',[(r_*math.cos(a_),r_*math.sin(a_),z_+.003) for r_,z_ in((.305,.024),(.27,.052),(.20,.092))],.0035,4,m)
    for i in range(28): g.ball('gold',.013,7,m@R('z',i*2*pi/28)@T(.405,0,.026))
    bell(g,T(0,2.86,1.93),.85); 
    # crown diadem
    for i in range(7):
        an=(i-3)*.36; p=on(.62*math.sin(an),.66+.05*math.cos(an),0); u=p-c; M=frame(p,u); g.lathe('gold',[(.016,0),(.018,.008),(.007,.03),(.012,.05-.006*abs(i-3)),(0,.11-.018*abs(i-3))],8,M)
    for sx in(-1,1):
        # feelers
        t=np.linspace(0,1,16); f=np.column_stack([sx*(.13+.13*t),3.02+.22*t,2.12-.10*t-.05*np.sin(t*4)]); g.tube('brass',f,np.linspace(.030,.015,16),8); g.ball('gold',.030,12,T(*f[-1]))
        for k in range(2,15,2): g.torus('gold',np.interp(k,[0,15],[.031,.017]),.0045,12,5,frame(f[k],f[k+1]-f[k-1]))
        # eyestalk
        g.node='Eye'+('L' if sx<0 else 'R'); g.piv[g.node]=tuple(HP+(on(sx*.44,.60)-HP)*HS); p0=on(sx*.44,.60,-.03); t=np.linspace(0,1,22); st=np.column_stack([p0[0]+sx*(.24*t+.05*np.sin(t*pi)),p0[1]+.05*t+.10*np.sin(t*pi*.9)*t,p0[2]+.62*t]); g.tube('iron',st,np.linspace(.048,.030,22),10)
        for k in range(0,21): rr=np.interp(k,[0,21],[.060,.038]); M=frame(st[k],st[min(k+1,21)]-st[max(k-1,0)]); g.lathe('brass' if k%5 else 'gold',[(rr*.86,-.012),(rr,-.006),(rr,.006),(rr*.86,.012)],16,M)
        e=st[-1]+np.array([sx*.01,.03,.085]); look=np.array([sx*.10,1,-.06]); M=frame(e,look,(-1,0,0)); r0=.142
        g.lathe('porcelain',[(.0,-r0*1.12),(r0*.55,-r0*1.02),(r0*.95,-r0*.60),(r0*1.12,-.01),(r0*1.13,.028),(r0*1.02,.036),(r0*.98,.02)],36,M,caps=False); g.torus('gold',r0*1.09,.012,40,7,M@T(0,0,.026)); g.ball('eye',r0*.99,28,M@T(0,0,-.004))
        fz=lambda q:math.sqrt(max(0,(r0*1.004)**2-q*q))-.004
        g.lathe('iris',[(r0*.44,fz(r0*.44)+.001),(r0*.51,fz(r0*.51)+.002),(r0*.58,fz(r0*.58)+.001)],36,M,caps=False)
        for k in range(12): an=k*pi/6; g.tube('iris',[(q*math.cos(an),q*math.sin(an),fz(q)+.001) for q in np.linspace(r0*.63,r0*(.80 if k%3==0 else .72),4)],.0034,4,M)
        g.ball('spark',r0*.095,10,M@T(r0*.20,r0*.22,fz(r0*.30)),(1,1,.35)); g.ball('spark',r0*.045,8,M@T(-r0*.16,-r0*.18,fz(r0*.24)),(1,1,.35))
        u=np.linspace(0,pi,20); w=np.linspace(.02,.86,8); lid=np.array([[(r0*1.075*np.cos(x),r0*1.075*np.sin(x)*np.cos(y),r0*1.075*np.sin(x)*np.sin(y)-.004) for x in u] for y in w]); lid2=lid*.955; g.grid('brass',np.concatenate([lid,lid2[::-1]]),M@R('x',.12),cu=True); g.tube('gold',lid[-1],.0065,6,M@R('x',.12)); 
        for k in range(5): x=.45+k*.56; q=np.array([np.cos(x),np.sin(x)*np.cos(.86),np.sin(x)*np.sin(.86)])*r0*1.08; g.tube('gold',[q,q*1.10+(0,.010,.012),q*1.16+(0,.030,.014)],[.0045,.003,.0012],5,M@R('x',.12))
        g.node='Head'
    g.node=keep; g.pre=None
def town(g):
    """everything that lives on the crest"""
    th=np.linspace(-.25,TH*.62,420); be=np.linspace(-pi,pi,73); P=spiral(th[:,None],be[None]); a,b=P.shape[:2]; I,J=np.meshgrid(np.arange(a-1),np.arange(b-1),indexing='ij'); f=np.stack([I*b+J,I*b+J+1,(I+1)*b+J+1,(I+1)*b+J],-1).reshape(-1,4); bvh=BVHTree.FromPolygons([Vector(p) for p in P.reshape(-1,3)],f.tolist())
    def H(x,y,d=0.0): h=bvh.ray_cast(Vector((x,y,9)),Vector((0,0,-1))); return h[0].z if h[0] is not None else d
    def terrace(x,y,w,d,z=None,rot=0.0,rails='',mat='wood'):
        c,s=math.cos(rot),math.sin(rot); cor=[(x+c*u*w/2-s*v*d/2,y+s*u*w/2+c*v*d/2) for u in(-1,0,1) for v in(-1,0,1)]; hs=[H(*q) for q in cor]; z=max(max(hs),H(x,y))+.035 if z is None else z; M=T(x,y,z)@R('z',rot); deck(g,M,w,d)
        for q,h in zip(cor,hs):
            if h and z-.62<h<z-.06: g.cyl('wood',.015,z-h-.02,8,T(*q,h-.01))
        # diagonal braces to the shell
        for u in(-1,1):
            for v in(-1,1):
                q=(x+c*u*w/2*.92-s*v*d/2*.92,y+s*u*w/2*.92+c*v*d/2*.92,z-.04); r=(x+c*u*w*.18-s*v*d*.18,y+s*u*w*.18+c*v*d*.18); h=H(*r); 
                if h and .05<q[2]-h<.8: g.beam('wood',q,(*r,h),.022)
        n=int(w/.11);m=int(d/.11)
        if 'f' in rails: rail(g,[(-w/2+i*w/n,-d/2+.015,0) for i in range(n+1)],M=M)
        if 'b' in rails: rail(g,[(-w/2+i*w/n,d/2-.015,0) for i in range(n+1)],M=M)
        if 'l' in rails: rail(g,[(-w/2+.015,-d/2+i*d/m,0) for i in range(m+1)],M=M)
        if 'r' in rails: rail(g,[(w/2-.015,-d/2+i*d/m,0) for i in range(m+1)],M=M)
        return M
    # lighthouse square on the summit
    ly=-.66; lz=H(0,ly)+.05; M=T(0,ly,lz); rr=.62
    g.lathe('stone',[(rr*.55,-.42),(rr*.80,-.20),(rr*.97,-.06),(rr,-.02),(rr,.0),(rr*.97,.012)],48,M); g.lathe('brass',[(rr*1.0,-.05),(rr*1.03,-.04),(rr*1.03,-.015),(rr*1.0,-.005)],48,M,caps=False)
    for i in range(20):
        a=i*2*pi/20; p=(rr*.93*math.cos(a),rr*.93*math.sin(a),.012)
    sk=lambda a:abs((a+pi/2+pi)%(2*pi)-pi)<.30 or abs((a-pi/2+pi)%(2*pi)-pi)<.30
    seg=[];
    for i in range(41):
        a=i*2*pi/40
        if sk(a):
            if len(seg)>2: rail(g,seg,.12,'brass','gold',M,sag=0)
            seg=[]
        else: seg.append((rr*.92*math.cos(a),rr*.92*math.sin(a),.012))
    if len(seg)>2: rail(g,seg,.12,'brass','gold',M,sag=0)
    lighthouse(g,M@T(0,0,.03),1.42,.315,.195,nodes=True); LT=np.array([0,ly,lz+.03+1.42+.25])
    # houses fore and aft
    for (x,y,rot,w,d,h,sd,fr) in((.05,.40,-.12,.40,.34,.40,1,2),(-.56,.02,-1.2,.30,.27,.34,2,1),(.60,-.14,1.35,.32,.28,.46,3,1),(-.10,-1.52,3.05,.42,.34,.36,4,2),(.60,-1.22,2.0,.30,.27,.42,5,1),(-.62,-1.14,-2.1,.33,.28,.32,6,1)):
        rot2=rot+pi if y>0 else rot; m=terrace(x,y,w+.26,d+.30,None,rot,'lr' if abs(x)<.2 else 'lrb'); house(g,m@T(0,.03,0)@R('z',0),w,d,h,sd,front=fr)
        post(g,m@T(w/2+.06,-d/2-.05,0)@R('z',.6),.36,.9) if sd%2 else tree(g,m@T(w/2+.05,-d/2-.05,0),.26,sd)
        (barrel(g,m@T(-w/2-.06,-d/2+.02,0),.9),crate(g,m@T(-w/2-.05,d/2-.06,0)@R('z',.3),.085)) if sd%3 else tree(g,m@T(-w/2-.05,-d/2-.06,0),.22,sd+9)
    # stairs climbing the back of the shell
    st=[]; n=46
    for i in range(n):
        u=i/(n-1); y=-1.84+u*.72; x=.20*math.sin(u*5.2)*(1-u*.3); st.append((x,y,H(x,y,1.0)))
    z=st[0][2]
    for i,(x,y,h) in enumerate(st[:-1]):
        x2,y2,h2=st[i+1]; d=np.array([x2-x,y2-y]); yaw=math.atan2(d[1],d[0])-pi/2; dz=max(h2-h,.004); k=max(1,int(dz/.045)+1)
        for j in range(k): f=j/k; g.box('stone',.20,.045/k+.030,.030,T(x+(x2-x)*f,y+(y2-y)*f,h+dz*f+.004)@R('z',yaw),.004)
        if i%4==0:
            for sx in(-1,1): q=np.array([x,y,h+.03])+np.array([math.cos(yaw),math.sin(yaw),0])*sx*.11; g.cyl('brass',.008,.12,7,T(*q)); g.ball('gold',.012,7,T(*(q+(0,0,.124))))
    for sx in(-1,1):
        L=[]
        for i in range(0,n-1,2): x,y,h=st[i]; d=np.array([st[i+1][0]-x,st[i+1][1]-y]); d/=np.linalg.norm(d); L.append((x+sx*.11*d[1],y-sx*.11*d[0],h+.145))
        g.tube('rope',L,.0075,6)
    # paper lantern garlands
    top=LT+np.array([0,0,-.06])
    for x,y,dz in((.44,.92,.62),(-.44,.86,.62),(.86,-.66,.74),(-.86,-.64,.74),(.44,-1.72,.62),(-.44,-1.70,.62)):
        h=H(x,y,None) ; 
        if h is None: continue
        g.tube('wood',[(x,y,h-.03),(x,y,h+dz)],[.016,.011],7); g.ball('gold',.020,8,T(x,y,h+dz+.01)); a=np.array([x,y,h+dz]); d=a-top; b=top+d/np.linalg.norm(d*np.array([1,1,0]))*.36*np.array([1,1,0]); t=np.linspace(0,1,26); q=b+(a-b)*t[:,None]-np.array([0,0,1])*(.42*4*t*(1-t))[:,None]*.26; g.tube('rope',q,.0050,5)
        for k in range(3,24,4): paperlamp(g,T(*(q[k]-(0,0,.105)))@R('z',k),.80+.18*((k*7)%3))
    # moss and ivy patches
    r=np.random.default_rng(12)
    for _ in range(int(230*min(1,g.q+.2))):
        t0=r.uniform(.7,3.3); b0=r.choice([-1,1])*r.beta(1.6,2.6)*1.5; p,t,b,n=sframe(t0,b0); 
        if n[2]<.12: continue
        leafball(g,frame(p,n)@S(1.35,1.2,.62),r.uniform(.022,.062),r)
    # hanging dinghy on davits at the stern
    p,t,b,n=sframe(2.98,0.0); q=p+n*.34; rowboat(g,T(q[0],q[1]-.03,q[2]-.12),.66)
    for sx in(-1,1):
        t2=np.linspace(0,1,14); base=spiral(2.72,sx*.42); c=np.column_stack([base[0]+(sx*.22-base[0])*t2,base[1]+(q[1]-.03-base[1])*np.sin(t2*pi/2),base[2]+.46*np.sin(t2*pi*.62)]); g.tube('iron',c,np.linspace(.022,.013,14),8); e=c[-1]; g.tube('rope',[e,(sx*.22,q[1]-.03,q[2]-.03)],.005,5); g.cyl('wood',.022,.02,10,T(e[0],e[1],e[2]-.05)@R('y',pi/2))
    # anchor on the left flank, telescope, pipes and gauges on the right
    p,t,b,n=sframe(.92,-1.50); M=frame(p+n*.03,n,(0,0,1)); u=np.linspace(-1.15,1.15,24)
    g.tube('iron',np.column_stack([-.17+0*u-.17*np.cos(u)+.17,.20*np.sin(u),0*u]),.017,8,M); g.tube('iron',[(-.17,0,0),(.26,0,0)],.018,8,M); g.tube('wood',[(.19,-.13,0),(.19,.13,0)],.015,8,M); g.torus('iron',.032,.009,20,6,M@T(.29,0,0))
    top_=spiral(.86,-.60,.03); a0=(M@np.array([.32,0,0,1]))[:3]
    for k in range(13):
        q=a0+(top_-a0)*(k/12); g.torus('iron',.024,.0062,12,5,frame(q+n*.012,np.cross(top_-a0,n) if k%2 else n,top_-a0)@S(1.35,.8,1))
    for k in range(3):
        L=[spiral(.45+.09*k+.55*e,1.50+.13*math.sin(e*6+k),.035+.02*k) for e in np.linspace(0,1.35,26)]; g.tube('brass' if k!=1 else 'verdigris',L,.019-.003*k,9); 
        for e in(3,12,22): g.lathe('gold',[(.021,-.016),(.028,-.012),(.028,.012),(.021,.016)],12,frame(L[e],np.array(L[e+1])-L[e-1]))
    for th0,b0,r0 in((.72,1.80,.058),(1.18,1.82,.044)):
        p,t,b,n=sframe(th0,b0,.03); M=frame(p,n,t); g.cyl('brass',r0,.030,28,M); g.cyl('linen',r0*.86,.004,24,M@T(0,0,.030)); g.torus('gold',r0*.93,.006,28,6,M@T(0,0,.030)); g.beam('ink',(0,0,.037),(r0*.55,r0*.35,.037),.005,M=M); [g.box('ink',r0*.16,.003,.002,M@R('z',k*pi/6)@T(r0*.72,0,.034)) for k in range(12)]
    M=T(.44,-.30,lz+.01)@R('z',2.4); [g.tube('wood',[(0,0,.20),(.09*math.cos(k*2.1),.09*math.sin(k*2.1),0)],.006,6,M) for k in range(3)]; N=M@T(0,0,.21)@R('x',-1.15); g.tube('brass',[(0,0,-.10),(0,0,.02)],.016,10,N); g.tube('brass',[(0,0,.02),(0,0,.15)],.022,12,N); g.torus('gold',.023,.004,16,5,N@T(0,0,.15)); g.torus('gold',.020,.004,16,5,N@T(0,0,.02)); g.cyl('glass',.018,.004,12,N@T(0,0,.151))
    return LT
def orrery(g,LT):
    c=LT; mats=('brass','gold','brass')
    for i,(rr,tx,tz) in enumerate(((.80,1.22,.3),(.93,.62,1.9),(1.06,.24,.2))):
        g.node=f'Ring{i+1}'; g.piv[g.node]=tuple(c); M=T(*c)@R('z',tz)@R('x',tx); k=g.n(120); a=np.linspace(0,2*pi,k,endpoint=False); w=.030; h=.0085
        P=np.stack([np.stack([(rr+u)*np.cos(a),(rr+u)*np.sin(a),0*a+z],-1) for u,z in((-h,-w),(h,-w),(h,w),(-h,w))],1); g.grid(mats[i],P,M,cu=True,cv=True,smooth=False)
        for z in(-w,w): g.torus('gold',rr,.0105,120,6,M@T(0,0,z))
        for q in range(72): an=q*2*pi/72; g.box('gold' if i!=1 else 'ink',.004,.008 if q%6 else .013,.030 if q%6 else .046,M@R('z',an)@T(rr+h,0,-.015 if q%6 else -.023),.001)
        for q in range(12): star(g,M@R('z',q*pi/6+.13)@T(rr+h+.006,0,0)@R('y',pi/2),.020)
        pl=((.0,.062,'porcelain'),(2.2,.040,'verdigris'),(4.1,.050,'indigo')) if i!=1 else ((.9,.075,'shell2'),(3.6,.038,'cloth'))
        for an,r0,m in pl:
            N=M@R('z',an)@T(rr,0,0); m='indigo' if m=='shell2' else m; g.ball(m,r0,22,N); g.torus('gold',r0*1.02,.0045,28,5,N@R('x',.35))
            if r0>.06: g.torus('gold',r0*1.75,.0065,40,5,N@R('x',.9),flat=.4); g.torus('brass',r0*1.48,.0040,40,5,N@R('x',.9),flat=.4)
            if r0<.045: g.torus('gold',r0*1.35,.003,20,5,N@R('y',.8)); g.ball('gold',.010,8,N@R('y',.8)@T(r0*1.35,0,0))
    g.node='Shell'
    M=T(*(c+np.array([0,0,-.24]))); g.torus('brass',1.02,.014,120,8,M); g.torus('gold',1.02,.005,120,5,M@T(0,0,.017))
    for i in range(8): lantern(g,M@R('z',i*pi/4)@T(1.02,0,-.150),.95)
    for i in range(4):     # brackets that carry the outer ring
        a=i*pi/2+pi/4; t=np.linspace(0,1,14); r=.36+.66*t; z=-.24-.11*np.sin(t*pi); g.tube('brass',np.column_stack([r*np.cos(a),r*np.sin(a),z+.0*t])+c,np.linspace(.013,.008,14),8); g.ball('gold',.019,9,T(*(c+np.array([1.02*np.cos(a),1.02*np.sin(a),z[-1]]))))
SR=(3.35,4.55); SC=np.array([0,-.35,0])
def seah(x,y):
    """height of the display sea; also baked into the `sea` texture so foam sits on the crests"""
    h=0*x
    for a,f,am,ph in((.35,1.55,.115,0),(1.25,2.4,.060,1.3),(2.3,3.7,.032,2.1),(-.7,5.6,.018,.4),(.9,9.0,.008,3.3)): u=(x*np.cos(a)+y*np.sin(a))*f+ph+.35*np.sin(x*.9*f**.3+ph)+.3*np.sin(y*.7*f**.3); h=h+am*(2*(1-np.abs(np.sin(u)))**1.0*(.5+.5*np.cos(u*.5))-.5)
    e=np.hypot((x-SC[0])/SR[0],(y-SC[1])/SR[1]); u=np.hypot(x/.95,(y+.75)/2.95); calm=1/(1+np.exp((1.02-u)*13)); wake=.050*np.exp(-((u-1.10)/.055)**2); return (h*calm+wake)*np.clip((1-e)*5.5,0,1)**.7
def base(g):
    g.node='Base'; n,m=g.n(170),g.n(420); r=np.linspace(0,1,n)**.8; a=np.linspace(0,2*pi,m,endpoint=False); X=SC[0]+SR[0]*r[:,None]*np.cos(a); Y=SC[1]+SR[1]*r[:,None]*np.sin(a); Z=seah(X,Y)-.004; P=np.stack([X,Y,Z],-1); uv=np.stack([(X-SC[0])/SR[0]*.5+.5,(Y-SC[1])/SR[1]*.5+.5],-1); g.grid('sea',P[1:],uv=uv[1:],cv=True); s=[]
    e=lambda k,z:np.stack([SC[0]+(SR[0]+k)*np.cos(a),SC[1]+(SR[1]+k)*np.sin(a),0*a+z],-1)
    g.grid('brass',np.stack([e(o,z) for o,z in((-.02,-.05),(.0,-.02),(.05,-.012),(.075,-.04),(.06,-.075),(.03,-.09))]),cv=True); g.grid('wood',np.stack([e(o,z) for o,z in((.03,-.09),(.06,-.10),(.06,-.16),(-.02,-.20),(-.03,-.34),(.10,-.38),(.13,-.41),(.13,-.47),(.10,-.50),(-1.5,-.50))]),cv=True)
    g.tube('gold',e(-.015,-.21),.012,7,closed=True); g.tube('gold',e(-.015,-.325),.012,7,closed=True)
    for i in range(56): an=i*2*pi/56; p=np.array([SC[0]+(SR[0]-.02)*math.cos(an),SC[1]+(SR[1]-.02)*math.sin(an),-.268]); nn=np.array([math.cos(an)/SR[0],math.sin(an)/SR[1],0]); M=frame(p,nn,(0,0,1)); (star(g,M@T(0,0,.004),.036) if i%2 else g.torus('gold',.026,.0055,20,5,M@T(0,0,.004)))
    r=np.random.default_rng(2)
    for _ in range(700):    # spray beads thrown off the crests
        an=r.random()*2*pi; q=math.sqrt(r.uniform(.12,.97)); x,y=SC[0]+SR[0]*q*math.cos(an),SC[1]+SR[1]*q*math.sin(an); h=float(seah(np.array(x),np.array(y)))
        if h>.055: g.ball('porcelain',r.uniform(.006,.020),7,T(x+r.normal(0,.03),y+r.normal(0,.03),h-.03+abs(r.normal(0,.030))))
def build(g,with_base=True):
    g.node='Body'; crawler(g); head(g); g.node='Shell'; shell_mesh(g); [rosewindow(g,s) for s in(-1,1)]; portholes(g); LT=town(g); orrery(g,LT)
    if with_base: base(g)
    return LT
