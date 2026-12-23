"""Architecture kit: windows, houses, towers, stairs, lanterns, trees. Local space: z up, front = -y."""
from geo import *
def arch(w,h,k=10):
    a=np.linspace(0,pi,k); return [(-w/2,0),(w/2,0)]+[(w/2*np.cos(t),h-w/2+w/2*np.sin(t)) for t in a]
FR=np.array([[1,0,0,0],[0,0,-1,0],[0,1,0,0],[0,0,0,1.]])   # xy outline -> xz wall facing -y
def window(g,M,w,h,frame='wood',shut=None,r=None):
    g.prism('glow',arch(w,h),.012,M@FR); o=np.array(arch(w+.012,h+.006)); p=np.column_stack([o[:,0],np.full(len(o),-.014),o[:,1]]); g.tube(frame,p,w*.085,5,M,closed=True)
    g.box(frame,w*.09,.014,h*.97,M@T(0,-.017,0)); g.box(frame,w,.014,w*.08,M@T(0,-.017,h*.42)); g.box(frame,w*1.45,.045,w*.13,M@T(0,-.02,-w*.13))
    if shut:
        for sx in(-1,1):
            m=M@T(sx*w*.56,-.012,0)@R('z',-sx*.45)@T(sx*w*.24,0,0); g.box(shut,w*.46,.012,h*.82,m)
            for i in range(5): g.box(shut,w*.36,.010,h*.055,m@T(0,-.008,h*(.10+.13*i)))
def door(g,M,w,h,mat='wood'):
    g.prism(mat,arch(w,h),.022,M@FR); o=np.array(arch(w+.03,h+.015)); g.tube('stone',np.column_stack([o[1:,0],np.full(len(o)-1,-.018),o[1:,1]]),w*.13,6,M)
    for i in(-1,0,1): g.box(mat,w*.26,.012,h*.80,M@T(i*w*.29,-.026,.01))
    g.ball('brass',w*.06,8,M@T(w*.30,-.042,h*.45)); g.box('stone',w*1.7,.09,.022,M@T(0,-.045,-.022))
    for z in(.22,.68): g.box('iron',w*.8,.006,h*.04,M@T(0,-.034,h*z))
def lantern(g,M,s=1.0,hang=True,mat='brass'):
    m=M@S(s); g.lathe('lamp',[(.012,.02),(.020,.035),(.020,.060),(.010,.075)],10,m)
    g.lathe(mat,[(.0,0),(.030,.0),(.033,.008),(.022,.016)],6,m,smooth=False); g.lathe(mat,[(.036,.078),(.040,.084),(.020,.104),(.008,.112),(.006,.125)],6,m,smooth=False)
    for i in range(6): a=i*pi/3; g.tube(mat,[(.028*np.cos(a),.028*np.sin(a),.012),(.033*np.cos(a),.033*np.sin(a),.082)],.0022,4,m)
    if hang: g.torus(mat,.010,.0025,12,5,m@T(0,0,.134)@R('x',pi/2))
def paperlamp(g,M,s=1.0):
    m=M@S(s); a=np.linspace(-1,1,13); g.lathe('paper',[(.05*np.sqrt(max(0,1-.92*t*t))*(1+.035*(i%2)),.05+.045*t) for i,t in enumerate(a)],14,m); g.cyl('ink',.018,.008,10,m@T(0,0,.092)); g.cyl('ink',.018,.008,10,m@T(0,0,-.002)); g.tube('cloth',[(0,0,0),(0,0,-.05)],[.004,.007],5,m)
def post(g,M,h=.42,s=1.0):
    g.cyl('iron',.020*s,.03,8,M); g.tube('iron',[(0,0,0),(0,0,h)],[.011*s,.007*s],7,M); t=np.linspace(0,1,12); g.tube('iron',np.column_stack([0*t,-.11*s*np.sin(t*pi*.62),h+.055*s*np.sin(t*pi)]),.006*s,6,M)
    e=(-.11*s*np.sin(pi*.62),h+.055*s*np.sin(pi)); lantern(g,M@T(0,e[0],e[1]-.145*s),s); g.ball('brass',.013*s,8,M@T(0,0,h))
