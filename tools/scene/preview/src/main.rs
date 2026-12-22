//! V4 Data-Driven Enumerable Asset Registry + Studio Gouache Matte Fairytale Renderer
//! (Rust / raylib-sys 6.0 / OpenGL 3.3 & GLES 3.0 compatible).
//!
//! Features:
//! - Loads `catalog.json`, `materials/materials.json`, and `scenes/showcase_scene.json`
//! - Loads every individual Blender `.glb` asset ONCE + its per-asset Cycles-baked
//!   hand-painted gouache texture (`RGB = gouache albedo`, `A = Cycles raytraced AO`)
//! - Binds smooth baked `shore_sdf.png` to the water shader for razor-smooth anime shorelines
//! - Passes `lantern_lights` for warm hearth bounce lighting onto nearby stones & grass
//! - Real 2048x2048 physics-driven PCF soft shadow pass synced to every instance transform!

mod shaders;

use raylib_sys::{self as rl, Camera3D, CameraProjection, ConfigFlags as F, Matrix, Vector3 as V};
use serde::Deserialize;
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};

const W: i32 = 1280;
const H: i32 = 720;
const SHADOW_SIZE: i32 = 2048;

#[derive(Deserialize)]
struct CatalogDoc {
    assets: Vec<AssetEntry>,
}

#[derive(Deserialize)]
struct AssetEntry {
    id: String,
    mesh: String,
    #[serde(default)]
    texture: Option<String>,
    casts_shadow: bool,
    tris: i32,
}

#[derive(Deserialize)]
struct MaterialsDoc {
    materials: Vec<MaterialEntry>,
}

#[derive(Deserialize)]
struct MaterialEntry {
    id: String,
    class: String,
    albedo: [f32; 3],
    #[serde(default = "default_moss_col")]
    moss_color: [f32; 3],
    texture: Option<String>,
}

fn default_moss_col() -> [f32; 3] {
    [0.46, 0.70, 0.25]
}

#[derive(Deserialize)]
struct SceneDoc {
    sun_dir: [f32; 3],
    #[serde(default)]
    shore_sdf_texture: Option<String>,
    #[serde(default)]
    lantern_lights: Vec<[f32; 3]>,
    instances: Vec<SceneInstance>,
}

#[derive(Deserialize)]
struct SceneInstance {
    asset: String,
    material: String,
    pos: [f32; 3],
    rot_deg: [f32; 3],
    scale: [f32; 3],
    #[serde(default)]
    moss: f32,
}

struct StyleSpec {
    id: i32,
    slug: &'static str,
}

const STYLES: [StyleSpec; 8] = [
    StyleSpec { id: 0, slug: "01_target_gouache_storybook" },
    StyleSpec { id: 1, slug: "02_ghibli_ink_contour" },
    StyleSpec { id: 2, slug: "03_sculpted_cel_planes" },
    StyleSpec { id: 3, slug: "04_sunlit_golden_meadow" },
    StyleSpec { id: 4, slug: "05_handpainted_watercolor" },
    StyleSpec { id: 5, slug: "06_spring_morning_mist" },
    StyleSpec { id: 6, slug: "07_miniature_diorama_craft" },
    StyleSpec { id: 7, slug: "08_handheld_crisp_cel" },
];

struct CameraShot {
    suffix: &'static str,
    pos: V,
    target: V,
    fovy: f32,
}

fn compile_shader(vs_body: &str, fs_body: &str) -> rl::Shader {
    let vs = CString::new(format!("{}{}", shaders::HEADER, vs_body)).unwrap();
    let fs = CString::new(format!("{}{}", shaders::HEADER, fs_body)).unwrap();
    unsafe {
        let sh = rl::LoadShaderFromMemory(vs.as_ptr(), fs.as_ptr());
        assert!(sh.id != rl::rlGetShaderIdDefault() && sh.id > 0, "Shader failed to compile!");
        sh
    }
}

fn load_tex(path: &Path, clamp: bool) -> rl::Texture2D {
    let p = CString::new(path.to_string_lossy().as_bytes()).unwrap();
    unsafe {
        let mut tex = rl::LoadTexture(p.as_ptr());
        assert!(tex.id > 0, "Failed to load texture: {}", path.display());
        rl::GenTextureMipmaps(&mut tex);
        rl::SetTextureFilter(tex, rl::TextureFilter::TEXTURE_FILTER_TRILINEAR as i32);
        let wrap = if clamp {
            rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32
        } else {
            rl::TextureWrap::TEXTURE_WRAP_REPEAT as i32
        };
        rl::SetTextureWrap(tex, wrap);
        tex
    }
}

