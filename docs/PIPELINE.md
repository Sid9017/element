# Elements — 渲染与 3D 资产开发规范（技术路线定稿）

本文档记录 `Sid9017/element` 已确认并实机验证通过的渲染架构与 3D 资产生产规范。

## 1. 定稿技术路线

- **唯一引擎与渲染栈**：**Rust (`edition = 2021`) + `raylib-sys 6.0` + `gizlet-device-input` (`v1.4.2`)**，全端统一 OpenGL 3.3（桌面）/ OpenGL ES 3.0（Gizlet OS 掌机）/ WebGL 2（`gizlet.io`），不引入 Godot / Unity 等外部重引擎。
- **锁定视觉渲染管线（纯哑光绘本水粉）**：已通过 `src/bin/hero3d/gouache.rs`（与 `tools/scene/preview/` 保持同源）正式合入可玩主程序，形成冻结渲染底座：
  1. `2048×2048` 方向光 PCF 软阴影（暖阳顶光 + 冷青灰阴影 + 树冠斑驳投影 + 石灯笼暖琥珀局部反射光）；
  2. G-Buffer（世界法线 + 线性深度）后处理细腻 2D 绘本微描边（`Style 01` / `Style 02`）与柔和胶片色调映射；
  3. 实体环境道具 **100% 纯哑光**（零高光/零金属度，`RGB = 去光照漫反射, A = Cycles 烘焙 AO`）；唯一例外是水灵，身体就是水，用两档共用的活水材质 `living_water.glsl`（半透明、亮边、流动的光纹）；
  4. **角色（主角五态 + 4 位自然同伴）**使用专用 2D 绘本感着色器；
  5. **水体、瀑布、草地与地形**使用极简几何 + 自定义 GLES 3.0 着色器与 `shore_sdf.png` / 法线向上传递草地。

## 2. 资产职责分工（严禁越界）

| 资产类型 | 生产方式 | 存放路径 | 说明 |
| :--- | :--- | :--- | :--- |
| **静态英雄道具 / 建筑地标** | ImageGen / Nano Banana 概念图 → Tripo Studio → `tools/scene/import_prop.py` | `assets/scene/concepts/`、`assets/scene/props/` | 石门、石灯笼、木槽、木筏、古树桩、巨岩、桥梁、窑体、风铃柱、石碑等 |
| **地形 / 草地 / 水体面片 / 踏石 / 基础角色** | Blender 脚本 `tools/scene/build_env.py` + GLES 3.0 Shader | 构建产出至 `target/scene_env/` | 含地形手绘贴图、`shore_sdf.png`、7,200 簇法线传递草地、水体/瀑布面片 |
| **唯一资产注册表 & 关卡布景** | 数据驱动 JSON | `assets/scene/catalog.json`、`assets/scene/materials.json`、`assets/scene/scenes/*.json` | **禁止**再建第二份资产账本；所有 Tripo UUID、面数、米制尺寸统一登记在 `catalog.json` |
| **无文字 BGM / 音效** | Lyria 4 + `tools/audio/` + `src/sound.rs` | `assets/audio/` | 零弦乐、零管乐纯自然声景 |

## 3. 新增 / 局部替换单个道具的标准流水线

后续新增章节道具或局部翻新已有道具时，按以下 4 步执行即可，**无需改动渲染器代码**：

### Step 1：生成孤立白底概念图（ImageGen / Nano Banana）
- 必须满足：**纯白底（无场景背景、无地面投影）、3/4 透视视角、100% 哑光手绘水粉风格、零文字、零写实金属反光**，色板对齐 `assets/scene/style_bible.json`。
- 保存至 `assets/scene/concepts/<nn>_<slug>.jpg`。

