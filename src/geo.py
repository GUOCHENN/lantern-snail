"""Small geometry kit: every part is real geometry, emitted into (node, material) buckets, then written to Blender meshes."""
import numpy as np, math
pi=math.pi
def T(x=0,y=0,z=0): m=np.eye(4); m[:3,3]=(x,y,z); return m
def S(x,y=None,z=None): return np.diag([x,x if y is None else y,x if z is None else z,1.0])
def R(ax,a):
    c,s=math.cos(a),math.sin(a); m=np.eye(4); i,j={'x':(1,2),'y':(2,0),'z':(0,1)}[ax]; m[i,i]=c;m[i,j]=-s;m[j,i]=s;m[j,j]=c; return m
def frame(o,z,x=None):
    """matrix whose local z points along z (x is a hint)"""
    z=np.asarray(z,float); z/=np.linalg.norm(z); x=np.array([1,0,0.]) if x is None else np.asarray(x,float)
    if abs(z@x)/np.linalg.norm(x)>.98: x=np.array([0,1,0.])
    x=x-z*(z@x); x/=np.linalg.norm(x); m=np.eye(4); m[:3,0]=x; m[:3,1]=np.cross(z,x); m[:3,2]=z; m[:3,3]=o; return m
class Geo:
    def __init__(s,q=1.0): s.b={}; s.q=q; s.piv={}; s.node='Body'; s.pre=None; s.uvscale=False
    def n(s,k,lo=6): return max(lo,int(round(k*s.q)))
    def add(s,mat,V,F,uv=None,M=None,smooth=True):
        V=np.asarray(V,float).reshape(-1,3); F=np.asarray(F,int)
        if M is not None:
            if uv is not None and s.uvscale: uv=np.asarray(uv,float)*abs(np.linalg.det(M[:3,:3]))**(1/3)
            V=V@M[:3,:3].T+M[:3,3]
            if np.linalg.det(M[:3,:3])<0: F=F[:,::-1]; uv=None if uv is None else uv[:,::-1]
        if s.pre is not None: V=V@s.pre[:3,:3].T+s.pre[:3,3]
        s.b.setdefault((s.node,mat),[]).append((V,F,uv,smooth))
    # ---- grids -------------------------------------------------------------
    def grid(s,mat,Pt,M=None,cu=False,cv=False,uv=None,smooth=True,us=1,vs=1):
        """Pt[i,j] -> quads; i along, j around"""
        a,b=Pt.shape[:2]; I,J=np.meshgrid(np.arange(a if cu else a-1),np.arange(b if cv else b-1),indexing='ij'); I2,J2=(I+1),(J+1)
        f=np.stack([(I%a)*b+J%b,(I%a)*b+J2%b,(I2%a)*b+J2%b,(I2%a)*b+J%b],-1).reshape(-1,4)
        if uv is None:
            du=np.linalg.norm(np.diff(Pt,axis=0,append=Pt[:1]),axis=-1).mean(1); dv=np.linalg.norm(np.diff(Pt,axis=1,append=Pt[:,:1]),axis=-1).mean(0)
            U=np.concatenate([[0],np.cumsum(du)]); W=np.concatenate([[0],np.cumsum(dv)])
            if cv: W=W*max(1,round(W[b]))/max(W[b],1e-9) if W[b]>.6 else W
            uv=np.stack([np.stack([U[i]*us,W[j]*vs],-1) for i,j in((I,J),(I,J2),(I2,J2),(I2,J))],2).reshape(-1,4,2)
        else: uv=np.stack([uv[i%a,j%b] for i,j in((I,J),(I,J2),(I2,J2),(I2,J))],2).reshape(-1,4,2)
        s.add(mat,Pt,f,uv,M,smooth)
    def fan(s,mat,ring,M=None,flip=False):
        ring=np.asarray(ring,float); n=len(ring); V=np.vstack([ring,ring.mean(0)]); f=[[i,(i+1)%n,n] for i in range(n)]; f=[x[::-1] for x in f] if flip else f; s.add(mat,V,f,None,M,False)
    def lathe(s,mat,prof,k=24,M=None,caps=True,a0=0,a1=2*pi,smooth=True):
        k=s.n(k); p=np.asarray(prof,float); full=abs(a1-a0-2*pi)<1e-6; t=np.linspace(a0,a1,k,endpoint=not full)
        P=np.stack([p[:,None,0]*np.cos(t),p[:,None,0]*np.sin(t),np.repeat(p[:,1:2],len(t),1)],-1); s.grid(mat,P,M,cv=full,smooth=smooth)
        if caps and full:
            if p[0,0]>1e-6: s.fan(mat,P[0],M,True)
            if p[-1,0]>1e-6: s.fan(mat,P[-1],M)
    def cyl(s,mat,r,h,k=16,M=None,r2=None,bev=None):
        r2=r if r2 is None else r2; b=min(r,r2,h)*.12 if bev is None else bev; s.lathe(mat,[(r-b,0),(r,b),(r2,h-b),(r2-b,h)],k,M)
    def ball(s,mat,r,k=16,M=None,sc=(1,1,1)):
        a=np.linspace(-pi/2,pi/2,s.n(k*.6,5)); s.lathe(mat,np.stack([np.cos(a)*r,np.sin(a)*r],-1),k,(M if M is not None else np.eye(4))@S(*sc),caps=False)
    def tube(s,mat,path,r,k=8,M=None,closed=False,caps=True,flat=1.0,up=None):
        p=np.asarray(path,float); n=len(p); r=np.broadcast_to(np.asarray(r,float),(n,)); k=max(4,int(round(k*(s.q if k>6 else 1))))
        t=(np.roll(p,-1,0)-np.roll(p,1,0)) if closed else np.gradient(p,axis=0); t/=np.linalg.norm(t,axis=1,keepdims=True)+1e-12
        N=np.zeros_like(p); u=np.array([0,0,1.]) if up is None else np.asarray(up,float)
        if abs(t[0]@u)>.95: u=np.array([1,0,0.])
        u=u-t[0]*(t[0]@u); N[0]=u/np.linalg.norm(u)
        for i in range(1,n): v=N[i-1]-t[i]*(t[i]@N[i-1]) if up is None else np.asarray(up)-t[i]*(t[i]@np.asarray(up)); N[i]=v/(np.linalg.norm(v)+1e-12)
        if closed and up is None:
            B=np.cross(t[0],N[-1]); ang=math.atan2(N[0]@B,N[0]@N[-1]); w=np.arange(n)/n*ang; Bn=np.cross(t,N); N=N*np.cos(w)[:,None]+Bn*np.sin(w)[:,None]
        B=np.cross(t,N); a=np.linspace(0,2*pi,k,endpoint=False)
        P=p[:,None]+r[:,None,None]*(B[:,None]*np.cos(a)[None,:,None]+N[:,None]*np.sin(a)[None,:,None]*flat); s.grid(mat,P,M,cu=closed,cv=True)
        if caps and not closed: s.fan(mat,P[0],M,True); s.fan(mat,P[-1],M)
    def torus(s,mat,Rr,r,k=40,m=8,M=None,flat=1.0,a0=0,a1=2*pi):
        full=abs(a1-a0-2*pi)<1e-6; t=np.linspace(a0,a1,s.n(k,8),endpoint=not full); s.tube(mat,np.stack([Rr*np.cos(t),Rr*np.sin(t),0*t],-1),r,m,M,closed=full,flat=flat,up=(0,0,1))
    # ---- solids ------------------------------------------------------------
    def hull(s,mat,V,F,M=None,smooth=False):
        V=np.asarray(V,float); c=V.mean(0)
        for k in {len(f) for f in F}:
            G=[]
            for f in F:
                if len(f)!=k: continue
                q=V[list(f)]; nn=np.cross(q[1]-q[0],q[2]-q[0]); G.append(f if nn@(q.mean(0)-c)>0 else f[::-1])
            s.add(mat,V,G,None,M,smooth)
    def box(s,mat,x,y,z,M=None,b=None,o=(0,0,0)):
        """chamfered box centred on x,y sitting on z=0"""
        b=min(x,y,z)*.12 if b is None else b; h=np.array([x,y,z])/2; V=[];ix={}
        for sx in(-1,1):
            for sy in(-1,1):
                for sz in(-1,1):
                    for a in range(3):
                        v=np.array([sx,sy,sz])*(h-b); v[a]=np.array([sx,sy,sz])[a]*h[a]; ix[sx,sy,sz,a]=len(V); V.append(v+(0,0,h[2])+np.array(o))
        F=[]
        for a in range(3):
            u,w=(a+1)%3,(a+2)%3
            for sg in(-1,1):
                q=[]
                for p,r in((-1,-1),(1,-1),(1,1),(-1,1)): c=[0]*3; c[a]=sg;c[u]=p;c[w]=r; q.append(ix[(*c,a)])
                F.append(tuple(q))
            for p in(-1,1):
                for r in(-1,1):
                    c0=[0]*3;c0[u]=p;c0[w]=r; A=c0[:];A[a]=-1;B=c0[:];B[a]=1; F.append((ix[(*A,u)],ix[(*B,u)],ix[(*B,w)],ix[(*A,w)]))
        for sx in(-1,1):
            for sy in(-1,1):
                for sz in(-1,1): F.append(tuple(ix[sx,sy,sz,a] for a in range(3)))
        s.hull(mat,V,F,M)
    def beam(s,mat,p,q,w,h=None,M=None,b=None):
        p,q=np.asarray(p,float),np.asarray(q,float); L=np.linalg.norm(q-p); m=frame(p,q-p,(0,0,1) if abs((q-p)[2])/L<.9 else (1,0,0)); s.box(mat,h or w,w,L,(M if M is not None else np.eye(4))@m,b)
    def prism(s,mat,poly,d,M=None,b=0,smooth=False):
        """convex or star-shaped 2D outline extruded along z"""
        p=np.asarray(poly,float); n=len(p); c=p.mean(0); lay=[(p,0)] if not b else [(c+(p-c)*(1-b/np.linalg.norm(p-c,axis=1).mean()),0),(p,b)]
        lay+=[(q,d-z) for q,z in lay[::-1]]; P=np.stack([np.column_stack([q,np.full(n,z)]) for q,z in lay])
        area=np.sum(p[:,0]*np.roll(p[:,1],-1)-np.roll(p[:,0],-1)*p[:,1]); P=P if area>0 else P[:,::-1]
        s.grid(mat,P,M,cv=True,smooth=smooth); s.fan(mat,P[0],M,True); s.fan(mat,P[-1],M)
    def gear(s,mat,r,teeth,th,M=None,hole=.3,spokes=5):
        k=teeth*8; a=np.arange(k)/k*2*pi; ph=(np.arange(k)%8); rr=np.where((ph>=2)&(ph<=4),r,r*(1-1.9/teeth)); rr=np.where((ph==1)|(ph==5),r*(1-.9/teeth),rr)
        o=np.stack([rr*np.cos(a),rr*np.sin(a)],-1); i=np.stack([r*.74*np.cos(a),r*.74*np.sin(a)],-1); b=th*.12
        P=np.stack([np.column_stack([i,np.full(k,b)]),np.column_stack([i*1.02,np.zeros(k)]),np.column_stack([o*.985,np.zeros(k)]),np.column_stack([o,np.full(k,b)]),np.column_stack([o,np.full(k,th-b)]),np.column_stack([o*.985,np.full(k,th)]),np.column_stack([i*1.02,np.full(k,th)]),np.column_stack([i,np.full(k,th-b)])])
        s.grid(mat,P,M,cu=True,cv=True,smooth=False); M=np.eye(4) if M is None else M; s.cyl(mat,r*hole,th*1.35,18,M@T(0,0,-th*.17))
        for q in range(spokes): s.box(mat,r*.62,r*.13,th*.6,M@R('z',q*2*pi/spokes)@T(r*.48,0,th*.2),th*.1)
    def write(s,mats,coll=None,name=lambda n:n,angle=38):
        import bpy
        objs={}
        for node in dict.fromkeys(k[0] for k in s.b):
            piv=np.array(s.piv.get(node,(0,0,0)),float); ms=[k[1] for k in s.b if k[0]==node]; V=[];L=[];LS=[];UVs=[];MI=[];SM=[];off=0
            for mi,m in enumerate(ms):
                for v,f,uv,sm in s.b[node,m]:
                    if uv is None:
                        q=v[f]; nn=np.cross(q[:,1]-q[:,0],q[:,2]-q[:,0]); ax=np.abs(nn).argmax(1); uv=np.empty(f.shape+(2,)); sel=[(1,2),(0,2),(0,1)]
                        for a in range(3): w=ax==a; uv[w]=q[w][...,sel[a]]
                    V.append(v-piv);L.append((f+off).ravel());LS.append(np.full(len(f),f.shape[1]));UVs.append(np.asarray(uv,float).reshape(-1,2)*(1 if m=='shell' else mats.scale.get(m,1)));MI.append(np.full(len(f),mi));SM.append(np.full(len(f),sm)); off+=len(v)
            V=np.vstack(V);L=np.concatenate(L);LS=np.concatenate(LS); me=bpy.data.meshes.new(name(node)); me.vertices.add(len(V)); me.vertices.foreach_set('co',V.ravel()); me.loops.add(len(L)); me.loops.foreach_set('vertex_index',L)
            me.polygons.add(len(LS)); st=np.concatenate([[0],np.cumsum(LS)[:-1]]); me.polygons.foreach_set('loop_start',st)
            for m in ms: me.materials.append(mats[m])
            me.polygons.foreach_set('material_index',np.concatenate(MI)); me.polygons.foreach_set('use_smooth',np.concatenate(SM).astype(bool))
            u=me.uv_layers.new(name='UVMap'); u.data.foreach_set('uv',np.concatenate(UVs).ravel().astype(np.float32)); me.update(calc_edges=True); me.validate(); me.set_sharp_from_angle(angle=math.radians(angle))
            o=bpy.data.objects.new(name(node),me); o.location=piv; (coll or bpy.context.scene.collection).objects.link(o); objs[node]=o
        return objs