def rail(g,pts,h=.10,mat='wood',top='rope',M=None,every=1,sag=.02):
    pts=[np.asarray(p,float) for p in pts]
    for p in pts[::every]: g.cyl(mat,.0085,h,6,(M if M is not None else np.eye(4))@T(*p)); g.ball(mat,.012,7,(M if M is not None else np.eye(4))@T(*(p+(0,0,h+.004))))
    q=pts[::every]
    for z in(.92,.5):
        L=[]
        for a,b in zip(q[:-1],q[1:]):
            for t in np.linspace(0,1,6,endpoint=False): L.append(a+(b-a)*t+np.array([0,0,h*z-sag*4*t*(1-t)]))
        L.append(q[-1]+(0,0,h*z)); g.tube(top,L,.0045,5,M)
def tileroof(g,M,w,d,h,mat='indigo',over=.045):
    """gable roof: ridge along x, slopes to +-y, built from half-round glazed tiles"""
    for sg in(-1,1):
        L=math.hypot(d/2+over,h*(1+2*over/d)); an=math.atan2(h,d/2); m=M@T(0,0,h)@(R('z',pi) if sg>0 else np.eye(4))@R('x',an)@T(0,-L,0)
        g.box(mat,w+2*over,L,.012,m@T(0,L/2,-.012)); n=max(4,int((w+2*over)/.034)); rows=max(3,int(L/.062)); 
        for i in range(n+1):
            x=-(w/2+over)+i*(w+2*over)/n
            for r in range(rows):
                y0=r*L/rows; a=np.linspace(0,pi,6); q=np.array([[(x+.0125*(1-.10*e)*np.cos(t),y0+e*(L/rows*1.12),.002+.0125*np.sin(t)*(1-.10*e)+(1-e)*.004) for t in a] for e in(0,1)]); g.grid(mat,q,m)
                if r==0: g.prism('gold',[(.0125*np.cos(t),.0125*np.sin(t)) for t in a],.004,m@T(x,y0,.006)@FR)
        g.box('wood',w+2*over+.01,.018,.026,m@T(0,.008,-.036))
    t=np.linspace(-1,1,17); g.tube(mat,np.column_stack([t*(w/2+over+.01),0*t,h+.012+.045*np.abs(t)**3.2]),.021,8,M)
    for s in(-1,1): g.ball('gold',.017,9,M@T(s*(w/2+over+.012),0,h+.062))
