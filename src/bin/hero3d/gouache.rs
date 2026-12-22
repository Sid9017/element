//! Studio Matte Gouache Storybook rendering pipeline + Tripo Hero GLB prop registry
//! for real-time playable `hero3d` (OpenGL 3.3 / GLES 3.0 compatible).
//!
//! Pipeline per frame:
//!   1. Moving texel-snapped 2048x2048 directional shadow map (`rt_shadow`)
//!   2. G-Buffer pass (`rt_gbuf`: world normal + linearized depth) for delicate micro-silhouette
//!   3. Opaque + transparent world color pass (`rt_scene`: terrain, grass, Tripo GLBs, hero, story, water)
//!   4. Fullscreen Matte Gouache post-process (warm-slate micro-outline + storybook vignette + gentle ACES)
use super::{
    scene::{
        scene, terrain, B4_WATER_LEVEL, LANTERN_COUNT, LANTERN_POS, RING_CENTER, ROOT_HOLLOW_POS,
        SW_COVE_CENTER, UPPER_POOL_X, UPPER_POOL_Z, UPPER_WATER_LEVEL, WATER_LEVEL, WHEEL_PLUNGE,
        Z4_WATER_LEVEL,
    },
    story::Story,
};
use raylib_sys::{self as rl, Camera3D, Matrix, Vector3 as V};
use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};

pub const SHADOW_SIZE: i32 = 2048;
const SHADOW_EXTENT: f32 = 14.5;
const SHADOW_DIST: f32 = 26.0;
const SHADOW_NEAR: f32 = 1.0;
const SHADOW_FAR: f32 = 60.0;

pub const SUN_DIR_RAW: [f32; 3] = [-0.56, 0.74, -0.37];

pub fn sun_dir() -> V {
    V::new(SUN_DIR_RAW[0], SUN_DIR_RAW[1], SUN_DIR_RAW[2]).normalize()
}

fn glsl_header() -> &'static str {
    if cfg!(any(feature = "gizlet-os", target_os = "emscripten")) {
        "#version 300 es\nprecision highp float;\n"
    } else {
        "#version 330\n"
    }
}

const SHADOW_VS: &str = r#"
in vec3 vertexPosition;
uniform mat4 matModel;
uniform mat4 lightVP;
out float vDepth;
void main() {
    vec4 wp = matModel * vec4(vertexPosition, 1.0);
    vec4 lp = lightVP * wp;
    vDepth = lp.z * 0.5 + 0.5;
    gl_Position = lp;
}
"#;

const SHADOW_FS: &str = r#"
in float vDepth;
out vec4 finalColor;
vec4 packDepth24(float d) {
    float v = clamp(d, 0.0, 0.999999);
    vec3 enc = fract(v * vec3(1.0, 255.0, 65025.0));
    enc.xy -= enc.yz * (1.0 / 255.0);
    return vec4(enc, 1.0);
}
void main() {
    finalColor = packDepth24(vDepth);
}
"#;

const GBUF_VS: &str = r#"
in vec3 vertexPosition;
in vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matModel;
out vec3 vNormal;
out float vLinDepth;
void main() {
    vec3 n = mat3(matModel) * vertexNormal;
    vNormal = (dot(n, n) > 0.0001) ? normalize(n) : vec3(0.0, 1.0, 0.0);
    vec4 cp = mvp * vec4(vertexPosition, 1.0);
    vLinDepth = clamp((cp.w - 1.5) / 50.0, 0.0, 1.0);
    gl_Position = cp;
}
"#;

const GBUF_FS: &str = r#"
in vec3 vNormal;
in float vLinDepth;
out vec4 finalColor;
void main() {
    vec3 n = normalize(vNormal) * 0.5 + 0.5;
    finalColor = vec4(n, vLinDepth);
}
"#;

const PROP_VS: &str = r#"
in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 lightVP;
out vec3 vWorldPos;
out vec3 vWorldNorm;
out vec3 vLocalPos;
out vec2 vUv;
out vec4 vLightSpace;
void main() {
    vec4 wp = matModel * vec4(vertexPosition, 1.0);
    vWorldPos = wp.xyz;
    vWorldNorm = normalize(mat3(matModel) * vertexNormal);
    vLocalPos = vertexPosition;
    vUv = vertexTexCoord;
    vLightSpace = lightVP * wp;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}
"#;

const PROP_FS: &str = r#"
in vec3 vWorldPos;
in vec3 vWorldNorm;
in vec3 vLocalPos;
in vec2 vUv;
in vec4 vLightSpace;

uniform sampler2D uAlbedoTex; // slot 0: Per-asset Cycles Gouache Bake (RGB=delighted albedo, A=Cycles AO)
uniform sampler2D uShadow;    // slot 1: 2048x2048 Directional Shadow Map

uniform vec4 uCamPos;         // xyz = cam pos, w = time
uniform vec4 uSunDir;         // xyz = normalized toward sun
uniform vec4 uLantern0;       // xyz = nearest lit lantern hearth pos, w = glow (0..1)
uniform vec4 uLantern1;       // xyz = 2nd nearest lit lantern hearth pos, w = glow (0..1)
uniform vec4 uBaseCol;        // rgb = material tint, a = extra moss amount (0..1)
uniform vec4 uMossCol;        // rgb = extra moss tint
uniform vec4 uParams;         // x = matClass (0=stone, 1=wood), y = hasGouacheTex, z = viewCenterX, w = viewCenterZ

