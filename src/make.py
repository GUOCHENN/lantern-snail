"""blender -b -P src/make.py -- <quality> <out.blend>   builds the scene, lights and cameras"""
import bpy,sys,os,time,math
H=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,H); sys.dont_write_bytecode=True
from geo import *; import snail
a=sys.argv[sys.argv.index('--')+1:]; q=float(a[0]); out=a[1]; t=time.time()
bpy.ops.wm.read_factory_settings(use_empty=True); sc=bpy.context.scene
mats=Mats(os.path.join(H,'..','textures')); g=Geo(q); LT=snail.build(g); print('geo',round(time.time()-t,1))
col=bpy.data.collections.new('LanternSnail'); sc.collection.children.link(col); objs=g.write(mats,col)
for c,p in(('EyeL','Head'),('EyeR','Head'),('Head','Body')):
    o=objs[c]; o.parent=objs[p]; o.matrix_parent_inverse=objs[p].matrix_world.inverted() if p=='Body' else __import__('mathutils').Matrix.Translation(-objs[p].location)
for c in('Lens','Vane','Ring1','Ring2','Ring3','GearL','GearR'): o=objs[c]; o.parent=objs['Shell']
tri=sum(len(p.vertices)-2 for o in objs.values() for p in o.data.polygons); parts=sum(len(v) for v in g.b.values()); print('TRIS',tri,'PARTS',parts,round(time.time()-t,1))
# ---- stage: dusk studio
sc.render.engine='CYCLES'; w=bpy.data.worlds.new('dusk'); sc.world=w; w.use_nodes=True; nt=w.node_tree; bg=nt.nodes['Background']; tc=nt.nodes.new('ShaderNodeTexCoord'); sx=nt.nodes.new('ShaderNodeSeparateXYZ'); cr=nt.nodes.new('ShaderNodeValToRGB'); nt.links.new(tc.outputs['Generated'],sx.inputs[0]); nt.links.new(sx.outputs[2],cr.inputs[0]); nt.links.new(cr.outputs[0],bg.inputs[0]); e=cr.color_ramp.elements; e[0].position=0; e[0].color=(.010,.014,.034,1); e[1].position=1; e[1].color=(.010,.017,.055,1); x=e.new(.02); x.color=(.010,.014,.036,1); x=e.new(.35); x.color=(.030,.050,.13,1); bg.inputs[1].default_value=1.1
def area(n,loc,tgt,size,pw,c):
    l=bpy.data.lights.new(n,'AREA'); l.energy=pw; l.size=size; l.color=c; o=bpy.data.objects.new(n,l); o.location=loc; sc.collection.objects.link(o); d=__import__('mathutils').Vector(tgt)-o.location; o.rotation_euler=d.to_track_quat('-Z','Y').to_euler(); o.visible_camera=False; return o