def house(g,M,w,d,h,seed=0,rh=None,mat='plaster',roof='indigo',front=2):
    r=np.random.default_rng(seed); rh=rh or d*.62; g.box('stone',w+.03,d+.03,.045,M@T(0,0,-.01)); g.box(mat,w,d,h,M@T(0,0,.03),.006); H=h+.03
    for sy in(-1,1):   # gable triangles
        pass
    for sx in(-1,1): g.prism(mat,[(-d/2,0),(d/2,0),(0,rh)],.02,M@T(sx*(w/2-.010)-.01,0,H)@R('z',pi/2)@FR@S(1,1,1))
    bw=.018
    for sx in(-1,1):
        for sy in(-1,1): g.box('wood',bw,bw,h,M@T(sx*w/2,sy*d/2,.03),.003)
    for sy in(-1,1):
        for z in(.03,.03+h*.52,H-bw): g.box('wood',w,bw*.8,bw,M@T(0,sy*d/2,z),.003)
        g.beam('wood',(-w/2,sy*d/2,.05),(-w*.24,sy*d/2,.03+h*.5),bw*.7,M=M)
        g.beam('wood',(w/2,sy*d/2,.05),(w*.24,sy*d/2,.03+h*.5),bw*.7,M=M)
    for sx in(-1,1):
        for z in(.03+h*.52,H-bw): g.box('wood',bw*.8,d,bw,M@T(sx*w/2,0,z),.003)
        g.beam('wood',(sx*w/2,-d/2,H),(sx*w/2,0,H+rh),bw,M=M); g.beam('wood',(sx*w/2,d/2,H),(sx*w/2,0,H+rh),bw,M=M)
        ww=min(.075,d*.26); window(g,M@R('z',sx*pi/2)@T(0,-w/2-.004,.03+h*.60),ww,h*.30,'wood','verdigris'); window(g,M@R('z',sx*pi/2)@T(0,-w/2-.008,H+rh*.16),ww*.62,rh*.34)
    ww=min(.08,w*.2); door(g,M@T(-w*.2 if front>1 else 0,-d/2-.003,.03),min(.085,w*.24),h*.46)
    if front>1: window(g,M@T(w*.22,-d/2-.004,.03+h*.13),ww,h*.29,'wood','verdigris')
    for i in range(front): window(g,M@T((i-(front-1)/2)*w*.46,-d/2-.004,.03+h*.60),ww*.9,h*.28,'wood','verdigris' if front<3 else None)
    window(g,M@R('z',pi)@T(0,-d/2-.004,.03+h*.58),ww,h*.30,'wood','verdigris')
    # flower box, lantern, chimney
    fx=(0 if front==1 else -(front-1)/2*w*.46); g.box('wood',ww*1.5,.03,.022,M@T(fx,-d/2-.030,.03+h*.545))
    for i in range(7): g.ball('moss' if i%2 else 'cloth',.010+.004*r.random(),7,M@T(fx+(i-3)*ww*.2,-d/2-.032+r.normal(0,.005),.03+h*.575+.008*r.random()))
    lantern(g,M@T(-w*.2+min(.085,w*.24)*1.0,-d/2-.035,.03+h*.42),.62); g.tube('iron',[(-w*.2+min(.085,w*.24),-d/2,.03+h*.42+.09),(-w*.2+min(.085,w*.24),-d/2-.035,.03+h*.42+.092)],.003,5,M)
    tileroof(g,M@T(0,0,H),w,d,rh,roof)
    c=M@T(w*.27,d*.20,H+rh*.35); g.box('stone',.06,.06,rh*1.0,c,.004); g.box('stone',.078,.078,.018,c@T(0,0,rh*1.0)); g.cyl('verdigris',.014,.06,8,c@T(0,0,rh*1.0+.015)); g.lathe('verdigris',[(.024,.075),(.026,.08),(.004,.10)],8,c@T(0,0,rh*1.0))
def tree(g,M,h=.3,seed=0,pot=True):
    r=np.random.default_rng(seed)
    if pot: g.lathe('porcelain',[(.030,0),(.040,.005),(.052,.055),(.056,.06),(.056,.068),(.046,.068)],14,M); g.cyl('moss',.046,.012,12,M@T(0,0,.055)); g.torus('indigo',.0465,.004,20,5,M@T(0,0,.03)); M=M@T(0,0,.06)
    t=np.linspace(0,1,9); a=r.random()*6; path=np.column_stack([.10*h*np.sin(t*5+a)*t,.10*h*np.cos(t*4+a)*t,t*h*.8]); g.tube('wood',path,np.linspace(.013,.005,9)*(h/.3)**.7,7,M)
    for i in range(6):
        k=r.integers(4,9); d=np.array([np.cos(i*2.4+a),np.sin(i*2.4+a),.35])*h*r.uniform(.18,.36); e=path[k]+d; g.tube('wood',[path[k],path[k]+d*.5+(0,0,.01),e],[.005,.004,.003],5,M)
        for _ in range(4): q=e+r.normal(0,h*.055,3); leafball(g,M@T(*q),h*r.uniform(.07,.12),r)
    for _ in range(4): leafball(g,M@T(*(path[-1]+r.normal(0,h*.05,3))),h*.12,r)