out vec4 finalColor;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}
float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), f.x),
               mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), f.x), f.y);
}
float fbm(vec2 p) {
    return vnoise(p) * 0.58 + vnoise(p * 2.1 + 2.7) * 0.28 + vnoise(p * 4.3 - 1.5) * 0.14;
}
float unpackDepth(vec4 c) {
    return dot(c.rgb, vec3(1.0, 1.0 / 255.0, 1.0 / 65025.0));
}
float sampleShadow(vec3 N, vec3 L) {
    vec3 proj = vLightSpace.xyz / vLightSpace.w;
    proj = proj * 0.5 + 0.5;
    if (proj.x < 0.004 || proj.x > 0.996 || proj.y < 0.004 || proj.y > 0.996 || proj.z > 0.999) {
        return 1.0;
    }
    float ndl = max(dot(N, L), 0.0);
    float bias = max(0.0026 * (1.0 - ndl), 0.00095);
    vec2 texel = vec2(1.55 / 2048.0);
    const vec2 offs[9] = vec2[9](
        vec2( 0.00,  0.00),
        vec2(-0.85, -0.45), vec2( 0.85, -0.45),
        vec2(-0.45,  0.85), vec2( 0.45,  0.85),
        vec2(-1.45,  0.25), vec2( 1.45, -0.25),
        vec2( 0.25, -1.45), vec2(-0.25,  1.45)
    );
    float lit = 0.0;
    for (int i = 0; i < 9; i++) {
        float d = unpackDepth(texture(uShadow, proj.xy + offs[i] * texel));
        lit += (proj.z - bias <= d) ? 1.0 : 0.0;
    }
    return lit / 9.0;
}

void main() {
    int matClass = int(uParams.x + 0.5);
    bool hasGouache = uParams.y > 0.5;
    vec3 N = normalize(vWorldNorm);
    vec3 L = normalize(uSunDir.xyz);

    vec3 albedo = uBaseCol.rgb;
    float ao = 1.0;
    float mossAmt = uBaseCol.a;

    if (hasGouache) {
        vec4 gTex = texture(uAlbedoTex, vUv);
        albedo = gTex.rgb * uBaseCol.rgb;
        if (matClass == 0) {
            float instVar = vnoise(vWorldPos.xz * 0.65 + vec2(vWorldPos.y * 0.4));
            albedo *= mix(0.95, 1.05, instVar);
            float bakedAO = mix(0.55, 1.0, gTex.a);
            float baseAO = mix(0.84, 1.0, smoothstep(0.0, 0.22, vLocalPos.y));
            ao = bakedAO * baseAO;
            if (mossAmt > 0.35) {
                float mn = fbm(vWorldPos.xz * 1.65 + vec2(3.1, -1.9));
                float extraMoss = smoothstep(0.72, 0.88, N.y) * smoothstep(0.76 - mossAmt * 0.42, 0.82 - mossAmt * 0.36, mn);
                vec3 mCol = mix(uMossCol.rgb * 0.78, uMossCol.rgb * 1.14, instVar);
                albedo = mix(albedo, mCol, extraMoss * 0.88);
            }
        } else {
            ao = mix(0.46, 1.0, gTex.a);
        }
    } else {
        float drift = vnoise(vWorldPos.xz * 0.8);
        albedo *= mix(0.92, 1.08, drift);
        ao = mix(0.78, 1.0, smoothstep(0.0, 0.28, vLocalPos.y));
    }

    float shadow = sampleShadow(N, L);
    float ndl = dot(N, L);

    // Warm local hearth bounce glow from the 2 closest ignited Stone Lanterns
    vec3 lanternGlow = vec3(0.0);
    if (uLantern0.w > 0.01) {
        float d0 = length(vWorldPos - uLantern0.xyz);
        float g0 = exp(-d0 * 0.95) * smoothstep(3.8, 0.1, d0) * uLantern0.w;
        lanternGlow += vec3(1.00, 0.60, 0.18) * (g0 * 0.46);
    }
    if (uLantern1.w > 0.01) {
        float d1 = length(vWorldPos - uLantern1.xyz);
        float g1 = exp(-d1 * 0.95) * smoothstep(3.8, 0.1, d1) * uLantern1.w;
        lanternGlow += vec3(1.00, 0.60, 0.18) * (g1 * 0.42);
    }

    // Style 01: Target Gouache Storybook (ZERO specular reflection on solid environment!)
    float lit = smoothstep(-0.14, 0.30, ndl) * shadow;
    float topSun = smoothstep(0.48, 0.84, ndl) * shadow;
    vec3 light = mix(vec3(0.42, 0.58, 0.72), vec3(1.02, 0.99, 0.91), lit);
    light = mix(light, vec3(1.12, 1.08, 0.95), topSun * 0.28);
    vec3 color = albedo * light * ao + albedo * lanternGlow;

    // Gentle distant spring mist far from camera focus (keeps foreground 100% crisp)
    float distFromTarget = length(vWorldPos.xz - uParams.zw);
    float haze = smoothstep(22.0, 44.0, distFromTarget) * 0.26;
    color = mix(color, vec3(0.68, 0.86, 0.84), haze);
    finalColor = vec4(color, 1.0);
}
"#;

