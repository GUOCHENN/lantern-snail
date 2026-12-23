import bpy,sys,os,math
a=sys.argv[sys.argv.index('--')+1:]; sc=bpy.context.scene; p=bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type='HIP'; p.get_devices()
for d in p.devices: d.use='6900' in d.name
sc.cycles.device='GPU'; sc.cycles.samples=36; sc.render.use_persistent_data=True; sc.render.resolution_x,sc.render.resolution_y,sc.render.resolution_percentage=960,1200,100; N=int(a[1]); sc.frame_start,sc.frame_end=1,N; sc.camera=bpy.data.objects['hero']; sc.camera.data.dof.use_dof=False
r=bpy.data.objects.new('Turn',None); sc.collection.objects.link(r)
for o in list(bpy.data.collections['LanternSnail'].objects):
    if o.parent is None: o.parent=r
L=bpy.data.objects['Lantern']; L.parent=r
def step(s,*_):
    f=(s.frame_current-1)/N; r.rotation_euler[2]=f*2*math.pi
    for n,k,ax in(('Ring1',1,1),('Ring2',-1,1),('Ring3',1,2)): e=[0,0,0]; e[ax]=k*f*2*math.pi; bpy.data.objects[n].rotation_euler=e
    bpy.data.objects['GearL'].rotation_euler[0]=bpy.data.objects['GearR'].rotation_euler[0]=f*2*math.pi*4/5*0+f*2*math.pi
bpy.app.handlers.frame_change_pre.append(step); step(sc); sc.render.image_settings.file_format='JPEG'; sc.render.image_settings.quality=95; sc.render.filepath=os.path.abspath(a[0])+'/f_'; bpy.ops.render.render(animation=True)