area('Key moon',(6.5,5.5,8.5),(0,0,2.2),3.0,1500,(.74,.84,1)); area('Warm rim',(-6.5,-5.5,4.2),(0,0,2.4),2.6,1250,(1,.62,.36)); area('Fill',(3.0,9.5,2.0),(0,1,1.8),6,300,(.62,.72,1)); area('Top',(0,-.5,11),(0,-.5,3),5,380,(.85,.9,1)); area('Side',(9,-2.5,3),(0,-.5,2),5,420,(.80,.86,1))
l=bpy.data.lights.new('Lantern','POINT'); l.energy=60; l.color=(1,.66,.30); l.shadow_soft_size=.06; o=bpy.data.objects.new('Lantern',l); o.location=LT; sc.collection.objects.link(o)
me=bpy.data.meshes.new('Floor'); me.from_pydata([(-60,-60,-.50),(60,-60,-.50),(60,60,-.50),(-60,60,-.50)],[],[(0,1,2,3)]); fl=bpy.data.objects.new('Floor',me); sc.collection.objects.link(fl); m=bpy.data.materials.new('floor'); m.use_nodes=True; b=m.node_tree.nodes['Principled BSDF']; b.inputs['Base Color'].default_value=(.012,.016,.034,1); b.inputs['Roughness'].default_value=.55; b.inputs['Specular IOR Level'].default_value=.12; me.materials.append(m)
from mathutils import Vector
# a paper moon behind the piece
bpy.ops.mesh.primitive_circle_add(vertices=256,radius=6.6,fill_type='NGON'); mo=bpy.context.object; mo.name='Moon'; mo.location=(-15.5,-14.6,5.2); mo.rotation_euler=(Vector((10.6,9.6,3.3))-mo.location).to_track_quat('Z','Y').to_euler(); mm=bpy.data.materials.new('moon'); mm.use_nodes=True; n=mm.node_tree; n.nodes.clear(); ou=n.nodes.new('ShaderNodeOutputMaterial'); em=n.nodes.new('ShaderNodeEmission'); em.inputs[1].default_value=.85; ns=n.nodes.new('ShaderNodeTexNoise'); ns.inputs['Scale'].default_value=.22; ns.inputs['Detail'].default_value=9; ns.inputs['Roughness'].default_value=.62; tc2=n.nodes.new('ShaderNodeTexCoord'); r2=n.nodes.new('ShaderNodeValToRGB'); r2.color_ramp.elements[0].position=.36; r2.color_ramp.elements[0].color=(.62,.44,.27,1); r2.color_ramp.elements[1].position=.62; r2.color_ramp.elements[1].color=(1,.83,.58,1); n.links.new(tc2.outputs['Object'],ns.inputs[0]); n.links.new(ns.outputs[0],r2.inputs[0]); n.links.new(r2.outputs[0],em.inputs[0]); n.links.new(em.outputs[0],ou.inputs[0]); mo.data.materials.append(mm); mo.visible_diffuse=False
def cam(n,loc,tgt,lens,f=None,foc=None):
    c=bpy.data.cameras.new(n); c.lens=lens; o=bpy.data.objects.new(n,c); o.location=loc; o.rotation_euler=(Vector(tgt)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); sc.collection.objects.link(o)
    if f: c.dof.use_dof=True; c.dof.aperture_fstop=f; c.dof.focus_distance=(Vector(foc or tgt)-Vector(loc)).length
cam('hero',(10.6,9.6,3.3),(.05,-.15,2.62),52,1.1,(.6,1.7,2.4)); cam('side',(15.4,-.4,3.0),(0,-.4,2.62),48); cam('face',(2.3,8.4,3.25),(.0,2.3,2.98),62,.8,(.2,2.95,2.7)); cam('town',(3.3,3.7,5.35),(0,-.35,3.95),50,.5,(.2,.1,4)); cam('back',(-9.6,-10.4,4.6),(0,-.45,2.62),50,1.4,(0,-1.5,2.6)); cam('rose',(4.4,.9,2.35),(.6,-.35,1.98),60,.4,(.8,-.38,1.98)); cam('front',(0,14,2.5),(0,0,2.55),52); cam('lamp',(2.9,-3.4,6.0),(0,-.62,5.22),70,.4,(.1,-.6,5.3))
sc.camera=bpy.data.objects['hero']; sc.view_settings.view_transform='AgX'; sc.view_settings.look='AgX - Medium High Contrast'; sc.view_settings.exposure=.25
sc.cycles.samples=160; sc.cycles.use_denoising=True; sc.cycles.use_adaptive_sampling=True; sc.cycles.max_bounces=10; sc.cycles.sample_clamp_indirect=6; sc.render.resolution_x,sc.render.resolution_y=1920,1200
bpy.ops.file.make_paths_relative() if bpy.data.filepath else None
bpy.ops.wm.save_as_mainfile(filepath=os.path.abspath(out),relative_remap=True); print('saved',round(time.time()-t,1))