const POST_VS: &str = r#"
in vec3 vertexPosition;
in vec2 vertexTexCoord;
out vec2 vUv;
void main() {
    vUv = vertexTexCoord;
    gl_Position = vec4(vertexPosition.xy, 0.0, 1.0);
}
"#;

const POST_FS: &str = r#"
in vec2 vUv;
uniform sampler2D uSceneColor;
uniform sampler2D uNormalDepth;
uniform vec4 uScreenSize; // xy = framebuffer px, z = dpiScale
out vec4 finalColor;

void main() {
    vec2 texel = 1.0 / uScreenSize.xy;
    vec3 col = texture(uSceneColor, vUv).rgb;

    // Style 01 Target Gouache Storybook: ultra-delicate warm-slate micro-silhouette
    float edgeRad = 0.85 * max(1.0, uScreenSize.z);
    vec2 r = texel * edgeRad;
    vec4 gL = texture(uNormalDepth, vUv + vec2(-r.x, 0.0));
    vec4 gR = texture(uNormalDepth, vUv + vec2( r.x, 0.0));
    vec4 gU = texture(uNormalDepth, vUv + vec2(0.0,  r.y));
    vec4 gD = texture(uNormalDepth, vUv + vec2(0.0, -r.y));
    float dEdge = smoothstep(0.012, 0.042, abs(gL.a - gR.a) + abs(gU.a - gD.a));
    vec3 nL = gL.rgb * 2.0 - 1.0;
    vec3 nR = gR.rgb * 2.0 - 1.0;
    vec3 nU = gU.rgb * 2.0 - 1.0;
    vec3 nD = gD.rgb * 2.0 - 1.0;
    float nEdge = smoothstep(0.58, 1.18, length(nL - nR) + length(nU - nD));
    float line = clamp(dEdge * 0.26 + nEdge * 0.08, 0.0, 0.42);
    col = mix(col, vec3(0.22, 0.26, 0.28), line);

    // Gentle storybook vignette + subtle ACES filmic rolloff
    vec2 centered = (vUv - 0.5) * vec2(1.0, 0.85);
    col *= 1.0 - 0.08 * smoothstep(0.50, 0.98, length(centered));
    vec3 a = col * (2.51 * col + 0.03);
    vec3 b = col * (2.43 * col + 0.59) + 0.14;
    col = mix(col, clamp(a / b, 0.0, 1.0), 0.28);
    finalColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    Arch = 0,
    CairnLantern = 1,
    ShrineLantern = 2,
    HollowTrough = 3,
    VineRaft = 4,
    CliffTree = 5,
    MossyBoulder = 6,
}

const PROP_COUNT: usize = 7;

struct PropAssetSpec {
    glb: &'static str,
    rgba: &'static str,
    mat_class: f32, // 0.0 = stone, 1.0 = wood
}

const PROP_SPECS: [PropAssetSpec; PROP_COUNT] = [
    PropAssetSpec { glb: "01_dolmen_stone_arch.glb", rgba: "01_dolmen_stone_arch_rgba.png", mat_class: 0.0 },
    PropAssetSpec { glb: "02_stone_lantern_cairn.glb", rgba: "02_stone_lantern_cairn_rgba.png", mat_class: 0.0 },
    PropAssetSpec { glb: "03_stone_lantern_shrine.glb", rgba: "03_stone_lantern_shrine_rgba.png", mat_class: 0.0 },
    PropAssetSpec { glb: "04_hollow_log_trough.glb", rgba: "04_hollow_log_trough_rgba.png", mat_class: 1.0 },
    PropAssetSpec { glb: "05_vine_wooden_raft.glb", rgba: "05_vine_wooden_raft_rgba.png", mat_class: 1.0 },
    PropAssetSpec { glb: "06_gnarled_cliff_tree.glb", rgba: "06_gnarled_cliff_tree_rgba.png", mat_class: 1.0 },
    PropAssetSpec { glb: "07_mossy_boulder_hero.glb", rgba: "07_mossy_boulder_hero_rgba.png", mat_class: 0.0 },
];

struct LoadedProp {
    model: rl::Model,
    rgba_tex: Option<rl::Texture2D>,
    mat_class: f32,
}

pub struct PropInstance {
    kind: PropKind,
    pos: V,
    xform: Matrix,
    tint: [f32; 3],
    moss: f32,
    cull_radius: f32,
}

