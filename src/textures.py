"""Hand-written procedural textures (numpy only). Every tile is seamless because the noise is built in Fourier space."""
import numpy as np, sys, os
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage as ndi
OUT=sys.argv[1]; os.makedirs(OUT,exist_ok=True); rng=np.random.default_rng(7)
def fnoise(h,w,beta=2.0,lo=1,hi=1e9,seed=0,ax=1.0):
    r=np.random.default_rng(seed); fy=np.fft.fftfreq(h)*h; fx=np.fft.rfftfreq(w)*w
    f=np.hypot(fy[:,None],fx[None]*ax).astype(np.float32); f[0,0]=1
    a=f**(-beta/2)*((f>=lo)&(f<=hi)); a[0,0]=0
    n=np.fft.irfft2(a*np.exp(2j*np.pi*r.random(a.shape)),s=(h,w)).astype(np.float32)
    n-=n.mean(); n/=n.std()+1e-9; return n
sig=lambda x:1/(1+np.exp(-x)); ss=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
def mix(a,b,t): return a+(b-a)*t[...,None]
C=lambda *c:np.array(c,np.float32)
def normal(h,k):
    gx=(np.roll(h,-1,1)-np.roll(h,1,1))*k; gy=(np.roll(h,-1,0)-np.roll(h,1,0))*k
    n=np.stack([-gx,gy,np.ones_like(h)],-1); return n/np.linalg.norm(n,axis=-1,keepdims=True)
def srgb(x): x=np.clip(x,0,1); return np.where(x<=.0031308,x*12.92,1.055*x**(1/2.4)-.055)
def save(name,alb,rough,metal,h,k,ao=None,q=94):
    """alb is given in sRGB; ORM is packed the glTF way: R=AO G=roughness B=metal"""
    Image.fromarray((np.clip(alb,0,1)*255+.5).astype(np.uint8)).save(f'{OUT}/{name}_albedo.jpg',quality=q,subsampling=0)
    ao=np.ones_like(h) if ao is None else ao
    Image.fromarray((np.clip(np.stack([ao,rough,metal*np.ones_like(h)],-1),0,1)*255).astype(np.uint8)).save(f'{OUT}/{name}_orm.jpg',quality=q,subsampling=0)
    Image.fromarray(((normal(h,k)*.5+.5)*255).astype(np.uint8)).save(f'{OUT}/{name}_normal.jpg',quality=q,subsampling=0)
    print(name,flush=True)
S=1024
def scratches(n,seed,L=(40,260)):
    r=np.random.default_rng(seed); im=Image.new('L',(S*2,S*2),0); d=ImageDraw.Draw(im)
    for _ in range(n):
        x,y=r.random(2)*S*2; a=r.random()*np.pi*2; l=r.uniform(*L); 
        for ox in(-S*2,0,S*2):
            for oy in(-S*2,0,S*2): d.line([x+ox,y+oy,x+ox+np.cos(a)*l,y+oy+np.sin(a)*l],fill=int(r.uniform(60,255)),width=1)
    return np.asarray(im.resize((S,S),Image.LANCZOS),np.float32)/255
