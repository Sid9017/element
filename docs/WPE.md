# Elements — World Physics Engine (WPE) 规则与验证规范

本文档是 `Sid9017/element` 的 **世界物理模型（World Physics Engine, WPE）唯一权威规范**，供人类开发者与所有 Coding Agent 共同遵循。

> **强制铁律**：后续任何新增或修改的游戏元素、3D 道具、材质、贴图、地形、机关或交互实体，**必须**先对照本规范确定其物理属性、碰撞通道、接地策略与持久化规则，同步注册到 `src/bin/hero3d/wpe.rs`（以及 `assets/scene/catalog.json` / `assets/scene/materials.json`），并保证 `./scripts/dev.sh test` 中全部 `wpe::tests::*` 单元测试 100% 通过。

---

## 1. 行业参考与架构设计

WPE 吸收并融合了业界成熟系统化游戏的三大核心实践，并以零外部重依赖、纯 Rust 无头可测试的方式落地：

| 业界范式 | 参考来源 | 在 Elements WPE 中的落地 |
| :--- | :--- | :--- |
| **物理引擎 + 化学交互矩阵分离** | *The Legend of Zelda: BotW / TotK*（Havok Physics + Chemistry Engine） | `wpe.rs` 统一管理重力、弹跳、空气阻力、浮力、碰撞与防穿模；同时为每种表面材质声明元素化学标签（可燃、吸水、导共振、受风、可踩踏），遵循「元素改变材质、元素改变元素、材质不自发传染材质」三定律 |
| **视觉与物理材质解耦 + 碰撞通道矩阵** | Unreal Engine（`UPhysicalMaterial` + Collision Channels） & Source Engine（VPhysics + `surfaceproperties.txt`） | 视觉材质（`materials.json` / Tripo RGBA 贴图）与物理材质（`WpeMaterial`：密度、浓度/粘滞度、有效重力系数、弹性系数、摩擦、空气阻力、浮力）严格映射；对象按 `CollisionLayer` 决定阻挡、支撑、弹跳、穿透或浮水 |
| **自动化关卡几何 CI 校验** | Unreal Map Check / Unity LevelValidator / AAA 空间单元测试 | 每次运行 `./scripts/dev.sh test`，无头自动检查全部场景实例的**接地/防浮空**（含所有树根与根拱）、**实体防穿模**、**蘑菇弹跳力学**、**轻飘花苞重力/弹跳/落点不消失**及**全地图交互状态落盘往返** |

---

## 2. 世界物理常数与全局容差

所有数值均以米（`m`）、秒（`s`）、千克（`kg`）为单位，定义于 `src/bin/hero3d/wpe.rs`：

| 常数 | 数值 | 说明 |
| :--- | :--- | :--- |
| `GRAVITY` | `19.0 m/s²` | 基准重力加速度（与主角跳跃手感 `sim.rs` 对齐） |
| `AIR_DENSITY` | `1.225 kg/m³` | 空气密度，用于轻质花苞/孢子阻力计算 |
| `WATER_DENSITY` | `1000.0 kg/m³` | 溪水密度；`material.density < WATER_DENSITY` 的动态物体落水后产生浮力 |
| `MAX_FLOAT_GAP_M` | `0.06 m` | 接地道具任意结构支点离地最大允许缝隙；超过即判定为「浮空」并由 WPE 自动修正或测试报错 |
| `MAX_SOLID_CLIP_M` | `0.05 m` | 两个独立 `SolidStatic` 碰撞体允许的最大水平穿透深度；超过即由 WPE 自动分离并测试告警 |
| `SLOPE_EMBED_MARGIN_M` | `0.06 m` | 斜坡接地最小埋深余量，防止网格三角形折线处露缝 |
| `SETTLE_SPEED_MPS` | `0.14 m/s` | 动态物体速度低于此阈值且贴地/浮水持续 `0.25 s` 后进入 `Settled` 静止状态，**永久留在地图中且落盘** |

---

## 3. 物理材质库（`WpeMaterialId`）

新增或修改任何贴图/材质时，必须归属到下列之一（或在 `wpe.rs` 与 `materials.json` 中同步扩展）：