def leafball(g,M,R0,r):
    n=g.n(46,14); i=np.arange(n)+.5; ph=np.arccos(1-2*i/n); th=pi*(1+5**.5)*i; d=np.column_stack([np.cos(th)*np.sin(ph),np.sin(th)*np.sin(ph),np.cos(ph)*.72]); g.ball('moss',R0*.86,8,M@S(1,1,.72))
    s=R0*.34; V=[];F=[]
    for k,q in enumerate(d):
        z=q/np.linalg.norm(q); m=frame(q*R0*.9,z+r.normal(0,.35,3),r.normal(0,1,3)); L=np.array([(0,-s,0),(s*.5,0,s*.16),(0,s,0),(-s*.5,0,s*.16)]); V.append(L@m[:3,:3].T+m[:3,3]); F.append([4*k,4*k+1,4*k+2,4*k+3])
    V=np.vstack(V); F=np.array(F); g.add('moss',V,F,None,M,False)
def lighthouse(g,M,h=1.35,r0=.30,r1=.19,stripe='indigo',body='porcelain',lens=True,nodes=False,seed=0,ruin=False):
    """tapered tower, spiral ribbon, bracketed gallery, glazed lantern room, copper dome"""
    zz=np.linspace(0,h,24); rad=lambda z:r1+(r0-r1)*(1-z/h)**1.6
    g.lathe('stone',[(r0*1.22,-.05),(r0*1.24,.02),(r0*1.12,.045),(r0*1.10,.09),(r0*1.02,.10)],36,M); g.lathe(body,[(rad(z),z+.05) for z in zz],56,M)
    if stripe:
        t=np.linspace(0,1,g.n(150)); turns=2.4
        for off in(0,pi):
            a=t*turns*2*pi+off; z=.12+t*(h-.16); wd=.052*h; P=[]
            for e,o in((-1,0.0),(-.94,.010),(0,.013),(.94,.010),(1,0.0)): zz2=z+e*wd; q=rad(np.clip(zz2,0,h))+o; P.append(np.stack([q*np.cos(a),q*np.sin(a),zz2+.05],-1))
            g.grid(stripe,np.stack(P,1),M)
            for e in(-1.06,1.06): zz2=z+e*wd; q=rad(np.clip(zz2,0,h))+.004; g.tube('gold',np.stack([q*np.cos(a),q*np.sin(a),zz2+.05],-1),.0042,5,M)
    for i in range(5):
        z=.36+i*(h-.55)/4.3; a=-pi/2+i*1.35; m=M@T(0,0,z)@R('z',a+pi/2)@T(0,-rad(z)-.002,0); window(g,m,.062,.13,'brass')
    door(g,M@R('z',.0)@T(0,-r0*1.0,.055),.13,.25); z=h+.05
    # gallery
    R2=r1*1.95
    for i in range(16):
        a=i*pi/8; t=np.linspace(0,1,8); q=np.column_stack([r1*.98+(R2*.88-r1)*(1-np.cos(t*pi/2)),0*t,z-.12+.11*np.sin(t*pi/2)]); g.tube('brass',q,.0095,6,M@R('z',a)); g.torus('brass',.018,.004,12,5,M@R('z',a)@T(r1+.045,0,z-.035)@R('x',pi/2))
    g.lathe('brass',[(r1*.9,z-.012),(R2*.97,z-.012),(R2,z),(R2,z+.014),(R2*.97,z+.02),(r1*.9,z+.02)],48,M,caps=False); g.lathe('wood',[(r1*.8,z+.021),(R2*.95,z+.021),(R2*.95,z+.026),(r1*.8,z+.026)],48,M,caps=False)
    n=24
    for i in range(n): a=i*2*pi/n; m=M@R('z',a)@T(R2*.94,0,z+.02); g.tube('brass',[(0,0,0),(0,0,.13)],.0042 if i%4 else .007,5,m); 
    for zz2,rr in((.13,.0075),(.09,.0035),(.05,.0035)): g.torus('brass',R2*.94,rr,56,6,M@T(0,0,z+.02+zz2))
    for i in range(0,n,4): g.ball('gold',.013,8,M@R('z',i*2*pi/n)@T(R2*.94,0,z+.168))
    # lantern room
    rl=r1*.92; H=.30; g.lathe('verdigris',[(rl*1.08,z+.02),(rl*1.10,z+.05),(rl*1.02,z+.07)],24,M)
    for i in range(8):
        a=i*pi/4+pi/8; p=np.array([rl*np.cos(a),rl*np.sin(a)]); g.box('brass',.016,.016,H,M@T(*p,z+.06)@R('z',a),.003); b=a+pi/4; q=np.array([rl*np.cos(b),rl*np.sin(b)]); pts=np.array([[*p,z+.08],[*q,z+.08],[*q,z+.05+H],[*p,z+.05+H]]); c=pts.mean(0)*np.array([1,1,0]); o=c/np.linalg.norm(c)*.003
        if g.q>.6: g.hull('glass',np.vstack([pts-o,pts+o]),[(0,1,2,3),(4,5,6,7),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)],M)
        for f in(.36,.68): g.beam('brass',(*p,z+.06+H*f),(*q,z+.06+H*f),.006,M=M)
        g.beam('brass',(*(p+(q-p)*.5),z+.06),(*(p+(q-p)*.5),z+.06+H),.006,M=M)
    if lens:
        keep=g.node
        if nodes: g.node='Lens'; g.piv['Lens']=tuple((M@np.array([0,0,z+.2,1]))[:3])
        c=M@T(0,0,z+.2); g.ball('lamp',.040,16,c)
        for i in range(-4,5):
            rr=.098*math.cos(i*.27); 
            if g.q>.6: g.torus('glass',rr,.0115,48,6,c@T(0,0,i*.022),flat=.8)
            else: g.torus('glow',rr,.007,32,5,c@T(0,0,i*.022))
        for i in range(4): g.tube('brass',[(.104*np.cos(i*pi/2),.104*np.sin(i*pi/2),-.115),(.115*np.cos(i*pi/2),.115*np.sin(i*pi/2),0),(.104*np.cos(i*pi/2),.104*np.sin(i*pi/2),.115)],.005,6,c)
        for s_ in(-1,1): g.torus('brass',.098,.007,40,6,c@T(0,0,s_*.115))
        g.cyl('brass',.03,.075,12,M@T(0,0,z+.02)); g.node=keep
    zd=z+.05+H; dome=[(rl*1.30,zd),(rl*1.34,zd+.012),(rl*1.16,zd+.035),(rl*1.10,zd+.07),(rl*.98,zd+.12),(rl*.74,zd+.17),(rl*.42,zd+.21),(rl*.20,zd+.24),(rl*.17,zd+.29),(rl*.24,zd+.30),(rl*.10,zd+.33)]
    g.lathe('verdigris',dome,48,M)
    for i in range(16): a=i*pi/8; g.tube('brass',[(r*np.cos(a)*1.01,r*np.sin(a)*1.01,zz2+.002) for r,zz2 in dome[2:9]],.0055,5,M)
    g.torus('gold',rl*1.33,.009,48,6,M@T(0,0,zd+.006))
    top=zd+.33; keep=g.node
    if nodes: g.node='Vane'; g.piv['Vane']=tuple((M@np.array([0,0,top,1]))[:3])
    v=M@T(0,0,top); g.tube('gold',[(0,0,-.01),(0,0,.20)],[.008,.004],7,v); g.ball('gold',.020,12,v@T(0,0,.03))
    a=np.linspace(.62,2*pi-.62,40); o=np.column_stack([.062*np.cos(a),.062*np.sin(a)]); b=np.linspace(2*pi-.86,.86,40); i=np.column_stack([.022+.050*np.cos(b),.050*np.sin(b)]); k=len(a)
    P=np.stack([np.column_stack([o,np.full(k,-.005)]),np.column_stack([o,np.full(k,.005)]),np.column_stack([i[::-1],np.full(k,.005)]),np.column_stack([i[::-1],np.full(k,-.005)])]); g.grid('gold',P,v@T(0,0,.225)@R('z',.5)@R('x',pi/2),cu=True)
    star(g,v@T(0,0,.225)@R('z',.5)@R('x',pi/2)@T(.034,0,0),.024); g.node=keep
    return top