def tiles():
    big,mid,fine=fnoise(S,S,2.6,1,60,1),fnoise(S,S,1.6,6,300,2),fnoise(S,S,.6,60,512,3); sc=scratches(900,4)
    # brass: warm metal, brown tarnish in the lows, tiny green bloom
    t=ss(-.2,1.6,big+.35*mid); g=ss(1.35,2.3,fnoise(S,S,2.2,2,120,5)+.3*mid)
    a=mix(np.broadcast_to(C(.86,.64,.30),(S,S,3)),C(.42,.26,.12),t*.75); a=mix(a,C(.27,.47,.41),g*.65); a=a*(1+.05*fine[...,None]*.5)+sc[...,None]*.10
    save('brass',a,.27+.22*t+.35*g+.04*fine-.08*sc,1-.8*g,.35*mid+.12*fine-.8*sc+.5*g,.6)
    # copper with verdigris
    v=ss(-.55,.75,fnoise(S,S,2.4,1,160,8)+.4*mid)
    a=mix(np.broadcast_to(C(.66,.36,.22),(S,S,3)),C(.30,.58,.52),v); a=mix(a,C(.62,.80,.72),ss(.8,2,fnoise(S,S,1.8,4,300,9))*v*.6)
    save('verdigris',a+.02*fine[...,None],.38+.42*v+.04*fine,1-.92*v,.5*v+.25*mid*v+.1*fine,.9)
    # dark iron
    a=np.broadcast_to(C(.10,.105,.125),(S,S,3))*(1+.18*mid[...,None])+sc[...,None]*.12; r=ss(.9,2,big+.4*mid); a=mix(a,C(.33,.16,.08),r*.7)
    save('iron',a,.46+.25*r+.05*fine,.92-.6*r,.4*mid+.25*fine,.7)
    # gold leaf
    a=np.broadcast_to(C(.98,.77,.36),(S,S,3))*(1+.05*mid[...,None]); save('gold',a,.20+.07*np.abs(mid)+.02*fine,np.ones((S,S)),.35*mid+.1*fine,.5)
    # weathered wood, grain runs along u
    y=np.arange(S)[:,None]/S; x=np.arange(S)[None]/S
    gr=fnoise(S,S,1.7,3,400,11,ax=9.0); w=np.sin(2*np.pi*(7*y+.35*fnoise(S,S,3,1,8,12,ax=3)))*.5+.5; k=ss(.2,1.8,gr)
    a=mix(np.broadcast_to(C(.50,.34,.22),(S,S,3)),C(.25,.15,.10),np.clip(.45*w+.55*k,0,1)); a=mix(a,C(.52,.50,.46),ss(.6,2.2,big)*.45)
    save('wood',a,.62+.12*w+.04*fine,np.zeros((S,S)),-1.0*k-.3*w+.15*gr,1.1)
    # sea stone with lichen
    m1=fnoise(S,S,2.0,2,400,14); vo=voronoi(S,46,15); cr=ss(.055,.0,vo)
    a=mix(np.broadcast_to(C(.46,.48,.54),(S,S,3)),C(.26,.28,.36),sig(1.4*m1)); a=mix(a,C(.70,.69,.64),ss(1.1,2.4,mid)*.6); a=mix(a,C(.33,.44,.31),ss(.5,1.6,fnoise(S,S,2.6,1,60,16))*.55); a*=(1-.55*cr)[...,None]
    save('stone',a,.80+.05*fine,np.zeros((S,S)),1.1*m1+.25*fine-3*cr,1.0,1-.5*cr)
    # moss / foliage
    m=fnoise(S,S,1.1,20,512,18); a=mix(np.broadcast_to(C(.17,.30,.17),(S,S,3)),C(.46,.58,.27),sig(1.6*m)); a=mix(a,C(.20,.42,.40),ss(0,2,big)*.4)
    save('moss',a,.86+.04*fine,np.zeros((S,S)),1.6*m,1.3,.75+.25*sig(2*m))
    # plaster wall, limewashed, slightly blue in the shadows
    a=mix(np.broadcast_to(C(.90,.86,.78),(S,S,3)),C(.66,.66,.68),ss(.1,2,big+.3*mid)*.7); st=ss(.7,2,fnoise(S,S,2,2,200,20,ax=.18)); a=mix(a,C(.55,.45,.36),st*.35)
    save('plaster',a,.78+.05*fine,np.zeros((S,S)),.6*mid+.35*fine,.6)
    # plain porcelain: ivory glaze with hairline crackle
    v1,v2=voronoi(S,60,21),voronoi(S,240,22); c=ss(.018,0,v1)*.8+ss(.016,0,v2)*.35
    a=np.broadcast_to(C(.945,.93,.885),(S,S,3))*(1+.012*big[...,None]); a=mix(a,C(.62,.54,.44),np.clip(c,0,1)*.42)
    save('porcelain',a,.13+.05*c+.012*fine,np.zeros((S,S)),.12*big-.25*c,.35)
    # indigo glaze for roofs
    a=mix(np.broadcast_to(C(.07,.13,.33),(S,S,3)),C(.17,.33,.55),sig(big+.4*mid)); a=mix(a,C(.55,.66,.72),ss(1.7,2.6,mid)*.35)
    save('indigo',a,.20+.08*sig(mid)+.02*fine,np.zeros((S,S)),.35*mid+.08*fine,.5)
    # rope
    d=np.sin(2*np.pi*(8*x+8*y)); a=mix(np.broadcast_to(C(.44,.35,.24),(S,S,3)),C(.74,.64,.47),d*.5+.5)*(1+.06*fine[...,None]); save('rope',a,.88+.03*fine,np.zeros((S,S)),1.6*np.abs(d)+.3*fine,1.2)
    # soft mantle: nacre / mother of pearl
    p=fnoise(S,S,2.8,1,30,24); h=np.stack([.5+.5*np.sin(p*2.2+o) for o in(0,2.1,4.2)],-1); a=C(.70,.72,.76)*(.88+.12*h)+C(.05,.03,.05)*h
    save('nacre',a,.24+.05*sig(mid),.25*np.ones((S,S)),.4*p+.1*mid,.4)