| `WpeMaterialId` | 对应视觉材质 (`materials.json`) | 密度 (`kg/m³`) | 浓度/粘滞度 (`0..1`) | 重力倍率 | 弹性 `restitution` | 地面摩擦 | 起跳抓地 `jump_traction` | 空气阻力 | 浮水 | 元素化学标签 |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: | :--- |
| `Stone` | `stone_slab_grey/warm/cool` | `2500` | `1.00` | `1.00` | `0.18` | `0.85` | `1.00` | `0.06` | 否 | 导共振、防火、防水 |
| `WoodBark` | `wood_bark_warm`, `wood_timber_warm` | `640` | `0.90` | `1.00` | `0.24` | `0.78` | `1.00` | `0.10` | 是 | 可燃、浮水 |
| `MeadowSoil` | `terrain_meadow_shore` | `1650` | `0.85` | `1.00` | `0.12` | `0.90` | `1.00` | `0.05` | 否 | 吸水、可长草 |
| `VelvetMoss` | `moss_velvet`, `cliff_turf_green` | `320` | `0.55` | `0.90` | `0.30` | `0.92` | `1.00` | `0.18` | 是 | 吸水、可燃（干燥时）、缓冲落地 |
| `PackedSnow` | 高海拔积雪（`y >= +82 m`） | `420` | `0.36` | `1.00` | `0.06` | `0.28` | `0.84` | `0.22` | 是 | **低摩擦微打滑 + 一段起跳发力衰减（84%）**：起跳蹬雪吃力，高台需精准连贯二段跳（空中二段跳全额发力） |
| `GlazeIce` | 峰顶冰釉坡/冰台（`y >= +94 m`） | `917` | `0.08` | `1.00` | `0.12` | `0.09` | `0.76` | `0.02` | 是 | **强滑行惯性 + 坡面重力下滑 + 一段起跳衰减（76%）**：极易打滑，冲坡必须借初速或连贯二段跳 |
| `SoftFoliage` | `meadow_grass_velvet`, `lily_pad_green`, `petal_blossom_pink` | `140` | `0.18` | `0.45` | `0.22` | `0.35` | `1.00` | `0.95` | 是 | 可穿透、受风摆动、可踩压、干燥可燃 |
| `BounceMushroom` | `20_bounce_mushroom_cluster` / 霜雪弹菌 | `280` | `0.42` | `1.00` | `1.32` | `0.55` | `1.00` | `0.15` | 是 | **主动弹性蓄力回弹**：先压缩下陷再以 `MUSHROOM_LAUNCH_VY = 11.2 m/s` 高弹发射 + 阻尼余振 |
| `FloralBud` | 圆形花苞 / 脆果 / 荆棘苞 (`BrittleBurr`, `BramblePod`) | `165` | `0.22` | `0.32` | `0.74` | `1.85` | `1.00` | `0.82` | 是 | **轻飘飘质感**：低有效重力、明显空气阻尼与微飘摆、多次弹跳后自然落停不消失、受风推动、落水漂浮 |
| `SporePuff` | 浮空孢子球 / 喷气菇 (`SporePuff`, `Puffshroom`, `VineNode`) | `110` | `0.15` | `0.24` | `0.78` | `1.60` | `1.00` | `1.05` | 是 | 超轻飘浮、高回弹、强受风、落水漂浮 |
| `ChitinShell` | 鹅卵甲虫 / 苔藓滚甲虫 (`MossyShellBeetle`) | `1350` | `0.88` | `0.88` | `0.46` | `2.60` | `1.00` | `0.18` | 否 | 马里奥式踩背缩壳 + 踢飞台球弹射破墙/敲钟/破笼 |
| `MossCritter` | 苔藓蛭 / 岩角羊 (`MossLeech`, `RockRam`) | `920` | `0.62` | `0.78` | `0.52` | `2.35` | `1.00` | `0.28` | 是 | 软弹受击抛飞、可落水漂浮或停于地面不消失 |
| `SpringWater` | `water_spring_turquoise`, `water_cascade_foam` | `1000` | `0.25` | `1.00` | `0.08` | `0.22` | `0.92` | `0.00` | — | 熄灭火焰、润湿草地、浮起低密度物体、产生水波 |
| `OriginInk` | `actor_ink_black` | `1080` | `0.68` | `1.00` | `0.28` | `0.80` | `1.00` | `0.12` | 否 | 粘弹性主体、可蓄力压缩与高弹跳 |

