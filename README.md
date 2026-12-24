<h1 align="center">负灯者 · The Lantern Snail</h1>
<p align="center"><i>一只青花瓷与黄铜的机械蜗牛，背着一座小镇和一盏灯。<br>A clockwork snail of porcelain and brass, carrying a town and a light across the night sea.</i></p>
<p align="center"><img src="docs/hero.jpg" width="640" alt="The Lantern Snail in front of a paper moon"></p>
<p align="center"><img src="docs/turntable.gif" width="360" alt="Turntable"></p>

| | |
|---|---|
| ![face](docs/face.jpg) | ![town](docs/town.jpg) |
| ![rose window](docs/rose.jpg) | ![lantern room](docs/lamp.jpg) |
| ![side](docs/side.jpg) | ![back](docs/back.jpg) |

## 中文

整件作品现在由一个 5 MB 的程序生成：建模、画贴图、渲染、导出，全部用 Rust 写成，**不再需要 Python 和 Blender**。

```
lantern-snail                              # 打开窗口：拖动旋转，滚轮缩放
lantern-snail render all                   # 渲染 8 个机位到 renders/
lantern-snail turntable out.mp4            # 转台视频（需要 FFmpeg），也可以是 .gif 或文件夹
lantern-snail glb LanternSnail.glb         # 导出给 Blender、Unreal、Unity、Godot 或网页
lantern-snail glb web.glb --small          # 小文件，适合网页
lantern-snail textures textures            # 14 套贴图
lantern-snail help                         # 全部选项
```

窗口里的按键：`1`–`8` 机位，`空格` 机芯，`G` 换釉色，`M` 月亮，`F` 保存图片，`Esc` 退出。右键拖动是平移。

**比原版多了什么**

- **机芯会动。** 星环、齿轮、透镜、风向标、头和眼睛都会转，24 秒一个循环，GLB 里也带着这段动画。
- **四种釉色。** 青花之外，还有青瓷、郎红和水墨：`--glaze celadon | oxblood | ink`。
- **实时查看。** 停手之后，画面会越来越干净。
- **不挑显卡。** 渲染器是自己写的路径追踪，只用处理器。

| 青花 cobalt | 青瓷 celadon | 郎红 oxblood | 水墨 ink |
|---|---|---|---|
| ![](docs/cobalt.jpg) | ![](docs/celadon.jpg) | ![](docs/oxblood.jpg) | ![](docs/ink.jpg) |

**和原版比较**（同一台 12 核电脑）

| | 原版 | 现在 |
|---|---|---|
| 需要安装 | Python、numpy、scipy、Pillow、Blender | 无 |
| 画贴图并保存 | 36.5 秒 | 3.8 秒 |
| 建模（全精度） | 2.6 秒 | 约 0.2 秒 |
| GLB | 84.8 MB | 74.5 MB，另有 30.9 MB 的小版本 |

形状没有变：9,471 个零件与原版逐点对比，最大误差约百万分之一个单位。三角面是 946,968 个，比原来少约两万两千个，少掉的都是球极处面积为零的面。贴图颜色与原版平均相差 0.06–2.3（满分 255）。渲染图与 Blender 很接近，但不是逐像素相同：金属上仍有少量颗粒，`--samples` 越大越干净；灯室的灯光也比 Blender 稍亮。

程序不生成 `.blend` 工程，请在 Blender 里导入 GLB。

## English

The whole piece now comes out of one 5 MB program written in Rust: modelling, painting, rendering and export. **Python and Blender are no longer needed.**

Run `lantern-snail` to look at it in a window, or use `render`, `turntable`, `glb`, `textures` and `info` as shown above. Messages are in Chinese and English.

Window keys: `1`–`8` cameras, `space` clockwork, `G` glaze, `M` moon, `F` save a picture, `Esc` quit. Drag to turn, right-drag to move, wheel to zoom.

New in this version:

- **The clockwork runs.** Rings, gears, lens, vane, head and eyes move in a 24-second loop, which is also in the GLB.
- **Four glazes:** cobalt, celadon, oxblood and ink.
- **A live window** that clears up as soon as you stop moving.
- **Its own path tracer,** which runs on the processor, so any graphics card will do.

The shape is the same: all 9,471 parts were compared with the original point by point, and the largest difference is about a millionth of a unit. The 946,968 triangles are about 22,000 fewer than before; the missing ones had no area. Pictures come very close to Blender's but are not identical, and metal keeps a little grain unless you raise `--samples`, and the lantern room is slightly brighter. There is no `.blend` file: import the GLB instead.

## 从源码构建 · Build

```
cargo build --release
cargo test --release
cargo test --release -- --ignored a_turntable     # needs FFmpeg
```

`tests/original.rs` compares the model with vertices written out by the Python original; it needs those files and is skipped by default.

## License

[CC BY 4.0](LICENSE): use it, change it, build on it, and credit **GUOCHENN — The Lantern Snail**.