fn load_glb(path: &Path) -> rl::Model {
    let p = CString::new(path.to_string_lossy().as_bytes()).unwrap();
    unsafe {
        let m = rl::LoadModel(p.as_ptr());
        assert!(m.meshCount > 0, "Failed to load GLB: {}", path.display());
        m
    }
}

fn set_vec4(sh: rl::Shader, name: &CStr, v: [f32; 4]) {
    unsafe {
        let loc = rl::GetShaderLocation(sh, name.as_ptr());
        if loc >= 0 {
            rl::SetShaderValue(sh, loc, v.as_ptr().cast(), rl::ShaderUniformDataType::SHADER_UNIFORM_VEC4 as i32);
        }
    }
}

fn set_mat(sh: rl::Shader, name: &CStr, m: Matrix) {
    unsafe {
        let loc = rl::GetShaderLocation(sh, name.as_ptr());
        if loc >= 0 {
            rl::SetShaderValueMatrix(sh, loc, m);
        }
    }
}

fn set_int(sh: rl::Shader, name: &CStr, val: i32) {
    unsafe {
        let loc = rl::GetShaderLocation(sh, name.as_ptr());
        if loc >= 0 {
            rl::SetShaderValue(sh, loc, (&val as *const i32).cast(), rl::ShaderUniformDataType::SHADER_UNIFORM_INT as i32);
        }
    }
}

fn bind_tex_slot(sh: rl::Shader, name: &CStr, slot: i32, tex_id: u32) {
    unsafe {
        rl::rlActiveTextureSlot(slot);
        rl::rlEnableTexture(tex_id);
        set_int(sh, name, slot);
        rl::rlActiveTextureSlot(0);
    }
}

fn matrix_mul(a: Matrix, b: Matrix) -> Matrix {
    unsafe { rl::MatrixMultiply(a, b) }
}

fn build_transform(pos: [f32; 3], rot_deg: [f32; 3], scale: [f32; 3]) -> Matrix {
    unsafe {
        let ms = rl::MatrixScale(scale[0], scale[1], scale[2]);
        let mr = rl::MatrixRotateXYZ(V::new(
            rot_deg[0].to_radians(),
            rot_deg[1].to_radians(),
            rot_deg[2].to_radians(),
        ));
        let mt = rl::MatrixTranslate(pos[0], pos[1], pos[2]);
        matrix_mul(matrix_mul(ms, mr), mt)
    }
}

fn build_light_vp(sun_dir: V) -> Matrix {
    unsafe {
        let target = V::new(0.3, 0.3, 0.0);
        let pos = V::new(target.x + sun_dir.x * 16.0, target.y + sun_dir.y * 16.0, target.z + sun_dir.z * 16.0);
        let view = rl::MatrixLookAt(pos, target, V::new(0.0, 1.0, 0.0));
        let proj = rl::MatrixOrtho(-9.2, 9.2, -9.2, 9.2, 1.0, 34.0);
        matrix_mul(view, proj)
    }
}

fn draw_model_meshes(model: &rl::Model, mat: rl::Material, transform: Matrix) {
    unsafe {
        for i in 0..model.meshCount as usize {
            rl::DrawMesh(*model.meshes.add(i), mat, transform);
        }
    }
}

fn build_screen_quad() -> rl::Mesh {
    let mut verts: [f32; 18] = [
        -1.0, -1.0, 0.0,   1.0, -1.0, 0.0,   1.0,  1.0, 0.0,
        -1.0, -1.0, 0.0,   1.0,  1.0, 0.0,  -1.0,  1.0, 0.0,
    ];
    let mut uvs: [f32; 12] = [
        0.0, 0.0,   1.0, 0.0,   1.0, 1.0,
        0.0, 0.0,   1.0, 1.0,   0.0, 1.0,
    ];
    let mut mesh = rl::Mesh {
        vertexCount: 6,
        triangleCount: 2,
        vertices: verts.as_mut_ptr(),
        texcoords: uvs.as_mut_ptr(),
        ..Default::default()
    };
    unsafe { rl::UploadMesh(&mut mesh, false) };
    mesh.vertices = std::ptr::null_mut();
    mesh.texcoords = std::ptr::null_mut();
    mesh
}