> **如何判断新资产的物理材质？**
> 1. 岩石/石碑/石门/石灯/卵石 → `Stone`
> 2. 树干/树根/木槽/木筏/跷跷板/水车 → `WoodBark`
> 3. 泥土坡/路砖/断崖 → `MeadowSoil` 或 `Stone`
> 4. 草丛/野花/蕨类/浮萍 → `SoftFoliage`（严禁设为实体阻挡）
> 5. 弹簧菌盖/软弹平台 → `BounceMushroom`
> 6. 任何轻质可击飞花苞/种子/孢子球 → `FloralBud` 或 `SporePuff`（必须使用 `WpeBody` 模拟重力+阻力+多次弹跳+自然落停+落盘，**严禁定时凭空消失**）

---

## 4. 碰撞通道与交互响应矩阵（`CollisionLayer`）

| `CollisionLayer` | 与主角交互 | 与动态物体 (`WpeBody`) 交互 | 与静态实体互相检测 | 典型组件 |
| :--- | :--- | :--- | :---: | :--- |
| `SolidStatic` | 水平滑动防穿模（保留切向速度） | 弹性反射并推离（按合成 `restitution`） | **是（自动去穿模）** | 石门双柱、石灯、立石、巨岩、树干核心、石磬柱、石隙岩、石洞墙、水车架 |
| `WalkableDeck` | 可站立/行走的上表面支撑（`floor` 高度与视觉顶面严格对齐） | 支撑并可弹跳/滚落 | 否（允许贴合地面/水面） | 踏步石板、露水石凹边、木筏、跷跷板、倒木桥、龟壳桥、碎石板 |
| `ElasticBouncer` | 站上或落下即触发 **2 阶段弹性压缩 → 弹射发射 → 余振** | 同样可把飞来/弹来的花苞高弹弹起 | 否 | 弹性红褐伞菌簇 (`20_bounce_mushroom_cluster`) |
| `DynamicBody` | 接触推开或跳撞（Jump-Bump）施加冲量；静止后仍可再次碰撞互动 | 相互分离避免重叠 | 否（实时动态解算） | 圆形花苞、孢子球、甲虫、岩羊、滚石、荆棘苞 |
| `SoftFoliage` | 完全可穿透，触发草叶压弯/风摆 | 完全可穿透 | 否 | 草丛、野花簇、羽叶蕨、睡莲叶、青苔垫、路径土砖 |
| `WaterSurface` | 涉水减速/溅水/水形态融合 | 密度 `< 1000` 时浮起并带阻尼荡漾 | 否 | Z3 溪流、Z4 河道、B4 浅湾、Z8 崖泉 |

---

## 5. 接地策略与防浮空/防穿模规则

### 5.1 接地模式（`GroundingRule`）

所有 3D 资产必须在 `wpe.rs` 的 `PROP_PHYSICS` 表中声明其精确接地策略与**源自真实 GLB 网格的局部支点轮廓**：

1. **`FootprintGrounded { radius, embed }`**（石灯、立石、巨岩、石磬柱、蘑菇、古树冠树、草花蕨等）
   - 采样中心及 8 方位足缘锚点 `(lx, ly, lz)` 变换后的世界地形高度 `terrain(wx, wz)`。
   - 自动计算 `pos.y = min_i(terrain(wx_i, wz_i) - ly_i * scale.y) - embed`，保证在斜坡上**下坡侧边缘永不悬空**。
2. **`CliffDrapedRoot { collar_radius, collar_local_y, embed }`**（`06_gnarled_cliff_tree` 盘根抓崖古树桩）
   - 该模型顶部树干基座与背侧表根肩部位于 `local_y ≈ 0.95..1.29 m`，前侧垂崖长根下探至 `local_y ≈ 0.00 m`。
   - WPE 强制按**全 1.95 m 根系跨度与表根肩环 (`collar_local_y = 1.24 m`)** 在全 8 方位取最小地形高度落座，同时令垂根朝向下坡方向，使树干与全部表根及末端须根紧密扎入地表、深根自然扎进土层或崖壁，**彻底杜绝树根浮空与根系穿入邻石**。
