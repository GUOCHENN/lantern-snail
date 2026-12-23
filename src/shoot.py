"""blender -b x.blend -P src/shoot.py -- outdir samples scale cam [cam...]"""
import bpy,sys,time
import os
a=sys.argv[sys.argv.index('--')+1:]; sc=bpy.context.scene; p=bpy.context.preferences.addons['cycles'].preferences; p.compute_device_type='HIP'; p.get_devices()
for d in p.devices: d.use='6900' in d.name
sc.cycles.device='GPU'; sc.cycles.samples=int(a[1]); sc.render.resolution_percentage=int(a[2]); sc.cycles.denoiser='OPENIMAGEDENOISE'
for c in a[3:]: t=time.time(); sc.camera=bpy.data.objects[c]; bpy.data.objects['Moon'].hide_render=c!='hero'; sc.render.resolution_x,sc.render.resolution_y=(1920,2400) if c in('hero','front') else (2400,1500); sc.render.filepath=os.path.abspath(f'{a[0]}/{c}.png'); bpy.ops.render.render(write_still=True); print('SHOT',c,round(time.time()-t,1),flush=True)