fn mat_class_code(class: &str, asset_id: &str) -> f32 {
    if asset_id == "lily_pad" {
        return 6.0;
    }
    match class {
        "stone" => 0.0,
        "wood" => 1.0,
        "terrain" => 2.0,
        "foliage" => 3.0,
        "actor" => 4.0,
        "moss" => 5.0,
        "emissive" => 7.0,
        "petal" => 8.0,
        _ => 0.0,
    }
}

struct LoadedAsset {
    model: rl::Model,
    tex: Option<rl::Texture2D>,
    casts_shadow: bool,
    tris: i32,
}

fn resolve_asset_path(scene_dir: &Path, env_dir: &Path, rel: &str) -> PathBuf {
    let p_scene = scene_dir.join(rel);
    if p_scene.exists() {
        return p_scene;
    }
    let p_env = env_dir.join(rel);
    if p_env.exists() {
        return p_env;
    }
    panic!("Asset file not found in scene_dir ({}) or env_dir ({}): {}", scene_dir.display(), env_dir.display(), rel);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Modes:
    //   2 args: <combined_assets_dir> <out_dir>
    //   3+ args: <repo_scene_dir> <env_build_dir> <out_dir> [scene_rel_json]
    let (scene_dir, env_dir, out_dir, scene_rel) = if args.len() >= 4 {
        (
            PathBuf::from(&args[1]),
            PathBuf::from(&args[2]),
            PathBuf::from(&args[3]),
            args.get(4).cloned().unwrap_or_else(|| "scenes/ch1_showcase.json".to_string()),
        )
    } else if args.len() == 3 {
        let d = PathBuf::from(&args[1]);
        (d.clone(), d, PathBuf::from(&args[2]), "scenes/showcase_scene.json".to_string())
    } else {
        panic!("Usage: elements_style_lab <assets/scene> <env_build_dir> <out_dir> [scenes/ch1_showcase.json]");
    };
    std::fs::create_dir_all(&out_dir).unwrap();

    let catalog: CatalogDoc = serde_json::from_str(&std::fs::read_to_string(scene_dir.join("catalog.json")).unwrap()).unwrap();
    let mat_path = if scene_dir.join("materials.json").exists() {
        scene_dir.join("materials.json")
    } else {
        env_dir.join("materials/materials.json")
    };
    let mat_doc: MaterialsDoc = serde_json::from_str(&std::fs::read_to_string(mat_path).unwrap()).unwrap();
    let scene_json_path = resolve_asset_path(&scene_dir, &env_dir, &scene_rel);
    let scene_doc: SceneDoc = serde_json::from_str(&std::fs::read_to_string(scene_json_path).unwrap()).unwrap();

    let active_styles: Vec<usize> = match std::env::var("PREVIEW_STYLES") {
        Ok(val) if !val.trim().is_empty() => val
            .split(',')
            .filter_map(|s| s.trim().parse::<usize>().ok())
            .filter(|&i| i < STYLES.len())
            .collect(),
        _ => (0..STYLES.len()).collect(),
    };

    unsafe {
        rl::SetTraceLogLevel(rl::TraceLogLevel::LOG_WARNING as i32);
        rl::SetConfigFlags((F::FLAG_WINDOW_HIDDEN as u32) | (F::FLAG_MSAA_4X_HINT as u32));
        rl::InitWindow(W, H, c"Elements Matte Gouache Scene Preview".as_ptr());
        assert!(rl::IsWindowReady(), "OpenGL window failed");
    }

    let mut tex_cache: HashMap<String, rl::Texture2D> = HashMap::new();
    let mut get_tex = |rel: &str| -> rl::Texture2D {
        *tex_cache.entry(rel.to_string()).or_insert_with(|| {
            let full = resolve_asset_path(&scene_dir, &env_dir, rel);
            load_tex(&full, true)
        })
    };

    // Load every enumerable GLB asset ONCE + its RGBA (Albedo + Cycles AO) texture!
    let mut assets: HashMap<String, LoadedAsset> = HashMap::new();
    for a in &catalog.assets {
        let model = load_glb(&resolve_asset_path(&scene_dir, &env_dir, &a.mesh));
        let tex = a.texture.as_deref().map(&mut get_tex);
        assets.insert(
            a.id.clone(),
            LoadedAsset {
                model,
                tex,
                casts_shadow: a.casts_shadow,
                tris: a.tris,
            },
        );
    }

    let mut materials: HashMap<String, (&MaterialEntry, Option<rl::Texture2D>)> = HashMap::new();
    for m in &mat_doc.materials {
        let tex = m.texture.as_deref().map(&mut get_tex);
        materials.insert(m.id.clone(), (m, tex));
    }

    let shore_sdf_tex = scene_doc
        .shore_sdf_texture
        .as_deref()
        .map(&mut get_tex)
        .expect("Missing shore_sdf_texture in showcase_scene.json");

    // Precompute world transforms for all scene instances
    struct ReadyInst {
        asset: String,
        material: String,
        xform: Matrix,
        moss: f32,
        is_water: bool,
        casts_shadow: bool,
    }
    let mut insts = Vec::with_capacity(scene_doc.instances.len());
    let mut rendered_tris: i64 = 0;
    for si in &scene_doc.instances {
        let a = assets.get(&si.asset).unwrap_or_else(|| panic!("Unknown asset: {}", si.asset));
        let (mat_e, _) = materials.get(&si.material).unwrap_or_else(|| panic!("Unknown material: {}", si.material));
        rendered_tris += a.tris as i64;
        insts.push(ReadyInst {
            asset: si.asset.clone(),
            material: si.material.clone(),
            xform: build_transform(si.pos, si.rot_deg, si.scale),
            moss: si.moss,
            is_water: mat_e.class == "water",
            casts_shadow: a.casts_shadow,
        });
    }
    println!(
        "V4 AssetRegistry loaded {} unique Blender GLB assets, {} textures, {} materials -> {} scene instances ({} rendered tris)",
        assets.len(),
        tex_cache.len(),
        materials.len(),
        insts.len(),
        rendered_tris
    );

    let sh_shadow = compile_shader(shaders::SHADOW_VS, shaders::SHADOW_FS);
    let sh_gbuf = compile_shader(shaders::GBUF_VS, shaders::GBUF_FS);
    let sh_opaque = compile_shader(shaders::OPAQUE_VS, shaders::OPAQUE_FS);
    let sh_water = compile_shader(shaders::WATER_VS, shaders::WATER_FS);
    let sh_post = compile_shader(shaders::POST_VS, shaders::POST_FS);

    let rt_shadow = unsafe { rl::LoadRenderTexture(SHADOW_SIZE, SHADOW_SIZE) };
    let rt_gbuf = unsafe { rl::LoadRenderTexture(W, H) };
    let rt_opaque = unsafe { rl::LoadRenderTexture(W, H) };
    let rt_comp = unsafe { rl::LoadRenderTexture(W, H) };
    let rt_final = unsafe { rl::LoadRenderTexture(W, H) };
    unsafe {
        rl::SetTextureFilter(rt_shadow.texture, rl::TextureFilter::TEXTURE_FILTER_POINT as i32);
        rl::SetTextureWrap(rt_shadow.texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
        for rt in [&rt_gbuf, &rt_opaque, &rt_comp, &rt_final] {
            rl::SetTextureFilter(rt.texture, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            rl::SetTextureWrap(rt.texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
        }
    }

    let quad = build_screen_quad();
    let mut mat_shadow = unsafe { rl::LoadMaterialDefault() };
    mat_shadow.shader = sh_shadow;
    let mut mat_gbuf = unsafe { rl::LoadMaterialDefault() };
    mat_gbuf.shader = sh_gbuf;
    let mut mat_opaque = unsafe { rl::LoadMaterialDefault() };
    mat_opaque.shader = sh_opaque;
    let mut mat_water = unsafe { rl::LoadMaterialDefault() };
    mat_water.shader = sh_water;
    let mut mat_post = unsafe { rl::LoadMaterialDefault() };
    mat_post.shader = sh_post;

    let sun_dir = V::new(scene_doc.sun_dir[0], scene_doc.sun_dir[1], scene_doc.sun_dir[2]).normalize();
    let light_vp = build_light_vp(sun_dir);
    let ident = Matrix::identity();
    let white_tex = unsafe { rl::rlGetTextureIdDefault() };

    let l0 = scene_doc.lantern_lights.first().copied().unwrap_or([1.56, 1.22, -1.24]);
    let l1 = scene_doc.lantern_lights.get(1).copied().unwrap_or([4.38, 1.18, 0.08]);

    let shots = [
        CameraShot { suffix: "full",  pos: V::new(1.35, 8.00, 9.55), target: V::new(0.35, 0.35, -0.25), fovy: 24.5 },
        CameraShot { suffix: "stone", pos: V::new(3.55, 4.15, 3.45), target: V::new(2.85, 0.90, -1.45), fovy: 27.0 },
        CameraShot { suffix: "wood",  pos: V::new(0.70, 4.05, 4.15), target: V::new(-1.35, 0.55, -0.75), fovy: 26.5 },
        CameraShot { suffix: "road",  pos: V::new(3.80, 4.40, 4.85), target: V::new(2.65, 0.25, -0.45), fovy: 27.0 },
        CameraShot { suffix: "water", pos: V::new(0.75, 4.05, 5.75), target: V::new(-0.20, 0.05, 1.05), fovy: 26.5 },
    ];

    // PASS 1: 2048x2048 Directional Shadow Map from ALL shadow-casting instances!
    unsafe {
        rl::BeginTextureMode(rt_shadow);
        rl::ClearBackground(rl::Color::WHITE);
        rl::rlEnableDepthTest();
        rl::rlDisableBackfaceCulling();
        rl::rlDisableColorBlend();
        rl::rlEnableShader(sh_shadow.id);
        set_mat(sh_shadow, c"lightVP", light_vp);
        for ins in &insts {
            if !ins.is_water && ins.casts_shadow {
                let a = &assets[&ins.asset];
                draw_model_meshes(&a.model, mat_shadow, ins.xform);
            }
        }
        rl::rlDrawRenderBatchActive();
        rl::rlEnableColorBlend();
        rl::EndTextureMode();
    }

    for shot in &shots {
        let cam = Camera3D {
            position: shot.pos,
            target: shot.target,
            up: V::new(0.0, 1.0, 0.0),
            fovy: shot.fovy,
            projection: CameraProjection::CAMERA_PERSPECTIVE as i32,
        };

        // PASS 2: G-Buffer (World Normal + Linear Depth)
        unsafe {
            rl::BeginTextureMode(rt_gbuf);
            rl::ClearBackground(rl::Color::new(128, 255, 128, 255));
            rl::rlSetClipPlanes(1.0, 40.0);
            rl::BeginMode3D(cam);
            rl::rlDisableBackfaceCulling();
            rl::rlDisableColorBlend();
            for ins in &insts {
                if !ins.is_water {
                    let a = &assets[&ins.asset];
                    draw_model_meshes(&a.model, mat_gbuf, ins.xform);
                }
            }
            rl::rlDrawRenderBatchActive();
            rl::rlEnableColorBlend();
            rl::EndMode3D();
            rl::EndTextureMode();
        }

        for &st_idx in &active_styles {
            let st = &STYLES[st_idx];
            let draw_all_opaque = |mat_op: &mut rl::Material| unsafe {
                rl::rlEnableShader(sh_opaque.id);
                set_mat(sh_opaque, c"lightVP", light_vp);
                set_vec4(sh_opaque, c"uCamPos", [shot.pos.x, shot.pos.y, shot.pos.z, 2.4]);
                set_vec4(sh_opaque, c"uSunDir", [sun_dir.x, sun_dir.y, sun_dir.z, 0.0]);
                set_vec4(sh_opaque, c"uLantern0", [l0[0], l0[1], l0[2], 1.0]);
                set_vec4(sh_opaque, c"uLantern1", [l1[0], l1[1], l1[2], 1.0]);
                bind_tex_slot(sh_opaque, c"uShadow", 1, rt_shadow.texture.id);
                for ins in &insts {
                    if ins.is_water {
                        continue;
                    }
                    let a = &assets[&ins.asset];
                    let (me, mat_tex_opt) = &materials[&ins.material];
                    // Prefer per-asset Cycles gouache bake texture; fall back to material texture!
                    let (tex_id, has_gouache_tex) = if let Some(t) = a.tex {
                        (t.id, if me.class == "terrain" { 0.0 } else { 1.0 })
                    } else if let Some(t) = mat_tex_opt {
                        (t.id, 0.0)
                    } else {
                        (white_tex, 0.0)
                    };
                    set_vec4(sh_opaque, c"uBaseCol", [me.albedo[0], me.albedo[1], me.albedo[2], ins.moss]);
                    set_vec4(sh_opaque, c"uMossCol", [me.moss_color[0], me.moss_color[1], me.moss_color[2], 0.0]);
                    set_vec4(sh_opaque, c"uParams", [st.id as f32, mat_class_code(&me.class, &ins.asset), has_gouache_tex, 0.0]);
                    bind_tex_slot(sh_opaque, c"uAlbedoTex", 0, tex_id);
                    (*mat_op.maps).texture.id = tex_id;
                    draw_model_meshes(&a.model, *mat_op, ins.xform);
                }
                rl::rlDrawRenderBatchActive();
            };

            // PASS 3: Opaque Scene Color Pass
            unsafe {
                rl::BeginTextureMode(rt_opaque);
                rl::ClearBackground(rl::Color::new(136, 186, 178, 255));
                rl::rlSetClipPlanes(1.0, 40.0);
                rl::BeginMode3D(cam);
                rl::rlDisableBackfaceCulling();
                rl::rlDisableColorBlend();
                draw_all_opaque(&mut mat_opaque);
                rl::rlEnableColorBlend();
                rl::EndMode3D();
                rl::EndTextureMode();
            }

            // PASS 4: Composite Opaque + Transparent Refracting SDF Water Modules
            unsafe {
                rl::BeginTextureMode(rt_comp);
                rl::ClearBackground(rl::Color::new(136, 186, 178, 255));
                rl::rlSetClipPlanes(1.0, 40.0);
                rl::BeginMode3D(cam);
                rl::rlDisableBackfaceCulling();
                rl::rlDisableColorBlend();
                draw_all_opaque(&mut mat_opaque);

                rl::rlEnableColorBlend();
                rl::BeginBlendMode(rl::BlendMode::BLEND_ALPHA as i32);
                rl::rlDisableDepthMask();
                rl::rlEnableShader(sh_water.id);
                set_mat(sh_water, c"lightVP", light_vp);
                set_vec4(sh_water, c"uCamPos", [shot.pos.x, shot.pos.y, shot.pos.z, 2.4]);
                set_vec4(sh_water, c"uScreenSize", [W as f32, H as f32, 0.0, 0.0]);
                set_vec4(sh_water, c"uParams", [st.id as f32, 0.0, 0.0, 0.0]);
                bind_tex_slot(sh_water, c"uSceneColor", 0, rt_opaque.texture.id);
                bind_tex_slot(sh_water, c"uNormalDepth", 1, rt_gbuf.texture.id);
                bind_tex_slot(sh_water, c"uShadow", 2, rt_shadow.texture.id);
                bind_tex_slot(sh_water, c"uShoreSdf", 3, shore_sdf_tex.id);
                (*mat_water.maps).texture.id = rt_opaque.texture.id;
                for ins in &insts {
                    if ins.is_water {
                        let a = &assets[&ins.asset];
                        draw_model_meshes(&a.model, mat_water, ins.xform);
                    }
                }
                rl::rlDrawRenderBatchActive();
                rl::rlEnableDepthMask();
                rl::EndBlendMode();
                rl::EndMode3D();
                rl::EndTextureMode();
            }

            // PASS 5: Post-Process (G-Buffer Depth+Normal Hand-Drawn Ink / Watercolor / Tilt-Shift / Filmic)
            unsafe {
                rl::BeginTextureMode(rt_final);
                rl::ClearBackground(rl::Color::BLACK);
                rl::rlDisableDepthTest();
                rl::rlDisableBackfaceCulling();
                rl::rlDisableColorBlend();
                rl::rlEnableShader(sh_post.id);
                set_vec4(sh_post, c"uScreenSize", [W as f32, H as f32, 0.0, 0.0]);
                set_vec4(sh_post, c"uParams", [st.id as f32, 0.0, 0.0, 0.0]);
                bind_tex_slot(sh_post, c"uSceneColor", 0, rt_comp.texture.id);
                bind_tex_slot(sh_post, c"uNormalDepth", 1, rt_gbuf.texture.id);
                (*mat_post.maps).texture.id = rt_comp.texture.id;
                rl::DrawMesh(quad, mat_post, ident);
                rl::rlDrawRenderBatchActive();
                rl::rlEnableColorBlend();
                rl::rlEnableDepthTest();
                rl::EndTextureMode();

                let mut img = rl::LoadImageFromTexture(rt_final.texture);
                rl::ImageFlipVertical(&mut img);
                let out_path = out_dir.join(format!("{}_{}.png", st.slug, shot.suffix));
                let c_out = CString::new(out_path.to_string_lossy().as_bytes()).unwrap();
                assert!(rl::ExportImage(img, c_out.as_ptr()), "Export failed");
                rl::UnloadImage(img);
            }
        }
        println!("Captured all 8 V4 styles for shot: {}", shot.suffix);
    }

    unsafe { rl::CloseWindow(); }
    println!("ALL 40 V4 STUDIO GOUACHE RUST RENDERS COMPLETE in {}!", out_dir.display());
}