3. **`ArchTwoFoot { foot_x, foot_z, embed }`**（`01_dolmen_stone_arch`、`15_grotto_alcove_arch`）
   - 分别检测左右双柱脚/拱壁底缘的地形高度并取低值落座；拱门中央通道保持净空（仅双侧柱脚写入 `SolidStatic`）。
4. **`WaterFloating { water_level, draft }`**（`05_vine_wooden_raft`、`19_lily_pad_duckweed`）
   - 锚定对应水域水位 `wl - draft`。
5. **`BridgeSpan { embed }`**（`04_hollow_log_trough`、`26_seesaw_log_wedge`、`27_wooden_waterwheel_mill` 及程序化 `gnarled_root_arch`）
   - 所有桥墩/根拱两端端点必须深入地表至少 `0.12 m` 或明确承接在已校验的实体支座上；**禁止出现悬空端点**。
6. **`DynamicSimulated`**（所有可击飞花苞、孢子球、自然生物、可推滚石）
   - 位置与高度由 WPE 刚体/浮力积分器实时驱动，并与静态碰撞体做防穿模分离。

### 5.2 自动发现与修复穿模（Auto-Detect & Auto-Fix Clipping）

WPE 在两个层面自动发现并修复穿模：

1. **静态布景编译/初始化阶段（`wpe::resolve_ch1_layout`）**：
   - **Step 1（接地校验与修复）**：扫描每个静态实例的全部结构支点，若存在浮空（`gap > MAX_FLOAT_GAP_M`），自动下沉至安全贴地高度并记录 `floating_fixed`。
   - **Step 2（实体去穿模）**：扫描全部非同组 `SolidStatic` 实例对，若水平碰撞圆重叠且垂直区间相交（穿透 `> MAX_SOLID_CLIP_M`），按质量/优先级沿最小分离向量自动推离并重新接地，记录 `clipping_fixed`。
   - **Step 3（测试断言守门）**：单元测试同时验证「修复后零浮空、零穿模」以及「原始人工摆放坐标本身无严重设计穿模或阻断主路径」。
2. **运行时物理子步（`Hero` 与 `WpeBody`）**：
   - 主角与所有动态物体每帧子步均调用 `wpe::depenetrate_against_solids(...)`（同时支持**圆柱体**与**旋转 OBB 包围盒**，覆盖 `EarthCliff` 断崖块、`MossVines` 青苔堆、`HollowTrough` 木槽、`WetFissure` 湿石隙、树干、巨岩、立石、石磬、石门柱脚与石洞墙）；对可站立顶面（如 `EarthCliff` 草皮顶面、`VineRaft` 木筏、`SoilTile` 土路砖、`MossyBoulder` 巨岩顶），跳上顶面时自动由 `wpe::static_deck_floor` 承托，侧向接近则严格阻挡防穿模。
   - **严禁刚体误标为软植被**：任何刚性/实心材质（`Stone`、`WoodBark`、`MeadowSoil`、`VelvetMoss`）且高度 `> 0.35 m` 的道具，严禁声明为 `SoftFoliage`；单元测试会自动遍历全图刚体并用模拟主角从四向直冲验证零穿模。

---

## 6. 重点交互物理标准

### 6.1 弹性蘑菇（`ElasticPadState`）
- **视觉与碰撞一致**：蘑菇顶面物理支撑高度严格等于当前缩放后的伞盖顶高（不穿入蘑菇体内）。
- **两阶段清晰弹感（「站上去弹一下」）**：
  1. **蓄力下压阶段（`0.085 s`）**：主角走上或落上伞盖即触发；伞盖明显下压变扁变宽（`sy: 1.0 → 0.56`, `sxz: 1.0 → 1.34`），动态支撑面随之同步下沉，主角跟着下压蓄力（`squish` + 向下压感）。
  2. **爆发回弹 + 阻尼余振阶段（`0.95 s`）**：蓄力结束瞬间触发高弹发射（`MUSHROOM_LAUNCH_VY = 11.2 m/s`，单次弹高 `~3.30 m`、配合空中二段跳可达 `~4.4 m`，严格突破 `3.35..3.55 m` 必经高崖门坎），恢复双段跳，主角纵向拉长并伴随短促打击停顿、弹性音效（`SquishBoing`）与伞盖向外扩散的孢子光环；蘑菇本体冲高过冲（`sy → 1.32`）并以阻尼正弦振荡回稳。

