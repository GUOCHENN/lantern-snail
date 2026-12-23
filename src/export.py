"""blender -b x.blend -P src/export.py -- out.glb <with base 0/1> [max texture px]"""
import bpy,sys,os
a=sys.argv[sys.argv.index('--')+1:]; col=bpy.data.collections['LanternSnail']
if a[1]=='0': bpy.data.objects.remove(bpy.data.objects['Base'],do_unlink=True)
if len(a)>2:
    for i in bpy.data.images:
        if i.size[0]>int(a[2]): k=int(a[2])/i.size[0]; i.scale(int(a[2]),max(1,int(i.size[1]*k)))
bpy.ops.object.select_all(action='DESELECT')
for o in col.objects: o.select_set(True)
bpy.ops.export_scene.gltf(filepath=os.path.abspath(a[0]),export_format='GLB',use_selection=True,export_yup=True,export_apply=True,export_image_format='JPEG',export_image_quality=88,export_tangents=False,export_lights=False,export_cameras=False)
print('GLB',os.path.getsize(a[0])//1024,'KB')
