<h1 align="center">负灯者 · The Lantern Snail</h1>
<p align="center"><i>一只青花瓷与黄铜的机械蜗牛，背着一座小镇和一盏灯。<br>A clockwork snail of porcelain and brass, carrying a town and a light across the night sea.</i></p>
<p align="center"><img src="renders/hero.jpg" width="640" alt="The Lantern Snail in front of a paper moon"></p>
<p align="center"><img src="renders/turntable.gif" width="360" alt="Turntable"></p>

| | |
|---|---|
| ![face](renders/face.jpg) | ![town](renders/town.jpg) |
| ![rose window](renders/rose.jpg) | ![lantern room](renders/lamp.jpg) |
| ![side](renders/side.jpg) | ![back](renders/back.jpg) |

## 中文

这是一件**艺术多于实用**的作品。它不能打印，也没有什么用处，只是想让人凑近了慢慢看。

- **螺壳**按对数螺线生长。壳上画着青花海浪、祥云和月相，裂缝用金缮补过。因为图案画在螺线自己的坐标里，所以会随着螺旋一圈圈变小。
- **壳顶的小镇**有六栋木构小屋，屋顶是一片片琉璃瓦。还有灯笼、盆栽、木桶、楼梯和望远镜，船尾吊着一艘小艇。
- **灯塔**里有菲涅耳透镜，外面绕着三道刻度星环。
- **身体**是一节压着一节的黄铜甲片，每节都有铆钉、描金边和瓷片徽章。

**数据：** 969,302 个三角面，9,471 个独立零件，27 种材质，14 套贴图。所有零件都是真实几何体，所有贴图都由代码画出，没有使用任何外部素材。

| 文件 | 用途 |
|---|---|
| `LanternSnail.blend` | Blender 5.2 工程，含灯光和 8 个机位（请和 `textures/` 放在一起） |
| `LanternSnail.glb` | 通用格式，贴图已内嵌，可导入 Blender、Unreal、Unity、Godot 或网页 |
| `renders/turntable.mp4` | 转台视频 |
| `src/` | 生成整件作品的全部 Python 源码 |

## English

A piece made **more for looking at than for using**. The shell grows along a logarithmic spiral and is painted in the spiral's own coordinates, so the cobalt waves, clouds and moon phases shrink with every whorl. Its cracks are mended with gold. On top sit six timber houses with individually tiled roofs, and a lighthouse with a Fresnel lens inside three graduated rings.

969,302 triangles, 9,471 separate parts, 27 materials, 14 texture sets. Everything is real geometry, and every texture is drawn by code. No outside assets were used.

- `LanternSnail.blend`: Blender 5.2 scene with lights and 8 cameras. Keep it next to `textures/`.
- `LanternSnail.glb`: textures embedded, for Blender, Unreal, Unity, Godot or the web.

### Rebuild it from source

```
python src/textures.py textures                                  # needs numpy, scipy, pillow
blender -b -P src/make.py -- 1.0 LanternSnail.blend               # 1.0 = full detail, 0.5 = draft
blender -b LanternSnail.blend -P src/shoot.py -- renders 220 100 hero face town
blender -b LanternSnail.blend -P src/export.py -- LanternSnail.glb 1 4096
```

`shoot.py` is set up for an AMD GPU (HIP, RX 6900 XT). Change the device lines at the top for other cards.

## License

[CC BY 4.0](LICENSE): use it, change it, build on it, and credit **GUOCHENN — The Lantern Snail**.

Made with Blender and Claude.