### 6.1b 高海拔冰雪物理（`PackedSnow` / `GlazeIce`）与大地图工程约束
- **冰雪打滑与蹬雪起跳衰减**：`sim.rs` 每帧读取当前立足面的 `WpeMaterial`（通过 `scene::floor_below` 混合高度场 + 3D `SolidPlatform` 叠层查询）。在 `PackedSnow`（`y >= +82 m`）上地面加速度与减速摩擦骤降为 `0.28`、一段起跳冲量乘 `jump_traction = 0.84`；在 `GlazeIce`（`y >= +94 m`）上摩擦低至 `0.09`、叠加顺坡重力下滑分量、一段起跳乘 `0.76`，而**空中二段跳保持 100% 全额推力**，从而自然塑造“山顶打滑、需反复找准二段跳节奏才能登顶”的手感。
- **560m × 520m 流式分块与滑窗物理**：渲染层使用 `32m × 32m` LRU 流式地块 + `4.0m` 远景全景网格，环境物理场（风/水波/湿润/燃烧）使用跟随主角动态滑动的 `40m × 40m`（`80 × 80`）滑窗 Clipmap，确保大地图恒定锁定 **60 FPS**。

### 6.2 轻飘可弹跳圆形花苞（`WpeBody` — `FloralBud` / `SporePuff`）
- **轻飘飘质感**：使用 `FloralBud` 材质（`gravity_scale = 0.32`, `air_drag = 0.82`, `restitution = 0.74`），击飞后空中滞空轻盈并带微弱风漂与柔和摇曳。
- **多次弹跳与碰撞防穿模**：落地按法线/坡度与 `restitution` 连续弹跳，碰撞树干/岩石/石柱等 `SolidStatic` 弹性反弹，遇峡谷边界与峭壁回弹折返，落水则凭借 `density < 1000` 浮于水面轻晃。
- **逐步停稳永不消失**：随空气阻力与地面摩擦衰减至低于 `SETTLE_SPEED_MPS` 后转为 `Settled`，留在最终落点 `(x, y, z)` 持续渲染；玩家走近可再次击弹挪动位置。

### 6.3 视觉特效与草地渲染准则（VFX Scheme C+D & Meadow Option 2+7）
- **严禁原始几何特效**：禁止使用硬边圆环（`draw_ground_ring`）、半透明圆球（`DrawSphereEx` 光晕/光点）或圆柱环（`draw_mushroom_bounce_ring`）充当交互高亮或引导特效。所有交互高亮、灯火余烬、收集物微光、引路风息与蘑菇弹射均由 `src/bin/hero3d/vfx.rs` 的柔边着色器粒子与卷曲烟带（**方案 C 东方金箔青烟 + 方案 D 克制自然微光**）驱动。
- **草海规范（`meadow.rs`，参照 *After The Wind*）**：草地严格归属 `SoftFoliage`（绝不产生实体碰撞），整片山谷是一张连续的长草毯。
  - **任何地方都不许露出光秃的绿色地面**：地面上画着同样的草叶，真草长在它上面，草短一点或断掉的地方也看不出底。有单元测试检查。
  - **一根草一个颜色**，取自扎根处的色块。同一色块里草叶融成一片，只有深色草丛前缘的草尖才显出清晰的轮廓。小花成簇稀疏点缀，西北翼另有银芒草穗。
  - 草只在小路和岩石边变稀，边缘参差，路边散落卵石和细枝。
- **草的触感（`tread.rs`）**：身体经过时草叶向四周分开，一离开就弹回，**不留下足迹**。落地推开一圈草，受击和点灯时近处草叶短暂泛出黄绿亮光，石灯照暖附近的草尖。主角在草上的影子边缘随草叶参差。

