"""soft lantern bloom + a whisper of grain:  bloom.py in.png out.jpg"""
import sys,numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter as G
a=np.asarray(Image.open(sys.argv[1]).convert('RGB'),np.float32)/255; k=a.shape[1]/1920; l=a.max(-1,keepdims=True); w=a[...,:1]-a[...,2:]*.80; h=a*np.clip((l-.80)/.2,0,1)*np.clip(w*4+.10,0,1)
b=sum(np.stack([G(h[...,c],s*k) for c in range(3)],-1)*g for s,g in((6,.35),(22,.38),(70,.50)))
o=1-(1-a)*(1-np.clip(b,0,.9)*np.array([1,.80,.55])); y,x=np.mgrid[-1:1:a.shape[0]*1j,-1:1:a.shape[1]*1j]; o*=(1-.20*np.clip(np.hypot(x,y)-.55,0,1))[...,None]; o+=np.random.default_rng(0).normal(0,.004,o.shape[:2])[...,None]
Image.fromarray((np.clip(o,0,1)*255+.5).astype(np.uint8)).save(sys.argv[2],quality=93)