def star(g,M,r,mat='gold',n=8):
    a=np.arange(2*n)*pi/n; rr=np.where(np.arange(2*n)%2,r*.36,np.where(np.arange(2*n)%4==0,r,r*.66)); V=np.vstack([np.column_stack([rr*np.cos(a),rr*np.sin(a),0*a]),[0,0,r*.2],[0,0,-r*.2]]); k=2*n
    g.add(mat,V,[(i,(i+1)%k,k) for i in range(k)]+[((i+1)%k,i,k+1) for i in range(k)],None,M,False)
def deck(g,M,w,d,n=None,mat='wood',th=.022):
    n=n or max(3,int(w/.05))
    for i in range(n): g.box(mat,w/n*.93,d*(1+.02*((i*7)%3-1)),th,M@T((i-(n-1)/2)*w/n,0,-th),.003)
    for sy in(-.36,.36): g.box(mat,w*1.01,.028,.03,M@T(0,sy*d,-th-.03),.004)
def bell(g,M,s=1.0,mat='brass'):
    m=M@S(s); g.lathe(mat,[(.0,.0),(.03,-.002),(.055,-.02),(.062,-.06),(.072,-.11),(.095,-.145),(.10,-.155),(.092,-.158),(.078,-.14),(.05,-.05),(.0,-.02)],28,m,caps=False); g.ball(mat,.018,10,m@T(0,0,-.150)); g.tube(mat,[(0,0,-.02),(0,0,-.15)],.005,5,m); g.torus(mat,.018,.006,14,6,m@T(0,0,.014)@R('x',pi/2)); g.torus('gold',.0735,.004,30,5,m@T(0,0,-.108))