### 6.4 山谷小路（`valley_paths.rs` / `world_spec.rs`）
- **草地看得见，走得到的只有小路**：主角只能走在 `playable_corridor_clearance(x, z, unlocked)` 小于 `0.28 m` 的地方。新增小路只改 `valley_paths.rs` 的 `PATHS` / `ROOMS`，不要在别处另画可走区域。
- **宽度按全宽计**：小路全宽 `2.8–5.5 m`，表里的 `hw` 是**半宽**（`1.4..=2.75`）。只有营地、谜题场地、圣池和水面可以更宽。
- **带一点迷宫**：每隔 `7–8 m` 拐一次弯；相邻两条路隔 `7–9 m`，看得到、但要自己找入口。每个翼区都要有绕回来的环路、短的死胡同观景点，以及从里侧打开的回程捷径。单向台阶只能跳下，不能爬回。
- **路边用景物说明边界，但不砌围栏**：踩实的泥土、长草、崖壁和水面本身就标出了路。`verges.rs` 再零散摆些石头、倒木、树桩、蕨丛、灌木、残墙、立石、芦苇和歪脖树：间距不等，相邻两处不同类，不挡住小路和主角。不要用一种东西沿路排成一行。
- **空气墙外的地面要抬高**：路两旁走不过去的地方，地面从空气墙处隆起，让人一眼看出那里不是路。石壁高 `1.4–2.0 m`，草坡高 `0.85–1.45 m`，石壁和草坡交替出现，高低不一，避免像一道整齐的围栏；雪线以上改成柔和的雪堆，不露岩石；镜头与小路之间的一侧更低，不挡住主角的脚。规则写在 `world_spec.rs` 的 `shoulder`，改空气墙的位置时它会跟着变，不要另外手摆。
- **永远走得回圣池**：任何机关开或关的状态下，从任意可走位置都能走回圣池。会开关的路用解锁位控制（`1/2` 东山倒木，`3` 西翼渡台，`4` 荆棘，`5` 裂石墙）。

### 6.5 角色被挡住时（`veil.glsl` / `view.rs` / `mist.rs`）
- 挡在镜头与主角之间的树、崖壁会在主角周围变半透明。开口形状只写在 `veil.glsl`，由地形、地面深度、道具和描边四个着色器共用，**不要在各着色器里另写一份**。改开口大小时，同步改 `gouache.rs` 的 `OPENING`（有单元测试核对两处一致）。
- 在东山背面，开口会扩大到整段山路，前方山体化开。只要山体挡住主角就必须透开，由单元测试逐米检查。
- **镜头只沿视线后退，从不换方向**：平时的位置若被山体占住，`view.rs` 让镜头平滑退到山外，画面比例不变。镜头动身前山体已经化开，平时位置之前的东西也一律不画，所以画面不会闪。不要让镜头在一帧里跳到另一个距离。
- **切开的山体里铺一层雾**：`mist.rs` 逐条检查视线，落不到地面的才盖上雾，靠近路面时渐渐变薄。先画雾、再画主角，他就始终站在雾前面。雾里的草叶和雪坎也不会切进他的轮廓：`mist::draw` 告诉 `actor.vert` 他身前的雾有多浓，雾越浓，他的深度就越往镜头方向让，最多 2 m；没有雾的地方照旧趟草。改 `veil.glsl` 里切掉山体的范围时，要同步改 `mist.rs` 的 `Cut::takes`（有单元测试核对）。
- **先读完贴图再丢弃像素**：着色器里若在采样前 `discard`，显卡会给开口边缘选错贴图清晰度，画面上出现一圈近黑色的虚线。
- 摆树时用 `wpe::off_lane_spot`，它会避开会挡住小路的位置。
- **先写地面深度，最后才给地面上色**：山体前后重叠很多层，给地面上色最费时间。每帧先由 `Garden::lay_ground_depth` 只写深度，再画道具，最后由 `Garden::draw` 给看得见的地面上色；打乱这个顺序，山上每帧耗时会翻倍。
- `grove.vert` 里会移动的东西（水面、漂浮物、树叶）不能写进这份深度，否则会露缝。新增会动的种类时，同步在 `ground_depth.vert` 里排除。