class Mats(dict):
    """image-textured PBR set shared by Cycles, the GLB and the game"""
    scale=dict(brass=1.1,verdigris=1.0,iron=1.5,gold=1.5,wood=1.3,stone=.45,moss=1.6,plaster=1.2,porcelain=.55,indigo=1.0,rope=3.0,nacre=.6)
    def __init__(s,tex,bump=1.0):
        super().__init__(); import bpy,os
        s.bpy=bpy
        for n in [*s.scale,'shell','sea']:
            if not os.path.exists(f'{tex}/{n}_albedo.jpg'): continue
            m=bpy.data.materials.new(n); s[n]=m; m.use_nodes=True; t=m.node_tree; b=t.nodes['Principled BSDF']; L=t.links
            def img(k,cs):
                i=t.nodes.new('ShaderNodeTexImage'); i.image=bpy.data.images.load(os.path.abspath(f'{tex}/{n}_{k}.jpg'),check_existing=True); i.image.colorspace_settings.name=cs; return i
            a=img('albedo','sRGB'); o=img('orm','Non-Color'); q=img('normal','Non-Color'); sp=t.nodes.new('ShaderNodeSeparateColor'); nm=t.nodes.new('ShaderNodeNormalMap'); nm.inputs['Strength'].default_value=bump*(1.0 if n not in('shell','porcelain') else .7)
            L.new(a.outputs[0],b.inputs['Base Color']); L.new(o.outputs[0],sp.inputs[0]); L.new(sp.outputs[1],b.inputs['Roughness']); L.new(sp.outputs[2],b.inputs['Metallic']); L.new(q.outputs[0],nm.inputs['Color']); L.new(nm.outputs[0],b.inputs['Normal'])
            if n in('shell','porcelain','indigo','sea'): b.inputs['Coat Weight'].default_value=.6; b.inputs['Coat Roughness'].default_value=.05
            if n in('porcelain','nacre'): b.inputs['Subsurface Weight'].default_value=.12; b.inputs['Subsurface Radius'].default_value=(.06,.04,.03)
        s.flat('glow',(1,.62,.25),.35,emit=(1,.50,.16),power=9); s.flat('lamp',(1,.8,.5),.3,emit=(1,.68,.32),power=38); s.flat('eye',(.02,.03,.07),.03,coat=1); s.flat('iris',(.9,.5,.12),.25,emit=(1,.46,.10),power=2.0); s.flat('spark',(1,1,1),.2,emit=(1,.95,.85),power=2.5)
        s.flat('glass',(.93,.98,1),.02,trans=1); s.flat('paper',(1,.86,.66),.7,emit=(1,.48,.16),power=3.2); s.flat('cloth',(.72,.20,.16),.85); s.flat('linen',(.86,.84,.78),.9); s.flat('blush',(.92,.42,.34),.35,coat=.6); s.flat('ink',(.03,.05,.14),.25)
    def flat(s,n,c,r,emit=None,power=0,trans=0,coat=0):
        m=s.bpy.data.materials.new(n); m.use_nodes=True; b=m.node_tree.nodes['Principled BSDF']; b.inputs['Base Color'].default_value=(*c,1); b.inputs['Roughness'].default_value=r; b.inputs['Transmission Weight'].default_value=trans; b.inputs['Coat Weight'].default_value=coat
        if emit: b.inputs['Emission Color'].default_value=(*emit,1); b.inputs['Emission Strength'].default_value=power
        s[n]=m