def voronoi(S,n,seed):
    """distance to the nearest cell border, tileable"""
    from scipy.spatial import cKDTree
    r=np.random.default_rng(seed); p=r.random((n,2)); q=np.concatenate([p+[i,j] for i in(-1,0,1) for j in(-1,0,1)])
    y,x=np.mgrid[0:S,0:S]/S; w=np.stack([x+.012*fnoise(S,S,2.4,2,60,seed+50),y+.012*fnoise(S,S,2.4,2,60,seed+51)],-1)
    d,_=cKDTree(q).query(w.reshape(-1,2),k=2,workers=-1); return ((d[:,1]-d[:,0]).reshape(S,S)).astype(np.float32)
# ------------------------------------------------------------------ the painted shell
TH=17.3; CIRC=3.2; W,H=8192,2048
def shell():
    """u = angle along the log spiral, v = around the tube (0.5 = crest). In (theta, s) space the map is conformal, so the painting shrinks with the whorls."""
    ss2=2; w,h=W,H; px=W/TH; py=H/CIRC
    X=(np.arange(w,dtype=np.float32)+.5)[None]/px; Y=((np.arange(h,dtype=np.float32)+.5)/py)[:,None]; r=np.random.default_rng(3)
    cob=np.zeros((h,w),np.float32); line=np.zeros((h,w),np.float32)
    side=[(0.0,1),(CIRC,-1)]
    # --- waves: layered seigaiha that crest and fall, from the umbilicus side outward
    for base,sg in side:
        for layer in range(5):
            yb=(.98-.15*layer); amp=.10
            for i in range(int(TH/.42)+3):
                cx=(i+(layer%2)*.5)*.42+r.normal(0,.015); 
                top=yb+amp*np.sin(cx*1.3+layer*.8+(0 if sg>0 else 2)); cy=base+sg*(top-.23); R=.235
                x0,x1=int(max(0,(cx-R-.02)*px)),int(min(w,(cx+R+.02)*px)); y0,y1=sorted((int((cy-R-.02)*py),int((cy+R+.02)*py))); y0,y1=max(0,y0),min(h,y1)
                if x1<=x0 or y1<=y0: continue
                xx,yy=X[:,x0:x1]-cx,Y[y0:y1]-cy; d=np.hypot(xx,yy); inside=ss(R,R-.006,d)
                rings=np.zeros_like(d)
                for q,wd in((.97,.013),(.80,.007),(.63,.007),(.46,.007),(.29,.009)): rings=np.maximum(rings,ss(wd,wd*.35,np.abs(d-R*q)))
                wash=.10+.42*np.clip(1-d/R,0,1)**1.2+.10*layer/5
                cob[y0:y1,x0:x1]=cob[y0:y1,x0:x1]*(1-inside)+inside*wash; line[y0:y1,x0:x1]=line[y0:y1,x0:x1]*(1-inside)+inside*rings
    # --- ruyi cloud curls riding above the waves
    im=Image.new('L',(w,h),0); dr=ImageDraw.Draw(im); wm=Image.new('L',(w,h),0); dw=ImageDraw.Draw(wm)
    def curl(cx,cy,R,s,turn,wd):
        t=np.linspace(0,turn*2*np.pi,90); rr=R*(1-t/t[-1])**.8+.004; pts=[((cx+s*rr_*np.cos(a))*px,(cy+rr_*np.sin(a))*py) for a,rr_ in zip(t,rr)]
        dw.ellipse([(cx-R)*px,(cy-R)*py,(cx+R)*px,(cy+R)*py],fill=95)
        for i in range(len(pts)-1): dr.line([pts[i],pts[i+1]],fill=255,width=max(2,int(wd*(1-.65*i/90))))
    for base,sg in side:
        x=.3
        while x<TH:
            cy=base+sg*r.uniform(1.12,1.24); s=1 if r.random()<.5 else -1; R=r.uniform(.055,.085)
            for k in range(r.integers(3,6)): curl(x+s*k*R*1.35,cy+sg*(-.02*k+r.normal(0,.012)),R*(1-.13*k),s,r.uniform(1.5,2.1),7)
            for k in range(3):
                yl=(cy-sg*.05+sg*.028*k)*py; x0=(x+s*.12)*px; x1=(x+s*(.42+.12*k))*px; dr.line([x0,yl,x1,yl+4*np.sin(k)],fill=230,width=4)
            x+=r.uniform(.72,1.05)
    curls=np.asarray(im.filter(ImageFilter.GaussianBlur(1.1)),np.float32)/255; cw=np.asarray(wm.filter(ImageFilter.GaussianBlur(9)),np.float32)/255
    line=np.maximum(line,curls); cob=np.maximum(cob,cw)
    # --- crest band: night sky with moon phases, constellations and gilt borders
    s=np.abs(Y-CIRC/2); band=ss(.225,.215,s); gold=ss(.012,.006,np.abs(s-.232))+ss(.006,.003,np.abs(s-.262)); gold=np.broadcast_to(gold,(h,w)).copy()
    gi=Image.new('L',(w,h),0); gd=ImageDraw.Draw(gi)
    n=int(TH/.62)
    for i in range(n):
        cx=(i+.5)*.62*px; cy=CIRC/2*py; R=.105*py; ph=(i%8)/8; rx=R*px/py
        gd.ellipse([cx-rx,cy-R,cx+rx,cy+R],outline=255,width=5)
        rx2,R2=rx*.8,R*.8; pts=[(cx+rx2*np.sin(a),cy-R2*np.cos(a)) for a in np.linspace(0,np.pi,40)]; k=np.cos(2*np.pi*ph); pts+=[(cx+k*rx2*np.sin(a),cy-R2*np.cos(a)) for a in np.linspace(np.pi,0,40)]
        gd.polygon(pts if ph<.5 else [(2*cx-x_,y_) for x_,y_ in pts],fill=255)
        for a in range(12):
            t=a*np.pi/6; gd.line([cx+rx*1.16*np.cos(t),cy+R*1.16*np.sin(t),cx+rx*(1.36 if a%3==0 else 1.26)*np.cos(t),cy+R*(1.36 if a%3==0 else 1.26)*np.sin(t)],fill=255,width=4)
        last=None
        for j in range(4):
            sx=cx+(.24+.045*j+r.normal(0,.01))*px*1.0; sy=cy+r.uniform(-.17,.17)*py; q=r.uniform(4,8); gd.polygon([(sx,sy-2.4*q),(sx+.5*q,sy-.5*q),(sx+2.4*q,sy),(sx+.5*q,sy+.5*q),(sx,sy+2.4*q),(sx-.5*q,sy+.5*q),(sx-2.4*q,sy),(sx-.5*q,sy-.5*q)],fill=255)
            if last: gd.line([last,(sx,sy)],fill=150,width=2)
            last=(sx,sy)
    gold=np.maximum(gold,np.asarray(gi.filter(ImageFilter.GaussianBlur(.8)),np.float32)/255)
    # --- kintsugi: branching gold seams
    ki=Image.new('L',(w,h),0); kd=ImageDraw.Draw(ki)
    def crack(x,y,a,wd,L,depth):
        while L>0 and wd>1.2:
            st=r.uniform(20,60); nx,ny=x+np.cos(a)*st,y+np.sin(a)*st; kd.line([x,y,nx,ny],fill=255,width=int(wd)); kd.ellipse([nx-wd/2,ny-wd/2,nx+wd/2,ny+wd/2],fill=255)
            if depth and r.random()<.095: crack(nx,ny,a+r.choice([-1,1])*r.uniform(.6,1.2),wd*.72,L*r.uniform(.35,.7),depth-1)
            x,y=nx,ny; a+=r.normal(0,.33); L-=st; wd*=.985
    for cx in(.75,3.1,4.6,6.9,9.0,11.5,14.1):
        for q in(0,1): crack(cx*px+r.normal(0,60),(.45+.1*r.random() if q==0 else .55-.1*r.random())*h,(-1 if q==0 else 1)*r.uniform(1.0,2.1),24,r.uniform(1300,2100),3)
    kint=np.asarray(ki.filter(ImageFilter.GaussianBlur(1.2)),np.float32)/255
    # --- compose
    n1=fnoise(h,w,2.4,2,200,31); n2=fnoise(h,w,1.2,60,1500,32); big=fnoise(h,w,3,1,14,33)
    dens=np.clip(cob*(1+.20*n1)+line*(.86+.10*n1),0,1)*(1-band)
    ivory=C(.950,.940,.905)*(1+.012*big[...,None]); a=mix(ivory,C(.50,.66,.86),np.clip(dens*1.7,0,1)); a=mix(a,C(.075,.155,.47),np.clip(dens*1.55-.42,0,1))
    sky=mix(np.broadcast_to(C(.030,.055,.20),(h,w,3)),C(.09,.17,.42),sig(1.3*n1)); a=mix(a,sky,np.broadcast_to(band,(h,w)))
    rib=ss(.012,0,np.abs((X/.155)%1-.5)*.155)*.35; a=a*(1-.10*rib[...,None])
    g=np.clip(gold+kint,0,1); wear=ss(-2.3,-1.4,n1+.5*n2); gg=g*(1-(1-wear)*(1-kint)*.8); a=mix(a,C(.97,.74,.33)*(1+.05*n2[...,None]),gg)
    hgt=1.4*ndi.gaussian_filter(kint,2.2)+.35*gold+.10*dens-.35*rib+.03*n1
    save('shell',a,(.115+.05*dens+.02*np.abs(n1))*(1-gg)+(.24+.05*np.abs(n2))*gg,gg,hgt,2.2,q=92)