### 6.6 掌机画质（`quality.rs` / `lite.rs`）
- Gizlet OS 掌机（R36S、R36Max2 等，Mali-G31）用低配画质，电脑上用 `ELEMENT_QUALITY=lite` 查看。画面应与高配接近，改画面时两档都要截图对比。
- **地面颜色只写在 `grove.frag`**：低配用同一个着色器把每块地面（连同阴影）预先画成一张图，每帧只叠笔触。道具材质和水面另有一份（`lite_props.*`、`lite_water.*`），改 `grove.*` 时要同步改。
- 开口形状在低配里由 `lite_vert.glsl` / `lite_frag.glsl` 计算，改 `veil.glsl` 时要同步改。
- 着色器里 `HALF` 表示 16 位精度就够，用于颜色和权重；世界坐标、贴图坐标和时间不能用。
- `pace.rs` 决定 3D 画面的清晰度和帧率。掌机系统会告知显卡画完每一帧的时刻（`chip.rs`），由此直接选出能按时画完的最高清晰度：主程序和显卡都来得及才上 60 帧，否则稳定 30 帧，每帧正好停留两次屏幕刷新（`beat.rs`）。其他设备没有这个信息，就按实际帧率一档一档试。
- **镂空最费显卡**：低配的地面着色器分四档（`lite.rs` 的 `Kind`）。只有真正可能挡住主角的那几格地面才用会镂空的一档，由 `gouache.rs` 的 `Opening::marks` 逐格判断；改开口形状时要同步改它（有单元测试对照着色器的公式核对）。
- **所有网格共用一块显存**（`depot.rs`），后台线程算好后直接写进去。不要给单个网格另建缓冲区：掌机的驱动每帧要为用到的每个缓冲区多花约 `0.02 ms`。
- **不要让显卡一口气忙太久**：连续忙 `0.5 s` 会被系统当成卡死而重启。加载时的大活要拆成小块，每块之后调用 `gpu::begin()`。
- 驱动自己的后台线程在 `quality.rs` 里关掉了。开着它，主程序每帧要多花约 `10 ms`。

### 6.7 第一章四处谜题的物理
| 子嗣 | 代码 | 规则 |
| :--- | :--- | :--- |
| `#3` 滚石破棘 | `boulder.rs` | 巨石由木楔卡住，碰它不会动；按 A 撬开木楔后顺土石槽滚下，撞碎荆棘并打开道路 |
| `#6` 石碗双磬 | `encounters.rs` | 踩背缩壳后踢飞，壳在圆形石壁、石磬和石笼上反弹；`4 s` 内两根石磬都响，石笼才碎 |
| `#7` 萤灵追逐 | `wisp.rs` | 靠近就沿小路逃，每 `3 s` 在拐角探头并发出笑声；截停三次后现身 |
| `#9` 五音石板 | `encounters.rs` | 站上中心石听旋律，再按原序踩五块石板，完成两轮后中心石沉下、托出子嗣 |

---

## 7. 全地图交互状态持久化（落盘契约）

所有玩家可修改的地图交互状态均通过 `src/save.rs` 原子落盘（写 `progress.txt.tmp` 后原子重命名为 `progress.txt`）：

- **必须落盘的内容**：
  - 全部 5 座战略石灯点燃状态与最近存档点（点亮任一石灯后，随处可开地图并传送到任一已点亮的石灯）；
  - 主角上次安全落脚坐标、当前解锁元素形态（`unlocked_forms`，收集 12 只水元素子嗣（三翼各至少 3 只）唤醒水元素母灵后永久解锁 `Form::Water`）；
  - 全部 15 只水元素子嗣（12 只主线 + 3 只隐藏）的收集状态（碰到即收集，自行回圣池，不跟随主角）、水元素母灵唤醒状态、三翼机关状态（东翼 2 处捷径倒木、西翼木楔/60m 滚石/荆棘栅/双水车浮台、西北翼破石墙/双石磬/破石笼/露水石盆）；
  - **全部 `WpeBody` 动态物体的实时/落停状态**（`active`、`settled`、最终坐标 `(x, y, z)` 与速度 `(vx, vy, vz)`），包括可击飞圆形花苞与西翼巨型滚石。