### Step 2：Tripo Studio 建模（强制参数）
- **模型选择**：
  - **H3.0**（~25 积分）：石块、巨石门、石灯笼、窑体等实体闭合结构（背面脑补更稳，不易凭空长出异物）。
  - **H3.5**（关闭 Ultra，~40 积分）：花冠、细瓣、细枝、镂空等 H3.0 容易糊成一团的结构。`58` 小金冠减到 900 面，花瓣仍然分明。
  - **P2.0 Smart Mesh**（~100 积分）：木槽、藤蔓木筏、盘根树根、风铃等镂空、凹槽或细枝叶结构；先试 H3.5，做不好再用。
- **必选开关**：`Texture = ON (2K)`、`Remove Lighting = ON`、`PBR = OFF`，导出 `.glb`。
- **导出前必查**：在 3D 视口旋转 180° 确认**背面无脑补异物（如梯子/门洞）和明显破洞**；有异常则直接免费重试（Retry）。
- **严禁提交未处理的原始高模 `.glb` 入库**（放到会话临时目录作为输入即可）。

### Step 3：Blender 5.1 一键标准化入库
```bash
blender --background --python tools/scene/import_prop.py -- \
  --id 08_stone_bell \
  --input /path/to/raw_tripo.glb \
  --tris 4000 \
  --axis y \
  --size 2.2
```
脚本会自动完成：
1. Y-up 米制缩放 & 底部中心轴心 `(0, 0, 0)` 归一化；
2. 焊点（`Merge by Distance`）消除 Tripo UV 接缝重复顶点，防止减面裂开；
3. 压至掌机面数预算：只出现一次的大件 **2,500–5,000 面**；一屏会有好几件的（松树、灌木、树桩、石墙、香蒲）**800–2,400 面**；
4. Smart UV + 1K 纯哑光漫反射高烘低 + Cycles Metal GPU 烘焙 AO 至 Alpha。画面上很小或很素的登记到 `SMALL`（512 px），整座建筑登记到 `LARGE`（2048 px）；
5. 输出 **raylib 兼容 PNG 版** `assets/scene/props/<id>.glb`（**禁止内嵌 JPEG**，因 `raylib-sys` 默认未启用 JPEG 解码器）与 `assets/scene/props/<id>_rgba.png`。

减面后法线会重新计算，不沿用原始模型的。平顶、直边的石料（池沿、石柱）要登记到 `parts.py` 的 `HEWN`：棱角处断开法线，平面才不会出现三角形的明暗斑。整团小叶子的灌木登记到 `HULLS`：减面会把叶子变成碎片，所以改用一层光滑外壳，叶子只画在贴图上；里面是空心的模型也用它去掉看不见的内壁。

Tripo 给的是一整块不会动的模型，游戏也只读静态网格。**会动、会单独变色的部分要拆成几件**，由程序逐件摆放：在 `tools/scene/parts.py` 里为该 ID 写一个拆分函数并登记到 `SPLITS`，每件各出一份 `.glb` 和 `_rgba.png`，日志里的 `at=[x, 高, z]` 就是它在整体里的位置，抄进游戏代码。拆开后露出的断面必须补上，动起来才不会看到空壳。绕轴转的部件把原点放在轴上，轴歪了先校直。现有例子：`27`（轮和轴、木叉）、`29`（身体、水裙、珠环）、`31`（甲壳、头、两组腿）、`33`（整朵、花瓣、萼片、花粉球）、`47`（门、冰凌）、`51`（闸柱、石盘）、`52`（花环、水珠）、`57`（柱身、花苞）。

第二关会动的模型改为每个部件单独建模、再拼成一件。单独的部件放在 `assets/scene/parts/`（各一份 `.glb` 和 `_rgba.png`），由哪几件拼成登记在 `catalog.json` 的 `source.pieces`，位置和动作写在 `tools/scene/assemble_gorge.py` 的 `SETS`。改了部件就重新拼一次，参数是编号：

```bash
python3 tools/scene/assemble_gorge.py assets/scene/parts assets/scene/props 73
```