fn compile_shader(vs_body: &str, fs_body: &str) -> rl::Shader {
    let header = glsl_header();
    let vs = CString::new(format!("{header}{vs_body}")).unwrap();
    let fs = CString::new(format!("{header}{fs_body}")).unwrap();
    unsafe {
        let sh = rl::LoadShaderFromMemory(vs.as_ptr(), fs.as_ptr());
        assert!(sh.id != rl::rlGetShaderIdDefault() && sh.id > 0, "Gouache shader failed to compile");
        sh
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

fn bind_tex_slot(sh: rl::Shader, name: &CStr, slot: i32, tex_id: u32) {
    unsafe {
        let loc = rl::GetShaderLocation(sh, name.as_ptr());
        if loc >= 0 {
            rl::rlActiveTextureSlot(slot);
            rl::rlEnableTexture(tex_id);
            rl::SetShaderValue(
                sh,
                loc,
                (&slot as *const i32).cast(),
                rl::ShaderUniformDataType::SHADER_UNIFORM_INT as i32,
            );
            rl::rlActiveTextureSlot(0);
        }
    }
}

fn build_transform(pos: V, rot_rad: V, scale: V) -> Matrix {
    unsafe {
        let ms = rl::MatrixScale(scale.x, scale.y, scale.z);
        let mr = rl::MatrixRotateXYZ(rot_rad);
        let mt = rl::MatrixTranslate(pos.x, pos.y, pos.z);
        rl::MatrixMultiply(rl::MatrixMultiply(ms, mr), mt)
    }
}

fn build_screen_quad() -> rl::Mesh {
    let mut verts: [f32; 18] = [
        -1.0, -1.0, 0.0,  1.0, -1.0, 0.0,  1.0,  1.0, 0.0,
        -1.0, -1.0, 0.0,  1.0,  1.0, 0.0, -1.0,  1.0, 0.0,
    ];
    let mut uvs: [f32; 12] = [
        0.0, 0.0,  1.0, 0.0,  1.0, 1.0,
        0.0, 0.0,  1.0, 1.0,  0.0, 1.0,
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

fn find_props_dir() -> Option<PathBuf> {
    if cfg!(target_os = "emscripten") {
        return None;
    }
    let rel = Path::new("assets/scene/props");
    if rel.join("01_dolmen_stone_arch.glb").is_file() {
        return Some(rel.to_path_buf());
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [dir.join("assets/scene/props"), dir.join("../assets/scene/props")] {
                if candidate.join("01_dolmen_stone_arch.glb").is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    let manifest_props = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/scene/props");
    if manifest_props.join("01_dolmen_stone_arch.glb").is_file() {
        return Some(manifest_props);
    }
    None
}

fn load_tripo_assets() -> Option<[LoadedProp; PROP_COUNT]> {
    let dir = find_props_dir()?;
    let mut out = Vec::with_capacity(PROP_COUNT);
    for spec in &PROP_SPECS {
        let glb_path = dir.join(spec.glb);
        if !glb_path.is_file() {
            for loaded in out {
                unload_loaded_prop(loaded);
            }
            return None;
        }
        let c_glb = CString::new(glb_path.to_string_lossy().as_bytes()).ok()?;
        let model = unsafe { rl::LoadModel(c_glb.as_ptr()) };
        if model.meshCount <= 0 {
            for loaded in out {
                unload_loaded_prop(loaded);
            }
            return None;
        }
        let rgba_path = dir.join(spec.rgba);
        let rgba_tex = if rgba_path.is_file() {
            CString::new(rgba_path.to_string_lossy().as_bytes()).ok().and_then(|c_tex| unsafe {
                let mut tex = rl::LoadTexture(c_tex.as_ptr());
                if tex.id > 0 {
                    rl::GenTextureMipmaps(&mut tex);
                    rl::SetTextureFilter(tex, rl::TextureFilter::TEXTURE_FILTER_TRILINEAR as i32);
                    rl::SetTextureWrap(tex, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
                    Some(tex)
                } else {
                    None
                }
            })
        } else {
            None
        };
        out.push(LoadedProp {
            model,
            rgba_tex,
            mat_class: spec.mat_class,
        });
    }
    out.try_into().ok()
}

fn unload_loaded_prop(p: LoadedProp) {
    unsafe {
        if let Some(tex) = p.rgba_tex {
            rl::UnloadTexture(tex);
        }
        rl::UnloadModel(p.model);
    }
}

fn build_ch1_instances() -> Vec<PropInstance> {
    let map = scene();
    let mut list = Vec::new();
    let mut push = |kind: PropKind, pos: V, rot_rad: V, scale: V, tint: [f32; 3], moss: f32, cull: f32| {
        list.push(PropInstance {
            kind,
            pos,
            xform: build_transform(pos, rot_rad, scale),
            tint,
            moss,
            cull_radius: cull,
        });
    };

    // 1. Primary Three-Boulder Archway Gate at Zone 1 -> Zone 2 threshold (exact alignment with Placement!)
    let gate_yaw = -map.gate.sin.atan2(map.gate.cos);
    push(
        PropKind::Arch,
        V::new(map.gate.x, map.gate_base() - 0.10, map.gate.z),
        V::new(0.0, gate_yaw, 0.0),
        V::new(1.02, 1.00, 1.00),
        [1.0, 1.0, 1.0],
        0.0,
        4.5,
    );

    // 2. All 8 Interactive Touch-Ignited Stone Lanterns (alternating Shrine & Cairn silhouettes!)
    for (idx, lamp) in map.lamps.iter().enumerate() {
        let kind = if idx % 2 == 0 {
            PropKind::ShrineLantern
        } else {
            PropKind::CairnLantern
        };
        let yaw = -lamp.sin.atan2(lamp.cos);
        push(
            kind,
            V::new(lamp.x, terrain(lamp.x, lamp.z) - 0.04, lamp.z),
            V::new(0.0, yaw, 0.0),
            V::new(1.0, 1.0, 1.0),
            [1.0, 1.0, 1.0],
            0.0,
            2.4,
        );
    }

    // 3. Opening Zone 1 (Stone Still Ring) painterly framing — immediately visible on frame 1!
    //    Camera looks from SE (+4.4, +10.6, +13.5) toward NW (RING_CENTER = 56, 42), so NW/NE rim frames the meadow.
    let (rx, rz) = RING_CENTER;
    push(
        PropKind::CliffTree,
        V::new(rx + 4.4, terrain(rx + 4.4, rz - 4.0) - 0.16, rz - 4.0),
        V::new(0.0, 0.48, 0.0),
        V::new(1.08, 1.08, 1.08),
        [1.0, 1.0, 1.0],
        0.0,
        5.5,
    );
    // Flanking sculpted Tripo velvet-moss boulders framing the Stone Still Ring meadow (strictly outside r=3.1m walkable ring!)
    for &(dx, dz, yaw_deg, sx, sy, sz) in &[
        (-3.6_f32, -1.2_f32, 22.0_f32, 0.78_f32, 0.70_f32, 0.74_f32),
        (-2.5, -3.5, -34.0, 0.66, 0.60, 0.64),
        (2.4, -3.4, 42.0, 0.74, 0.66, 0.70),
        (3.8, 1.6, -18.0, 0.72, 0.62, 0.68),
        (-3.9, 2.2, 65.0, 0.62, 0.56, 0.60),
    ] {
        let bx = rx + dx;
        let bz = rz + dz;
        push(
            PropKind::MossyBoulder,
            V::new(bx, terrain(bx, bz) - 0.08, bz),
            V::new(0.0, yaw_deg.to_radians(), 0.0),
            V::new(sx, sy, sz),
            [1.0, 1.0, 1.0],
            0.0,
            2.2,
        );
    }

    // 4. Zone 8 High Cliff Spring Hollow Log Trough (replaces procedural log_trough!)
    {
        let start = V::new(UPPER_POOL_X - 0.5, UPPER_WATER_LEVEL + 0.04, UPPER_POOL_Z + 2.1);
        let end = V::new(WHEEL_PLUNGE.0, UPPER_WATER_LEVEL - 1.35, WHEEL_PLUNGE.1);
        let mid = start.lerp(end, 0.48);
        let delta = end - start;
        let horiz = delta.x.hypot(delta.z).max(0.001);
        let yaw = delta.x.atan2(delta.z);
        let pitch = (-delta.y).atan2(horiz);
        push(
            PropKind::HollowTrough,
            V::new(mid.x, mid.y - 0.16, mid.z),
            V::new(pitch, yaw, 0.0),
            V::new(0.76, 0.85, (delta.length() / 2.95).clamp(0.85, 1.45)),
            [1.0, 1.0, 1.0],
            0.0,
            3.5,
        );
    }
    // Additional mossy hollow log spilling gently at the north bank of Zone 3 creek
    push(
        PropKind::HollowTrough,
        V::new(-18.6, terrain(-18.6, 17.9) - 0.12, 17.9),
        V::new(0.26, 0.62, 0.0),
        V::new(0.95, 0.95, 0.95),
        [1.0, 1.0, 1.0],
        0.0,
        3.2,
    );

    // 5. Vine-Bound Wooden Rafts gently floating in Zone 3 shallow creek & Zone 4 river edge
    push(
        PropKind::VineRaft,
        V::new(-14.2, WATER_LEVEL - 0.08, 13.8),
        V::new(0.0, 56.0_f32.to_radians(), 0.0),
        V::new(0.96, 0.96, 0.96),
        [1.0, 1.0, 1.0],
        0.0,
        2.8,
    );
    push(
        PropKind::VineRaft,
        V::new(21.4, Z4_WATER_LEVEL - 0.06, -1.6),
        V::new(0.0, -32.0_f32.to_radians(), 0.0),
        V::new(0.92, 0.92, 0.92),
        [1.0, 1.0, 1.0],
        0.0,
        2.8,
    );

    // 6. Gnarled Cliff Trees framing key Chapter 1 bends, Archway & Root Forest
    for &(tx, tz, yaw_deg, sc) in &[
        (34.5_f32, 23.8_f32, -25.0_f32, 1.08_f32),
        (43.8, 25.5, 42.0, 0.96),
        (-10.5, 28.8, 18.0, 1.12),
        (14.5, -4.8, -42.0, 1.06),
        (ROOT_HOLLOW_POS.0 - 5.2, ROOT_HOLLOW_POS.1 - 3.6, 35.0, 1.18),
        (ROOT_HOLLOW_POS.0 + 4.8, ROOT_HOLLOW_POS.1 - 2.2, -55.0, 1.10),
        (-22.5, -29.8, 24.0, 1.06),
        (10.2, -56.4, -18.0, 1.12),
    ] {
        push(
            PropKind::CliffTree,
            V::new(tx, terrain(tx, tz) - 0.20, tz),
            V::new(0.0, yaw_deg.to_radians(), 0.0),
            V::new(sc, sc, sc),
            [1.0, 1.0, 1.0],
            0.0,
            5.5,
        );
    }

    // 7. Sculpted Tripo Velvet-Moss Boulders along Archway, Creek, B4 Cove, SW Cave & Cliff Rim
    for &(bx, bz, y_off, yaw_deg, sx, sy, sz) in &[
        (61.5_f32, 39.0_f32, -0.10_f32, 28.0_f32, 1.05_f32, 0.95_f32, 1.00_f32),
        (46.2, 30.8, -0.08, -22.0, 0.72, 0.64, 0.68),
        (33.0, 35.5, -0.10, 48.0, 1.00, 0.88, 0.96),
        (-13.5, 29.0, -0.10, -40.0, 1.05, 0.92, 0.98),
        (-19.8, 15.2, WATER_LEVEL - 0.14 - terrain(-19.8, 15.2), 18.0, 0.74, 0.64, 0.70),
        (-11.4, 12.6, WATER_LEVEL - 0.14 - terrain(-11.4, 12.6), -35.0, 0.70, 0.60, 0.68),
        (16.8, 4.4, Z4_WATER_LEVEL - 0.14 - terrain(16.8, 4.4), 52.0, 0.76, 0.66, 0.72),
        (-14.6, -8.8, B4_WATER_LEVEL - 0.12 - terrain(-14.6, -8.8), -15.0, 0.72, 0.62, 0.70),
        (23.5, -18.5, -0.10, 12.0, 0.98, 0.88, 0.94),
        (-28.0, -17.5, -0.10, -64.0, 1.08, 0.96, 1.02),
        (SW_COVE_CENTER.0 - 2.6, SW_COVE_CENTER.1 + 1.2, -0.10, 30.0, 0.88, 0.80, 0.84),
        (-8.0, -52.5, -0.10, -28.0, 1.05, 0.94, 1.00),
        (UPPER_POOL_X - 3.2, UPPER_POOL_Z + 1.2, -0.08, 40.0, 0.76, 0.68, 0.72),
        (UPPER_POOL_X + 3.0, UPPER_POOL_Z - 1.0, -0.08, -24.0, 0.80, 0.70, 0.76),
    ] {
        push(
            PropKind::MossyBoulder,
            V::new(bx, terrain(bx, bz) + y_off, bz),
            V::new(0.0, yaw_deg.to_radians(), 0.0),
            V::new(sx, sy, sz),
            [1.0, 1.0, 1.0],
            0.0,
            2.6,
        );
    }

    list
}

pub struct GouachePipeline {
    sh_shadow: rl::Shader,
    sh_prop: rl::Shader,
    sh_post: rl::Shader,
    mat_shadow: rl::Material,
    mat_gbuf: rl::Material,
    mat_prop: rl::Material,
    mat_post: rl::Material,
    rt_shadow: rl::RenderTexture2D,
    rt_gbuf: rl::RenderTexture2D,
    rt_scene: rl::RenderTexture2D,
    rt_w: i32,
    rt_h: i32,
    quad: rl::Mesh,
    white_tex: u32,
    props: Option<[LoadedProp; PROP_COUNT]>,
    instances: Vec<PropInstance>,
    pub light_vp: Matrix,
    pub lantern0: [f32; 4],
    pub lantern1: [f32; 4],
}

impl GouachePipeline {
    pub fn new() -> Self {
        let sh_shadow = compile_shader(SHADOW_VS, SHADOW_FS);
        let sh_gbuf = compile_shader(GBUF_VS, GBUF_FS);
        let sh_prop = compile_shader(PROP_VS, PROP_FS);
        let sh_post = compile_shader(POST_VS, POST_FS);

        let mut mat_shadow = unsafe { rl::LoadMaterialDefault() };
        mat_shadow.shader = sh_shadow;
        let mut mat_gbuf = unsafe { rl::LoadMaterialDefault() };
        mat_gbuf.shader = sh_gbuf;
        let mut mat_prop = unsafe { rl::LoadMaterialDefault() };
        mat_prop.shader = sh_prop;
        let mut mat_post = unsafe { rl::LoadMaterialDefault() };
        mat_post.shader = sh_post;

        let rt_shadow = unsafe { rl::LoadRenderTexture(SHADOW_SIZE, SHADOW_SIZE) };
        unsafe {
            rl::SetTextureFilter(rt_shadow.texture, rl::TextureFilter::TEXTURE_FILTER_POINT as i32);
            rl::SetTextureWrap(rt_shadow.texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
        }

        let (rw, rh) = unsafe { (rl::GetRenderWidth().max(1), rl::GetRenderHeight().max(1)) };
        let rt_gbuf = load_screen_rt(rw, rh);
        let rt_scene = load_screen_rt(rw, rh);

        let quad = build_screen_quad();
        let white_tex = unsafe { rl::rlGetTextureIdDefault() };
        let props = load_tripo_assets();
        let instances = if props.is_some() {
            build_ch1_instances()
        } else {
            Vec::new()
        };

        Self {
            sh_shadow,
            sh_prop,
            sh_post,
            mat_shadow,
            mat_gbuf,
            mat_prop,
            mat_post,
            rt_shadow,
            rt_gbuf,
            rt_scene,
            rt_w: rw,
            rt_h: rh,
            quad,
            white_tex,
            props,
            instances,
            light_vp: Matrix::identity(),
            lantern0: [0.0; 4],
            lantern1: [0.0; 4],
        }
    }

    pub fn has_tripo_props(&self) -> bool {
        self.props.is_some()
    }

    pub fn shadow_tex_id(&self) -> u32 {
        self.rt_shadow.texture.id
    }

    pub fn ensure_targets(&mut self) {
        let (rw, rh) = unsafe { (rl::GetRenderWidth().max(1), rl::GetRenderHeight().max(1)) };
        if rw != self.rt_w || rh != self.rt_h {
            unsafe {
                rl::UnloadRenderTexture(self.rt_gbuf);
                rl::UnloadRenderTexture(self.rt_scene);
            }
            self.rt_gbuf = load_screen_rt(rw, rh);
            self.rt_scene = load_screen_rt(rw, rh);
            self.rt_w = rw;
            self.rt_h = rh;
        }
    }

    /// Computes texel-snapped directional shadow matrix around `focus` & picks the 2 nearest lit lanterns.
    pub fn prepare_frame(&mut self, focus: V, story: &Story) {
        self.ensure_targets();
        let sun = sun_dir();
        self.light_vp = build_snapped_light_vp(focus, sun);

        // Find the 2 closest lit Stone Lanterns to the camera target for real warm hearth bounce light.
        let mut best: [(f32, [f32; 4]); 2] = [(f32::INFINITY, [0.0; 4]), (f32::INFINITY, [0.0; 4])];
        for idx in 0..LANTERN_COUNT {
            let glow = story.lantern_glow[idx];
            if glow <= 0.02 {
                continue;
            }
            let (lx, lz) = LANTERN_POS[idx];
            let ly = terrain(lx, lz) + 1.05;
            let d2 = (lx - focus.x).powi(2) + (lz - focus.z).powi(2);
            let entry = [lx, ly, lz, glow];
            if d2 < best[0].0 {
                best[1] = best[0];
                best[0] = (d2, entry);
            } else if d2 < best[1].0 {
                best[1] = (d2, entry);
            }
        }
        self.lantern0 = best[0].1;
        self.lantern1 = best[1].1;
    }

    /// PASS 1: 2048x2048 directional shadow map from procedural props + visible Tripo hero GLBs.
    pub fn render_shadow_pass(&self, focus: V, garden_props: rl::Mesh) {
        unsafe {
            rl::BeginTextureMode(self.rt_shadow);
            rl::ClearBackground(rl::Color::WHITE);
            rl::rlEnableDepthTest();
            rl::rlDisableBackfaceCulling();
            rl::rlDisableColorBlend();
            rl::rlEnableShader(self.sh_shadow.id);
            set_mat(self.sh_shadow, c"lightVP", self.light_vp);

            // Procedural props (monoliths, trees, roots, flagstones)
            rl::DrawMesh(garden_props, self.mat_shadow, Matrix::identity());

            // Visible Tripo hero GLBs inside shadow frustum
            if let Some(props) = &self.props {
                for ins in &self.instances {
                    if (ins.pos.x - focus.x).hypot(ins.pos.z - focus.z) <= SHADOW_EXTENT + ins.cull_radius {
                        draw_model_meshes(&props[ins.kind as usize].model, self.mat_shadow, ins.xform);
                    }
                }
            }
            rl::rlDrawRenderBatchActive();
            rl::rlEnableColorBlend();
            rl::EndTextureMode();
        }
    }

    /// PASS 2: Screen-space G-Buffer (world normal + linear depth) for delicate gouache micro-silhouettes.
    pub fn render_gbuf_pass(&self, cam: Camera3D, garden_ground: rl::Mesh, garden_props: rl::Mesh) {
        let focus = cam.target;
        unsafe {
            rl::BeginTextureMode(self.rt_gbuf);
            rl::ClearBackground(rl::Color::new(128, 255, 128, 255));
            rl::rlSetClipPlanes(1.5, 220.0);
            rl::BeginMode3D(cam);
            rl::rlDisableBackfaceCulling();
            rl::rlDisableColorBlend();

            rl::DrawMesh(garden_ground, self.mat_gbuf, Matrix::identity());
            rl::DrawMesh(garden_props, self.mat_gbuf, Matrix::identity());
            if let Some(props) = &self.props {
                for ins in &self.instances {
                    if (ins.pos.x - focus.x).hypot(ins.pos.z - focus.z) <= 32.0 + ins.cull_radius {
                        draw_model_meshes(&props[ins.kind as usize].model, self.mat_gbuf, ins.xform);
                    }
                }
            }
            rl::rlDrawRenderBatchActive();
            rl::rlEnableColorBlend();
            rl::EndMode3D();
            rl::EndTextureMode();
        }
    }

    pub fn begin_scene_pass(&self, cam: Camera3D) {
        unsafe {
            rl::BeginTextureMode(self.rt_scene);
            rl::ClearBackground(rl::Color::new(146, 198, 190, 255));
            rl::rlSetClipPlanes(1.5, 220.0);
            rl::BeginMode3D(cam);
            rl::rlDisableBackfaceCulling();
        }
    }

    /// Draws all visible Tripo hero GLB props with Style 01 Matte Gouache shading, Cycles AO & 2048 PCF shadows.
    pub fn draw_tripo_props(&mut self, cam_pos: V, cam_target: V, time: f32) {
        let Some(props) = &self.props else {
            return;
        };
        let sun = sun_dir();
        let shadow_id = self.rt_shadow.texture.id;
        let white_tex = self.white_tex;
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlEnableShader(self.sh_prop.id);
            set_mat(self.sh_prop, c"lightVP", self.light_vp);
            set_vec4(self.sh_prop, c"uCamPos", [cam_pos.x, cam_pos.y, cam_pos.z, time]);
            set_vec4(self.sh_prop, c"uSunDir", [sun.x, sun.y, sun.z, 0.0]);
            set_vec4(self.sh_prop, c"uLantern0", self.lantern0);
            set_vec4(self.sh_prop, c"uLantern1", self.lantern1);
            bind_tex_slot(self.sh_prop, c"uShadow", 1, shadow_id);

            for ins in &self.instances {
                if (ins.pos.x - cam_target.x).hypot(ins.pos.z - cam_target.z) > 36.0 + ins.cull_radius {
                    continue;
                }
                let asset = &props[ins.kind as usize];
                let (tex_id, has_gouache) = match asset.rgba_tex {
                    Some(t) => (t.id, 1.0),
                    None => (white_tex, 0.0),
                };
                set_vec4(self.sh_prop, c"uBaseCol", [ins.tint[0], ins.tint[1], ins.tint[2], ins.moss]);
                set_vec4(self.sh_prop, c"uMossCol", [0.46, 0.72, 0.24, 0.0]);
                set_vec4(self.sh_prop, c"uParams", [asset.mat_class, has_gouache, cam_target.x, cam_target.z]);
                bind_tex_slot(self.sh_prop, c"uAlbedoTex", 0, tex_id);
                (*self.mat_prop.maps).texture.id = tex_id;
                draw_model_meshes(&asset.model, self.mat_prop, ins.xform);
            }
            (*self.mat_prop.maps).texture.id = white_tex;
            rl::rlDrawRenderBatchActive();
        }
    }

    pub fn end_scene_pass(&self) {
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlEnableBackfaceCulling();
            rl::EndMode3D();
            rl::EndTextureMode();
        }
    }

    /// PASS 4: Composite `rt_scene` onto the main window with delicate G-Buffer ink outline + gouache grading.
    pub fn present_post_pass(&mut self, dpi_scale: f32) {
        let white_tex = self.white_tex;
        unsafe {
            rl::rlDisableDepthTest();
            rl::rlDisableBackfaceCulling();
            rl::rlDisableColorBlend();
            rl::rlEnableShader(self.sh_post.id);
            set_vec4(
                self.sh_post,
                c"uScreenSize",
                [self.rt_w as f32, self.rt_h as f32, dpi_scale, 0.0],
            );
            bind_tex_slot(self.sh_post, c"uSceneColor", 0, self.rt_scene.texture.id);
            bind_tex_slot(self.sh_post, c"uNormalDepth", 1, self.rt_gbuf.texture.id);
            (*self.mat_post.maps).texture.id = self.rt_scene.texture.id;
            rl::DrawMesh(self.quad, self.mat_post, Matrix::identity());
            (*self.mat_post.maps).texture.id = white_tex;
            rl::rlDrawRenderBatchActive();
            rl::rlEnableColorBlend();
            rl::rlEnableDepthTest();
        }
    }
}

impl Drop for GouachePipeline {
    fn drop(&mut self) {
        unsafe {
            (*self.mat_prop.maps).texture.id = self.white_tex;
            (*self.mat_post.maps).texture.id = self.white_tex;
            rl::UnloadMaterial(self.mat_shadow);
            rl::UnloadMaterial(self.mat_gbuf);
            rl::UnloadMaterial(self.mat_prop);
            rl::UnloadMaterial(self.mat_post);
            rl::UnloadRenderTexture(self.rt_shadow);
            rl::UnloadRenderTexture(self.rt_gbuf);
            rl::UnloadRenderTexture(self.rt_scene);
            rl::UnloadMesh(self.quad);
        }
        if let Some(props) = self.props.take() {
            for p in props {
                unload_loaded_prop(p);
            }
        }
    }
}

fn load_screen_rt(w: i32, h: i32) -> rl::RenderTexture2D {
    unsafe {
        let rt = rl::LoadRenderTexture(w, h);
        rl::SetTextureFilter(rt.texture, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
        rl::SetTextureWrap(rt.texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
        rt
    }
}

fn draw_model_meshes(model: &rl::Model, mat: rl::Material, transform: Matrix) {
    unsafe {
        for i in 0..model.meshCount as usize {
            rl::DrawMesh(*model.meshes.add(i), mat, transform);
        }
    }
}

/// Builds an orthographic directional shadow matrix snapped to shadow-map texels to eliminate shimmer.
fn build_snapped_light_vp(target: V, sun: V) -> Matrix {
    unsafe {
        let up = V::new(0.0, 1.0, 0.0);
        let right = up.cross(sun).normalize();
        let cam_up = sun.cross(right).normalize();
        let texel_world = (2.0 * SHADOW_EXTENT) / SHADOW_SIZE as f32;
        let sx = (target.dot(right) / texel_world).floor() * texel_world;
        let sy = (target.dot(cam_up) / texel_world).floor() * texel_world;
        let sz = target.dot(sun);
        let snapped = right * sx + cam_up * sy + sun * sz;

        let pos = snapped + sun * SHADOW_DIST;
        let view = rl::MatrixLookAt(pos, snapped, up);
        let proj = rl::MatrixOrtho(
            -SHADOW_EXTENT as f64,
            SHADOW_EXTENT as f64,
            -SHADOW_EXTENT as f64,
            SHADOW_EXTENT as f64,
            SHADOW_NEAR as f64,
            SHADOW_FAR as f64,
        );
        rl::MatrixMultiply(view, proj)
    }
}