def sea():
    import types; sys.modules.setdefault('mathutils',types.ModuleType('mathutils')); sys.modules['mathutils'].Vector=None; b=types.ModuleType('mathutils.bvhtree'); b.BVHTree=None; sys.modules['mathutils.bvhtree']=b
    sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import snail
    N=4096; t=(np.arange(N)+.5)/N*2-1; x=(t*snail.SR[0]+snail.SC[0])[None].repeat(N,0); y=(t*snail.SR[1]+snail.SC[1])[:,None].repeat(N,1)[::-1]; h=snail.seah(x,y).astype(np.float32)
    n1=fnoise(N,N,2.0,3,500,71); n2=fnoise(N,N,1.4,30,1600,72); q=h+.006*n1
    a=mix(np.broadcast_to(C(.020,.055,.19),(N,N,3)),C(.05,.27,.50),ss(-.06,.10,q)); a=mix(a,C(.42,.70,.80),ss(.05,.17,q)*.7)
    ln=np.zeros_like(h)
    for lv in np.arange(-.055,.13,.0145): ln=np.maximum(ln,ss(.0016,.0006,np.abs(q-lv)))
    a=mix(a,C(.80,.90,.95),ln*.33*ss(-.05,.02,q)); fo=ss(.082,.104,q+.013*n2); a=mix(a,C(.96,.95,.91),fo); g=ss(.0020,.0008,np.abs(q-.074)); a=mix(a,C(.97,.74,.33),g*(1-fo))
    save('sea',a,.07+.25*fo+.1*g,g*(1-fo),.05*n2+.9*fo+.25*g,1.0,q=92)
if 'sea' in sys.argv: sea()
elif 'shell' in sys.argv: shell()
else: tiles(); shell(); sea()