游戏和安装包都不读 `parts/`。`assets/` 下的模型、图片和声音由 Git LFS 保存，规则在 `.gitattributes`。

要接成一排、弯成固定弧度或放宽净空的模型登记到 `BENDS`：`39`（六段拼成一整圈的石环）、`48`（六节接成一座空桥）、`54`（遗迹圆阵的弧墙）、`45`（顶面整平）、`59`（让出门洞和小路）、`62`（顶面整平）、`08`（盆沿石头是空心的，顶面落在空腔底部，抬回石沿的高度）。

水灵这样身体就是水的模型登记到 `WATERY`：Tripo 给的青绿按明暗换成水的蓝；眼睛的位置写进 `EYES`，眼窝会先补平，再涂成墨色椭圆（别的墨色写进 `OTHER_INK`）。游戏里把它的 `mat_class` 设为 `3.0`，就会用活水材质来画。

Tripo 模型的正面朝 glTF 的 **+Z**（Blender 里是 −Y），游戏里不转就面朝南、朝向镜头。

一次导入多件：把原始模型按 `CH1_BATCH_SPECS` 里的名字放进一个文件夹，运行 `import_prop.py -- --batch-dir <文件夹> --only 29,30`。

### Step 4：注册与 2 秒实机定妆验收
1. 在 `assets/scene/catalog.json` 登记（或覆盖同名 ID 的 `source` / `tris` / `bounds_m`）；若为新道具，在 `assets/scene/scenes/<chapter>.json` 加入摆放实例。
   游戏里的新道具还要在 `wpe.rs` 的 `PROP_PHYSICS` 和 `gouache.rs` 的 `PROP_SPECS` 末尾各加一行，顺序与 `PropKind` 一致。`writes_gbuf` 默认用 `true`；设成 `false`，后面地形的描边会从模型上透出来，只有小花小草可以这样。
2. 生成一次环境基底（若 `target/scene_env` 不存在）并直接用 `tools/scene/preview` 出图校验：
```bash
blender --background --python tools/scene/build_env.py
cargo build --release --manifest-path tools/scene/preview/Cargo.toml
PREVIEW_STYLES=0,1 tools/scene/preview/target/release/elements_style_lab \
  assets/scene target/scene_env target/scene_preview scenes/ch1_showcase.json
```
确认日志**零警告、零报错**，且 5 机位截图构图、尺寸、接缝与水粉光影自然融合，即可提交。

## 4. 能力边界说明（哪些改图换模即可，哪些仍需代码配合）

- **可直接「概念图 → Tripo → `import_prop.py` → 替换」的内容（约 85% 场景美术工作量）**：
  - 全部静态道具、岩石、建筑、植物桩、桥梁、灯笼、装饰物的**新增与局部翻新**（同 ID 覆盖文件即可，游戏代码零修改）。
- **仍需少量工程/Shader 配合的 3 类内容**：
  1. **实机性能收尾（底座已合入）**：哑光水粉 + 2048 柔影 + G-Buffer 2D 微描边 + Tripo 7 英雄 GLB 加载管线已通过 `src/bin/hero3d/gouache.rs` 正式合入主程序并在 macOS 实机验收；后续仅需在 Gizlet OS（GLES 3.0）真机做一次帧率验证，即可全面进入“冻结渲染、只做内容”阶段。
  2. **跨章节新气候/氛围调色**：如第 4 章余烬暖红、第 6 章沸泉蒸汽，只需在关卡 JSON 中配置新的太阳光色/阴影色/点光源，不需重写渲染器。
  3. **动态流体/特效与可动机关**：水面、瀑布、火焰、风丝、草浪、主角五态形变继续走 Shader/粒子；旋转水车、翻斗闸门、水灵、可动陶龟等会动的东西按 Step 3 拆件，姿态由游戏代码按状态逐件算出（例子见 `src/bin/hero3d/` 的 `pool.rs`、`critters.rs`、`works.rs`），不用骨骼动画。