- **写入时机**：每次交互状态发生变更后节流自动落盘（`~0.5 s`），关键节点（石灯点燃、花苞落停、机关解开）及退出窗口时立即强制落盘。
- **兼容与隔离**：读取旧存档保持向后兼容；小路布局改动时递增 `story.rs` 的 `LAYOUT`，旧存档保留进度，并从最近点亮的石灯重新开始；截图模式（`ELEMENT_CAPTURE`）不读写玩家存档以保持确定性。

---

## 8. Agent 开发接入清单与单元测试门禁

当你（任何 Coding Agent）新增或修改以下任一内容时，**必须按顺序执行**：

1. **新增/修改 3D 资产或贴图**：
   - 先按 `docs/PIPELINE.md` 规范导入并登记到 `assets/scene/catalog.json` / `assets/scene/materials.json`；
   - 在 `src/bin/hero3d/wpe.rs` 为该资产补齐 `PropPhysicsSpec`（物理材质、碰撞通道、接地策略、真实 GLB 支点轮廓、碰撞半径）；
   - 若为可交互/动态物体，使用 `WpeBody` 或 `ElasticPadState`，并将状态字段加入 `WorldSaveState`（`src/save.rs`）。
2. **运行强制 WPE 测试门禁**：
   ```bash
   ./scripts/dev.sh test
   ```
   必须确认以下全部测试项通过：
   - `world_spec::tests::east_snow_mountain_meets_36_layer_110m_10min_volume_budget` — 校验东翼雪峰 `>= 36` 层、垂直落差 `>= 110 m`、盘山展长 `>= 1,200 m`、不间断攀爬预算 `>= 10 min`；
   - `wpe::tests::all_28_tripo_props_have_valid_wpe_specs_and_match_catalog` — 全部 28 资产均已注册且物理参数合法、与 GLB/目录一致；
   - `wpe::tests::chemistry_rules_and_snow_ice_materials_are_consistent` — 校验 `PackedSnow` / `GlazeIce` 与元素化学矩阵常数一致性；
   - `wpe::tests::snow_and_ice_materials_reduce_grip_and_first_jump_impulse_in_hero_sim` — 校验主角在积雪与冰面滑行距离显著更长且一段起跳高度严格低于草地；
   - `wpe::tests::east_mountain_hard_mushroom_gates_exceed_hero_double_jump_yet_clear_with_mushroom` — 校验东翼必经蘑菇高崖严格超出二段跳上限，且借弹性蘑菇可稳定跃上；
   - `wpe::tests::mushroom_bounce_compresses_and_launches_hero_end_to_end` — 端到端校验站上蘑菇触发两阶段压缩下压与高弹发射；
   - `wpe::tests::all_ch1_static_props_are_grounded_with_zero_clipping` — 校验 `560m × 520m` 全图静态道具及古树根拱零浮空、零穿模；
   - `wpe::tests::wpe_auto_detects_and_fixes_floating_roots_and_solid_clipping` — 故意注入浮空树根与穿模实体时，WPE 自动检测并修复为零缺陷；
   - `wpe::tests::rescuing_sprites_awakens_water_mother_and_unlocks_water_morph_exit` — 校验收集足够的水元素子嗣即唤醒水元素母灵、教会水形态及全地图交互状态（含花苞落停）原子落盘无损往返；
   - `world_spec::tests::valley_lanes_keep_the_design_width_and_only_rooms_open_up` — 校验小路全宽不超过设计值；
   - `world_spec::tests::hero_can_always_walk_back_to_the_pool` — 校验任意可走位置都能回到圣池；
   - `play_tests::*` — 由模拟玩家实际走完每条小路、爬完 36 层雪峰并解开 `#3` / `#6` / `#7` / `#9`；
   - `gouache::tests::wherever_the_mountain_hides_hero_the_view_opens` — 逐米校验主角被山体挡住时画面必定透开；
   - `sim::tests::valley_of_water_spirit_lantern_teleport_combat_and_water_exit_work` — 端到端校验石灯点燃与雪峰一键传送回山脚、甲虫踩壳战斗、水幕门阻挡原墨/放行水形态通关；
   - `vfx::tests::vfx_emits_bounded_finite_particles_and_ribbons_for_lanterns_sprites_and_mushrooms` — 验证石灯、水元素母灵/子嗣与蘑菇弹射柔边粒子及烟带受顶点上限保护。