def barrel(g,M,s=1.0):
    m=M@S(s); g.lathe('wood',[(.045,0),(.055,.04),(.058,.065),(.055,.09),(.045,.13)],14,m)
    for z in(.022,.108): g.torus('iron',.0515,.004,18,5,m@T(0,0,z),flat=1.6)
def crate(g,M,s=.1):
    g.box('wood',s*.92,s*.92,s*.92,M@T(0,0,s*.04),.003)
    for a in range(4):
        m=M@R('z',a*pi/2)@T(0,-s*.47,0)
        for z in(0,s*.86): g.box('wood',s,s*.08,s*.14,m@T(0,0,z),.002)
        for x in(-1,1): g.box('wood',s*.14,s*.08,s,m@T(x*s*.43,0,0),.002)
        g.beam('wood',(-s*.4,-.001,s*.12),(s*.4,-.001,s*.88),s*.10,s*.06,m)
def rowboat(g,M,L=.5,mat='indigo'):
    t=np.linspace(-1,1,17); u=np.linspace(-1,1,9); w=L*.21*(1-np.abs(t)**2.6)**.75; hz=L*.17
    def surf(o): return np.array([[(ti*L/2*(1-o*.08),wi*(1-o*.10)*np.sin(q*pi/2)*1.0,hz*(1-np.cos(q*pi/2)*(1))+.30*hz*abs(ti)**3+o*.012) for q in u] for ti,wi in zip(t,w+1e-4)])
    A,B=surf(0),surf(1); g.grid(mat,np.concatenate([A,B[:,::-1]],1),M,cv=True)
    for s in(0,-1): g.tube('gold',A[:,s],.007,6,M)
    g.tube('wood',np.vstack([A[:,4]-(0,0,.004)]),.009,6,M)
    for x in(-.22,.05,.26): g.box('wood',.045,L*.36*(1-abs(x*2)**2.6)**.75,.010,M@T(x*L,0,hz*.72))
