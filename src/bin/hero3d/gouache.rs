//! Studio Matte Gouache Storybook rendering pipeline + registry of all Chapter 1 Tripo GLBs
//! for real-time playable `hero3d` (OpenGL 3.3 / GLES 3.0 compatible).
//!
//! Pipeline per frame:
//!   1. Moving texel-snapped 2048x2048 directional shadow map (`rt_shadow`)
//!   2. G-Buffer pass (`rt_gbuf`: world normal + linearized depth) for delicate micro-silhouette
//!   3. Opaque + transparent world color pass (`rt_scene`: terrain, grass, Tripo GLBs, hero, story, water)
//!   4. Fullscreen Matte Gouache post-process (warm-slate micro-outline + storybook vignette + gentle ACES)
use super::{
    assets,
    chapter::{self, Chapter},
    boulder::{lever_heading, BOULDER_FLAT, BOULDER_RADIUS},
    critters, flat,
    garden::Garden,
    glb,
    gpu::{flush, forget_depth, Frustum, Material, Mesh, Triangles},
    jobs, pool,
    pose::Posed,
    quality,
    scene::{rough_terrain, terrain, LANTERN_COUNT},
    scenery,
    sim::{Hero, SCALE},
    story::Story,
    view::{drawn_back, set_clip_planes},
    works,
    world_spec::{world_spec, HIGHEST_GROUND, MOUNTAIN_AXIS},
    wpe::{ch1_layout, PropKind, PropPlacement, CH1_PROP_COUNT, PROP_COUNT, PROP_PHYSICS},
};
use raylib_sys::{self as rl, Camera3D, Matrix, Vector3 as V};
use std::ffi::CStr;

pub const SHADOW_SIZE: i32 = 2048;
/// The same for one chunk of ground in the light tier.
const CHUNK_SHADOW_SIZE: i32 = 1024;
const SHADOW_EXTENT: f32 = 18.0;
const SHADOW_DIST: f32 = 42.0;
const SHADOW_NEAR: f32 = 1.0;
const SHADOW_FAR: f32 = 110.0;

pub const SUN_DIR_RAW: [f32; 3] = [-0.56, 0.74, -0.37];

pub fn sun_dir() -> V {
    V::new(SUN_DIR_RAW[0], SUN_DIR_RAW[1], SUN_DIR_RAW[2]).normalize()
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

/// The see-through opening before Hero, shared by every world shader.
const VEIL: &str = include_str!("veil.glsl");
/// What the water spirits are made of, in both tiers.
const LIVING_WATER: &str = include_str!("living_water.glsl");

const GBUF_VS: &str = r#"
in vec3 vertexPosition;
in vec3 vertexNormal;
in vec4 vertexColor;
uniform mat4 mvp;
uniform mat4 matModel;
uniform vec4 uCamPos;
out vec3 vWorldPos;
out vec3 vNormal;
out float vLinDepth;
out float vFoot;
void main() {
    vec4 wp = matModel * vec4(vertexPosition, 1.0);
    vWorldPos = wp.xyz;
    vec3 n = mat3(matModel) * vertexNormal;
    vNormal = (dot(n, n) > 0.0001) ? normalize(n) : vec3(0.0, 1.0, 0.0);
    vec4 cp = mvp * vec4(vertexPosition, 1.0);
    vLinDepth = clamp((cp.w - uCamPos.w - 1.5) / 50.0, 0.0, 1.0);
    vFoot = vertexPosition.y - (1.0 - vertexColor.a) * 16.0; // as in `grove.vert`
    gl_Position = cp;
}
"#;

const GBUF_FS: &str = r#"
in vec3 vWorldPos;
in vec3 vNormal;
in float vLinDepth;
in float vFoot;
uniform vec4 uCamPos; // w = how much farther than usual the camera stands
out vec4 finalColor;
void main() {
    float foot = (uVeilPass.z > -999.0) ? uVeilPass.z : vFoot;
    if (veilCuts(veilAt(vWorldPos, foot, uCamPos.xyz).x)) {
        discard; // the ink outlines what lies behind the veil, not the veil
    }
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
uniform vec4 uSunDir;
uniform vec4 uBaseCol;
uniform vec4 uParams;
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
    if (uParams.x > 2.5) {
        // Light falls right through living water: it lies in the shade of others only, never in its own.
        vLocalPos = wp.xyz - matModel[3].xyz;
        wp.xyz += uSunDir.xyz * uBaseCol.a * 2.0;
    }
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

uniform sampler2D texture0;   // slot 0: Per-asset Cycles Gouache Bake (RGB=delighted albedo, A=Cycles AO)
uniform WHOLE sampler2D uShadow; // slot 1: 2048x2048 Directional Shadow Map

uniform vec4 uCamPos;         // xyz = cam pos, w = time
uniform vec4 uSunDir;         // xyz = normalized toward sun
uniform vec4 uLantern0;       // xyz = nearest lit lantern hearth pos, w = glow (0..1)
uniform vec4 uLantern1;       // xyz = 2nd nearest lit lantern hearth pos, w = glow (0..1)
uniform vec4 uBaseCol;        // rgb = material tint, a = extra moss amount (0..1); of living water the size
uniform vec4 uMossCol;        // rgb = extra moss tint
uniform vec4 uParams;         // x = matClass (0=stone, 1=wood, 2=foliage/flora, 3=living water), y = hasGouacheTex, z = viewCenterX, w = viewCenterZ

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
    vec3 veil = veilAt(vWorldPos, uVeilPass.z, uCamPos.xyz);
    // The GPU picks a texture's mip level from 2x2 pixel blocks. A block that has lost a pixel picks a wrong,
    // nearly black one, so pixels on the rim of the opening stay until every texture has been read.
    float rim = 2.0 * fwidth(veil.x);
    bool cut = veilCuts(veil.x);
    if (cut && (veilDepthOnly() || abs(veil.x - 0.004) >= rim)) {
        discard;
    }
    if (veilDepthOnly() || (veilPaints() && veil.y > 0.995)) {
        finalColor = veilPaint(vec3(0.0), veil); // nothing or pure mist to paint
        return;
    }
    int matClass = int(uParams.x + 0.5);
    bool hasGouache = uParams.y > 0.5;
    vec3 N = normalize(vWorldNorm);
    vec3 L = normalize(uSunDir.xyz);

    vec3 albedo = uBaseCol.rgb;
    float ao = 1.0;
    float mossAmt = uBaseCol.a;

    float through = 0.0; // how much of what lies behind it can be seen
    if (hasGouache) {
        vec4 gTex = texture(texture0, vUv);
        albedo = gTex.rgb * uBaseCol.rgb;
        if (matClass == 3) {
            ao = mix(0.80, 1.0, gTex.a);
            through = gTex.b;
        } else if (matClass == 0) {
            float instVar = vnoise(vWorldPos.xz * 0.65 + vec2(vWorldPos.y * 0.4));
            albedo *= mix(0.95, 1.05, instVar);
            float bakedAO = mix(0.66, 1.0, gTex.a);
            float baseAO = mix(0.86, 1.0, smoothstep(0.0, 0.20, vLocalPos.y));
            ao = bakedAO * baseAO;
            if (mossAmt > 0.35) {
                float mn = fbm(vWorldPos.xz * 1.65 + vec2(3.1, -1.9));
                float extraMoss = smoothstep(0.72, 0.88, N.y) * smoothstep(0.76 - mossAmt * 0.42, 0.82 - mossAmt * 0.36, mn);
                vec3 mCol = mix(uMossCol.rgb * 0.78, uMossCol.rgb * 1.14, instVar);
                albedo = mix(albedo, mCol, extraMoss * 0.88);
            }
        } else if (matClass == 1) {
            ao = mix(0.64, 1.0, gTex.a);
        } else {
            // Foliage / canopy / flora / mushroom: Zelda BotW Normal Transfer + bright velvety matte AO
            N = normalize(mix(N, vec3(0.0, 1.0, 0.0), 0.58));
            ao = mix(0.84, 1.04, gTex.a);
        }
    } else {
        float drift = vnoise(vWorldPos.xz * 0.8);
        albedo *= mix(0.92, 1.08, drift);
        ao = mix(0.78, 1.0, smoothstep(0.0, 0.28, vLocalPos.y));
    }

    float shadow = sampleShadow(N, L);
    float ndl = dot(N, L);

    // Scheme D: Warm local hearth bounce glow + inner firebox radiance on the 2 closest ignited Stone Lanterns
    vec3 lanternGlow = vec3(0.0);
    float lFlicker = 0.93 + 0.07 * sin(uCamPos.w * 5.2 + vWorldPos.x * 1.1);
    if (uLantern0.w > 0.01) {
        float d0 = length(vWorldPos - uLantern0.xyz);
        float g0 = exp(-d0 * 0.90) * smoothstep(4.2, 0.1, d0) * uLantern0.w;
        float firebox0 = exp(-d0 * 5.8) * smoothstep(0.46, 0.06, d0) * uLantern0.w;
        lanternGlow += vec3(1.00, 0.62, 0.18) * (g0 * 0.56 * lFlicker)
                     + vec3(1.55, 0.84, 0.20) * (firebox0 * lFlicker);
    }
    if (uLantern1.w > 0.01) {
        float d1 = length(vWorldPos - uLantern1.xyz);
        float g1 = exp(-d1 * 0.90) * smoothstep(4.2, 0.1, d1) * uLantern1.w;
        float firebox1 = exp(-d1 * 5.8) * smoothstep(0.46, 0.06, d1) * uLantern1.w;
        lanternGlow += vec3(1.00, 0.62, 0.18) * (g1 * 0.50 * lFlicker)
                     + vec3(1.55, 0.84, 0.20) * (firebox1 * lFlicker);
    }

    // Style 01: Target Gouache Storybook (ZERO specular reflection on solid environment!)
    float lit = (matClass == 2)
        ? smoothstep(-0.26, 0.36, ndl) * mix(0.55, 1.0, shadow)
        : smoothstep(-0.14, 0.30, ndl) * shadow;
    float topSun = smoothstep(0.48, 0.84, ndl) * shadow;
    vec3 light = mix(vec3(0.42, 0.58, 0.72), vec3(1.02, 0.99, 0.91), lit);
    light = mix(light, vec3(1.12, 1.08, 0.95), topSun * 0.28);
    if (matClass == 3) {
        vec4 water = livingWater(N, L, normalize(uCamPos.xyz - vWorldPos), vLocalPos, uBaseCol.a, shadow, uCamPos.w);
        light = mix(vec3(0.95), water.rgb, smoothstep(0.30, 0.75, albedo.b)); // eyes of ink are matt
        through *= water.a;
    }
    vec3 color = albedo * light * ao + albedo * lanternGlow;

    // Wide alpine horizon mist matching `grove.frag` (keeps +116m snow summit visible!)
    float distFromTarget = length(vWorldPos.xz - uParams.zw);
    float haze = smoothstep(58.0, 230.0, distFromTarget) * 0.40;
    vec3 mistCol = mix(vec3(0.70, 0.87, 0.86), vec3(0.80, 0.90, 0.96), smoothstep(45.0, 100.0, vWorldPos.y));
    color = mix(color, mistCol, haze);
    if (cut) {
        discard;
    }
    finalColor = veilPaint(color, veil);
    finalColor.a *= 1.0 - through;
}
"#;

/// The light tier lights props per vertex and paints them with one look at their texture.
const PROP_LITE_VS: &str = r#"
in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
uniform mat4 matModel;
uniform vec4 uBaseCol; // rgb = tint, a = size of living water
uniform vec4 uParams;  // x = 0 stone, 1 wood, 2 leaves, 3 living water; y = 2: some triangles are broad
#ifndef CUT
uniform vec4 camPos;
#endif
out vec2 at;
out vec3 color;
out vec3 glow;
out vec3 nook;         // light in the deepest nook, how much more there is outside, how much shows through

float hearth(vec3 at, vec4 lantern) {
    float away = distance(at, lantern.xyz);
    return exp(-away * 5.8) * smoothstep(0.46, 0.06, away) * lantern.w;
}

void main() {
    vec3 world = (matModel * vec4(vertexPosition, 1.0)).xyz;
    at = vertexTexCoord;
    vec3 n = normalize(mat3(matModel) * vertexNormal);
    vec3 light;
    if (uParams.x > 2.5) {
        vec4 water = livingWater(n, SUN_DIR, normalize(camPos.xyz - world), world - matModel[3].xyz, uBaseCol.a, 1.0, player.w);
        light = water.rgb;
        nook = vec3(0.80, 0.20, water.a);
    } else if (uParams.x > 1.5) {
        n = normalize(mix(n, vec3(0.0, 1.0, 0.0), 0.58));
        light = daylight(dot(n, SUN_DIR) + 0.06);
        nook = vec3(0.84, 0.20, 0.0);
    } else {
        light = daylight(dot(n, SUN_DIR));
        nook = (uParams.x > 0.5) ? vec3(0.64, 0.36, 0.0) : vec3(0.66, 0.34, 0.0) * mix(0.86, 1.0, smoothstep(0.0, 0.20, vertexPosition.y));
    }
    vec3 gain = 1.0 + lanternAt(world, uLantern0) + lanternAt(world, uLantern1);
    gain += vec3(1.55, 0.84, 0.20) * (hearth(world, uLantern0) + hearth(world, uLantern1));
    glow = vec3(0.0);
    haze(world, gain, glow);
    color = uBaseCol.rgb * light * gain;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
#ifdef CUT
    cut(world, uVeilPass.z, uParams.y < 1.5);
#endif
}
"#;

pub const PROP_LITE_FS: &str = r#"
in vec2 at;
in HALF vec3 color;
in HALF vec3 glow;
in HALF vec3 nook;
uniform sampler2D texture0; // rgb = paint, a = how open the spot is
out HALF vec4 finalColor;
void main() {
    HALF vec4 paint = texture(texture0, at);
    finalColor = vec4(paint.rgb * color * (nook.x + nook.y * paint.a) + glow, 1.0 - nook.z * paint.b);
#ifdef CUT
    finalColor.rgb = mix(finalColor.rgb, MIST, opening());
#endif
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

/// The last touch in both tiers: it lifts the middle tones without burning out snow and clouds, and makes the colours
/// purer. Small screens show them darker and duller than they are painted.
const VIVID: &str = r#"
HALF vec3 vivid(HALF vec3 c) {
    c *= 1.39 - 0.40 * c;
    return mix(vec3(dot(c, vec3(0.30, 0.59, 0.11))), c, 1.15);
}
"#;

const POST_FS: &str = r#"
in vec2 vUv;
uniform sampler2D uSceneColor;
uniform sampler2D uNormalDepth;
uniform vec4 uScreenSize; // xy = framebuffer px, z = dpiScale, w = 1 in a cave
out vec4 finalColor;

void main() {
    vec2 texel = 1.0 / uScreenSize.xy;
    vec4 scene = texture(uSceneColor, vUv);
    vec3 col = scene.rgb;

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
    line *= scene.a; // outlines fade behind the veil: it leaves only what it lets through
    // In the gloom of a cave (w) a line is never brighter than what it runs over.
    vec3 ink = vec3(0.22, 0.26, 0.28);
    col = mix(col, mix(ink, min(ink, col * 0.6), uScreenSize.w), line);

    // Gentle storybook vignette
    vec2 centered = (vUv - 0.5) * vec2(1.0, 0.85);
    col *= 1.0 - 0.08 * smoothstep(0.50, 0.98, length(centered));
    finalColor = vec4(vivid(col), 1.0);
}
"#;

/// Shows the light tier's picture, which may be smaller than the screen.
pub const POST_LITE_FS: &str = r#"
in vec2 vUv;
uniform sampler2D uSceneColor;
out HALF vec4 finalColor;
void main() {
    finalColor = vec4(vivid(texture(uSceneColor, vUv).rgb), 1.0);
}
"#;

/// Frosted-glass blur composite used behind the in-game pause menu on both desktop and handheld/web tiers.
const FROST_FS: &str = r#"
in vec2 vUv;
uniform sampler2D uSceneColor;
uniform vec4 uScreenSize; // xy = framebuffer px, z = dpiScale, w = blur (0..1)
out vec4 finalColor;

void main() {
    float blur = clamp(uScreenSize.w, 0.0, 1.0);
    vec2 texel = 1.0 / max(uScreenSize.xy, vec2(1.0));
    float rad = 24.0 * max(1.0, uScreenSize.z) * blur;

    // Interleaved gradient noise rotates the Vogel disk per pixel, turning fixed taps into silky frosted glass.
    float ign = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    float phase = ign * 6.2831853;

    vec3 acc = texture(uSceneColor, vUv).rgb * 1.15;
    float wSum = 1.15;
    const int TAPS = 32;
    const float GOLDEN = 2.39996323;
    for (int i = 0; i < TAPS; i++) {
        float fi = (float(i) + 0.5) / float(TAPS);
        float r = sqrt(fi);
        float ang = float(i) * GOLDEN + phase;
        vec2 off = vec2(cos(ang), sin(ang)) * (r * rad) * texel;
        vec2 uv = clamp(vUv + off, vec2(0.002), vec2(0.998));
        float w = exp(-2.4 * fi);
        acc += texture(uSceneColor, uv).rgb * w;
        wSum += w;
    }

    vec3 col = vivid(acc / wSum);
    // Gentle cool frosted-glass desaturation + translucent dark-mist glaze so white menu typography pops cleanly.
    float luma = dot(col, vec3(0.299, 0.587, 0.114));
    col = mix(col, vec3(luma), 0.24 * blur);
    col = mix(col, vec3(0.11, 0.16, 0.21), 0.30 * blur);

    // Subtle frosted-glass micro-grain, soft central contrast cushion & serene vignette.
    float grain = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453);
    col += (grain - 0.5) * 0.024 * blur;
    vec2 centered = (vUv - 0.5) * vec2(1.0, 0.85);
    float centerCushion = exp(-dot(centered * vec2(3.1, 3.6), centered * vec2(3.1, 3.6)));
    col *= 1.0 - 0.16 * centerCushion * blur;
    col *= 1.0 - (0.08 + 0.14 * blur) * smoothstep(0.42, 1.02, length(centered));

    finalColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;

// PropKind & PROP_COUNT are owned by `wpe.rs` so physics, grounding, anti-clipping, and rendering share one registry.

struct PropAssetSpec {
    glb: &'static str,
    rgba: &'static str,
    mat_class: f32, // 0.0 = stone/earth, 1.0 = wood, 2.0 = foliage/flora/canopy, 3.0 = living water
    casts_shadow: bool,
    writes_gbuf: bool,
}

const PROP_SPECS: [PropAssetSpec; PROP_COUNT] = [
    PropAssetSpec { glb: "01_dolmen_stone_arch.glb", rgba: "01_dolmen_stone_arch_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "02_stone_lantern_cairn.glb", rgba: "02_stone_lantern_cairn_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "03_stone_lantern_shrine.glb", rgba: "03_stone_lantern_shrine_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "04_hollow_log_trough.glb", rgba: "04_hollow_log_trough_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "05_vine_wooden_raft.glb", rgba: "05_vine_wooden_raft_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "06_gnarled_cliff_tree.glb", rgba: "06_gnarled_cliff_tree_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "07_mossy_boulder_hero.glb", rgba: "07_mossy_boulder_hero_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "08_dew_stone_basin.glb", rgba: "08_dew_stone_basin_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "09_standing_monolith.glb", rgba: "09_standing_monolith_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "10_flagstone_slab.glb", rgba: "10_flagstone_slab_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "11_river_pebble_cluster.glb", rgba: "11_river_pebble_cluster_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "12_rolling_counterweight_stone.glb", rgba: "12_rolling_counterweight_stone_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "13_cracked_weather_slab.glb", rgba: "13_cracked_weather_slab_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "14_stone_chime_pillar.glb", rgba: "14_stone_chime_pillar_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "15_grotto_alcove_arch.glb", rgba: "15_grotto_alcove_arch_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "16_meadow_grass_tuft.glb", rgba: "16_meadow_grass_tuft_rgba.png", mat_class: 2.0, casts_shadow: false, writes_gbuf: false },
    PropAssetSpec { glb: "17_wildflower_cluster.glb", rgba: "17_wildflower_cluster_rgba.png", mat_class: 2.0, casts_shadow: false, writes_gbuf: false },
    PropAssetSpec { glb: "18_fern_understory_bush.glb", rgba: "18_fern_understory_bush_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: false },
    PropAssetSpec { glb: "19_lily_pad_duckweed.glb", rgba: "19_lily_pad_duckweed_rgba.png", mat_class: 2.0, casts_shadow: false, writes_gbuf: false },
    PropAssetSpec { glb: "20_bounce_mushroom_cluster.glb", rgba: "20_bounce_mushroom_cluster_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "21_moss_cushion_vines.glb", rgba: "21_moss_cushion_vines_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "22_meadow_soil_path_tile.glb", rgba: "22_meadow_soil_path_tile_rgba.png", mat_class: 2.0, casts_shadow: false, writes_gbuf: false },
    PropAssetSpec { glb: "23_earth_cliff_bank_module.glb", rgba: "23_earth_cliff_bank_module_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "24_wet_fissure_seepage_rock.glb", rgba: "24_wet_fissure_seepage_rock_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "25_ancient_canopy_tree.glb", rgba: "25_ancient_canopy_tree_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: false },
    PropAssetSpec { glb: "26_seesaw_log_wedge.glb", rgba: "26_seesaw_log_wedge_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "27_wooden_waterwheel_mill.glb", rgba: "27_wooden_waterwheel_mill_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "28_resonant_stone_key.glb", rgba: "28_resonant_stone_key_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "29_water_spirit_mother.glb", rgba: "29_water_spirit_mother_rgba.png", mat_class: 3.0, casts_shadow: true, writes_gbuf: false },
    PropAssetSpec { glb: "29_water_spirit_mother_skirt.glb", rgba: "29_water_spirit_mother_skirt_rgba.png", mat_class: 3.0, casts_shadow: true, writes_gbuf: false },
    PropAssetSpec { glb: "29_water_spirit_mother_ring.glb", rgba: "29_water_spirit_mother_ring_rgba.png", mat_class: 3.0, casts_shadow: true, writes_gbuf: false },
    PropAssetSpec { glb: "30_water_sprite_baby.glb", rgba: "30_water_sprite_baby_rgba.png", mat_class: 3.0, casts_shadow: true, writes_gbuf: false },
    PropAssetSpec { glb: "39_sanctuary_socket_curb.glb", rgba: "39_sanctuary_socket_curb_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "57_crown_pedestal.glb", rgba: "57_crown_pedestal_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "57_crown_pedestal_blossom.glb", rgba: "57_crown_pedestal_blossom_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "58_golden_sprite_crown.glb", rgba: "58_golden_sprite_crown_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "31_mossy_shell_beetle.glb", rgba: "31_mossy_shell_beetle_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "31_mossy_shell_beetle_head.glb", rgba: "31_mossy_shell_beetle_head_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "31_mossy_shell_beetle_legs_a.glb", rgba: "31_mossy_shell_beetle_legs_a_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "31_mossy_shell_beetle_legs_b.glb", rgba: "31_mossy_shell_beetle_legs_b_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "32_airy_spore_bouncer.glb", rgba: "32_airy_spore_bouncer_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "33_floaty_burr_bud.glb", rgba: "33_floaty_burr_bud_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "33_floaty_burr_bud_petal.glb", rgba: "33_floaty_burr_bud_petal_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "33_floaty_burr_bud_sepals.glb", rgba: "33_floaty_burr_bud_sepals_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "33_floaty_burr_bud_pollen.glb", rgba: "33_floaty_burr_bud_pollen_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "34_frost_bounce_mushroom.glb", rgba: "34_frost_bounce_mushroom_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "35_alpine_snow_pine.glb", rgba: "35_alpine_snow_pine_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "36_bramble_vine_barrier.glb", rgba: "36_bramble_vine_barrier_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "37_cracked_stone_cage.glb", rgba: "37_cracked_stone_cage_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "38_full_snow_summit_pine.glb", rgba: "38_full_snow_summit_pine_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "40_dry_stone_stair_flight.glb", rgba: "40_dry_stone_stair_flight_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "41_evergreen_alpine_pine.glb", rgba: "41_evergreen_alpine_pine_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "42_layered_cliff_buttress.glb", rgba: "42_layered_cliff_buttress_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "43_shortcut_mossy_log.glb", rgba: "43_shortcut_mossy_log_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "44_saddle_timber_bridge.glb", rgba: "44_saddle_timber_bridge_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "45_fragile_moss_pillar.glb", rgba: "45_fragile_moss_pillar_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "46_snowy_summit_stone_wall.glb", rgba: "46_snowy_summit_stone_wall_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "47_ice_slalom_pine_gate.glb", rgba: "47_ice_slalom_pine_gate_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "47_ice_slalom_pine_gate_icicles.glb", rgba: "47_ice_slalom_pine_gate_icicles_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "48_woven_root_skybridge.glb", rgba: "48_woven_root_skybridge_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "49_mossy_timber_dock.glb", rgba: "49_mossy_timber_dock_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "50_creek_cattail_reeds.glb", rgba: "50_creek_cattail_reeds_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "51_stone_sluice_gate.glb", rgba: "51_stone_sluice_gate_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "51_stone_sluice_gate_disc.glb", rgba: "51_stone_sluice_gate_disc_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "52_dewdrop_ring_blossom.glb", rgba: "52_dewdrop_ring_blossom_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "52_dewdrop_ring_blossom_drops.glb", rgba: "52_dewdrop_ring_blossom_drops_rgba.png", mat_class: 3.0, casts_shadow: true, writes_gbuf: false },
    PropAssetSpec { glb: "53_silvergrass_plume_clump.glb", rgba: "53_silvergrass_plume_clump_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "54_ruin_curved_wall_segment.glb", rgba: "54_ruin_curved_wall_segment_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "55_dense_hedge_shrub_border.glb", rgba: "55_dense_hedge_shrub_border_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "56_pentatonic_chime_pad.glb", rgba: "56_pentatonic_chime_pad_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "59_hollow_root_citadel.glb", rgba: "59_hollow_root_citadel_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "60_waterwheel_twig_jam.glb", rgba: "60_waterwheel_twig_jam_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "61_ice_start_crystal.glb", rgba: "61_ice_start_crystal_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "62_chime_capstone.glb", rgba: "62_chime_capstone_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "63_trailside_stump.glb", rgba: "63_trailside_stump_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "65_snowdrift_boulder.glb", rgba: "65_snowdrift_boulder_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "27_wooden_waterwheel_mill_forks.glb", rgba: "27_wooden_waterwheel_mill_forks_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "66_spiky_pinecone_roller.glb", rgba: "66_spiky_pinecone_roller_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "67_wind_puff_moss_toad.glb", rgba: "67_wind_puff_moss_toad_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "68_wind_spirit_mother.glb", rgba: "68_wind_spirit_mother_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "69_wind_sprite_baby.glb", rgba: "69_wind_sprite_baby_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "71_altar_bamboo_bell_curb.glb", rgba: "71_altar_bamboo_bell_curb_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "71_altar_bell.glb", rgba: "71_altar_bell_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "73_giant_bamboo_boss_turtle.glb", rgba: "73_giant_bamboo_boss_turtle_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "75_ceiling_dew_jellyfish.glb", rgba: "75_ceiling_dew_jellyfish_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "76_stalactite_matriarch_jellyfish.glb", rgba: "76_stalactite_matriarch_jellyfish_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "78_torrent_snap_shrimp.glb", rgba: "78_torrent_snap_shrimp_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "79_south_wide_cavern_arch.glb", rgba: "79_south_wide_cavern_arch_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "80_skylight_cavern_arch.glb", rgba: "80_skylight_cavern_arch_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "81_corner_cavern_arch.glb", rgba: "81_corner_cavern_arch_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "82_slatted_bamboo_viaduct.glb", rgba: "82_slatted_bamboo_viaduct_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "83_wind_carved_overpass_arch.glb", rgba: "83_wind_carved_overpass_arch_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "84_horizontal_dew_leaf.glb", rgba: "84_horizontal_dew_leaf_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "85_arched_dew_leaf.glb", rgba: "85_arched_dew_leaf_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "86_water_scoop_leaf.glb", rgba: "86_water_scoop_leaf_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "87_vine_stone_ceiling_latch.glb", rgba: "87_vine_stone_ceiling_latch_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "88_stalactite_chime_trio.glb", rgba: "88_stalactite_chime_trio_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "89_brittle_bamboo_bundle.glb", rgba: "89_brittle_bamboo_bundle_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "90_water_diverter_turntable.glb", rgba: "90_water_diverter_turntable_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "91_two_stage_water_lock.glb", rgba: "91_two_stage_water_lock_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "92_hydraulic_pillar_platform.glb", rgba: "92_hydraulic_pillar_platform_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "93_wedge_timber_drawbridge.glb", rgba: "93_wedge_timber_drawbridge_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "94_hollow_bamboo_flume.glb", rgba: "94_hollow_bamboo_flume_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "96_curled_giant_fern_bridge.glb", rgba: "96_curled_giant_fern_bridge_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "97_elastic_moss_pad.glb", rgba: "97_elastic_moss_pad_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "99_eccentric_banana_sail.glb", rgba: "99_eccentric_banana_sail_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "100_shale_wind_sluice_gate.glb", rgba: "100_shale_wind_sluice_gate_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "101_bamboo_stone_wind_chimes.glb", rgba: "101_bamboo_stone_wind_chimes_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "101_hanging_chime.glb", rgba: "101_hanging_chime_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "102_wind_rotor_wicker_basket.glb", rgba: "102_wind_rotor_wicker_basket_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "103_stone_counterweight_scale.glb", rgba: "103_stone_counterweight_scale_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "104_bamboo_spring_ramp.glb", rgba: "104_bamboo_spring_ramp_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "105_golden_bellflower_clump.glb", rgba: "105_golden_bellflower_clump_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "106_dewdrop_blossom_bud.glb", rgba: "106_dewdrop_blossom_bud_rgba.png", mat_class: 2.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "107_stacked_cairn_marker.glb", rgba: "107_stacked_cairn_marker_rgba.png", mat_class: 0.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "108_emerald_bamboo_clump.glb", rgba: "108_emerald_bamboo_clump_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
    PropAssetSpec { glb: "77_dandelion_rotor_bug.glb", rgba: "77_dandelion_rotor_bug_rgba.png", mat_class: 1.0, casts_shadow: true, writes_gbuf: true },
];

/// One piece of a model that moves as a whole. Most models have only one.
struct Piece {
    mesh: Mesh,
    /// Middle and radius of the ball around it.
    ball: (V, f32),
}

struct LoadedProp {
    /// At the place of their numbers.
    pieces: Vec<Option<Piece>>,
    rgba_tex: Option<rl::Texture2D>,
    /// The same with its eyes shut.
    shut_tex: Option<rl::Texture2D>,
    mat_class: f32,
    casts_shadow: bool,
    writes_gbuf: bool,
    /// Some of its triangles are not much smaller than the opening before Hero.
    broad: bool,
}

/// Longest side, in metres, of triangles that count as small against the opening.
const SMALL_SIDE: f32 = 0.6;

impl LoadedProp {
    /// Made of living water, which lets shine through what lies behind it.
    fn is_water(&self) -> bool {
        self.mat_class > 2.5
    }
}

pub struct PropInstance {
    kind: PropKind,
    pos: V,
    xform: Matrix,
    tint: [f32; 3],
    moss: f32,
    cull_radius: f32,
    /// It may leave its place: its shadow must not be painted onto the ground for good.
    loose: bool,
    /// Its eyes are shut.
    shut: bool,
    /// Which piece of the model it is.
    piece: u8,
}

impl PropInstance {
    /// Whether `sight` holds any of it, made from `piece`.
    fn is_seen(&self, piece: &Piece, sight: &Frustum) -> bool {
        let (at, radius) = self.ball(piece);
        sight.holds_ball(at, radius)
    }

    /// Middle and radius of a ball around it.
    fn ball(&self, piece: &Piece) -> (V, f32) {
        let (m, (at, radius)) = (&self.xform, piece.ball);
        let (x, y, z) = (V::new(m.m0, m.m1, m.m2), V::new(m.m4, m.m5, m.m6), V::new(m.m8, m.m9, m.m10));
        let grown = x.length().max(y.length()).max(z.length());
        (x * at.x + y * at.y + z * at.z + V::new(m.m12, m.m13, m.m14), radius * grown)
    }
}

impl From<&PropPlacement> for PropInstance {
    fn from(p: &PropPlacement) -> Self {
        Self { kind: p.kind, pos: V::new(p.x, p.y, p.z), xform: p.matrix(), tint: p.tint, moss: p.moss, cull_radius: p.cull_radius, loose: false, shut: false, piece: 0 }
    }
}

impl From<Posed> for PropInstance {
    fn from(p: Posed) -> Self {
        Self { kind: p.kind, pos: p.frame.at, xform: p.matrix(), tint: p.tint, moss: 0.0, cull_radius: p.cull, loose: p.kind.moves(), shut: p.shut, piece: p.piece }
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

/// Two triangles over the whole picture.
fn build_screen_quad() -> Mesh {
    let mut quad = Triangles::default();
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        quad.vertex(V::new(x, y, 0.0), rl::Color::WHITE, [x * 0.5 + 0.5, y * 0.5 + 0.5]);
    }
    quad.upload()
}

/// Pixels of a baked prop texture, ready to upload.
struct BakedPixels {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
}

fn read_baked_pixels(name: &str) -> Option<BakedPixels> {
    let mut picture = assets::picture(name)?;
    let image = &mut picture.0;
    let mut baked = unsafe {
        rl::ImageFormat(image, rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32);
        let (w, h) = (image.width as usize, image.height as usize);
        BakedPixels { w, h, rgba: std::slice::from_raw_parts(image.data as *const u8, w * h * 4).to_vec() }
    };
    bleed_islands(&mut baked);
    Some(baked)
}

/// Spread the baked colours into the empty black space around the UV islands. Slivers of the mesh
/// that missed the bake and the small mip levels would otherwise show up black.
fn bleed_islands(tex: &mut BakedPixels) {
    /// Sum of the baked texels under a cell: r, g, b, a, count.
    type Cell = [u32; 5];
    let empty = |p: &[u8]| p == [0, 0, 0, 0];
    if !tex.rgba.chunks_exact(4).any(empty) {
        return; // the web package has them filled already
    }
    let (mut w, mut h) = (tex.w.div_ceil(2), tex.h.div_ceil(2));
    let mut level: Vec<Cell> = vec![[0; 5]; w * h];
    for (i, p) in tex.rgba.chunks_exact(4).enumerate().filter(|(_, p)| !empty(p)) {
        let cell = &mut level[(i / tex.w / 2) * w + i % tex.w / 2];
        for k in 0..4 {
            cell[k] += p[k] as u32;
        }
        cell[4] += 1;
    }
    let mut levels = vec![(w, level)];
    while w > 1 || h > 1 {
        let (fine_w, fine) = levels.last().unwrap();
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let mut coarse: Vec<Cell> = vec![[0; 5]; cw * ch];
        for (i, cell) in fine.iter().enumerate() {
            let into = &mut coarse[(i / fine_w / 2) * cw + i % fine_w / 2];
            for k in 0..5 {
                into[k] += cell[k];
            }
        }
        (w, h) = (cw, ch);
        levels.push((cw, coarse));
    }
    for (i, p) in tex.rgba.chunks_exact_mut(4).enumerate().filter(|(_, p)| empty(p)) {
        let (x, y) = (i % tex.w, i / tex.w);
        // The finest cell around this texel that holds any baked colour
        let near = levels.iter().enumerate().map(|(n, (lw, cells))| cells[(y >> (n + 1)) * lw + (x >> (n + 1))]);
        if let Some(c) = near.into_iter().find(|c| c[4] > 0) {
            for k in 0..4 {
                p[k] = (c[k] / c[4]) as u8;
            }
        }
    }
}

/// `None` unless every prop came along.
/// CPU-decoded Tripo prop ready for incremental GPU upload without stalling the render loop.
pub struct DecodedProp {
    idx: usize,
    pieces: Vec<Option<crate::gpu::Packed>>,
    broad: bool,
    baked: Option<BakedPixels>,
    shut: Option<BakedPixels>,
}

/// The valley needs no meshes or textures from the gorge, even on the loading thread.
/// The mother of the winds sleeps for most of the chapter: `tools/scene/shut_eyes.py` paints this from her own picture.
const SHUT_EYES: &str = "scene/props/68_wind_spirit_mother_asleep_rgba.png";

pub fn decode_tripo_assets() -> Option<Vec<DecodedProp>> {
    decode_props(PROP_PHYSICS[..CH1_PROP_COUNT].iter().map(|spec| spec.kind))
}

/// Keep the global indices even when a chapter needs only a few pieces from an earlier one.
pub fn decode_props(kinds: impl IntoIterator<Item = PropKind>) -> Option<Vec<DecodedProp>> {
    let mut indices: Vec<_> = kinds.into_iter().map(|kind| kind as usize).collect();
    indices.sort_unstable();
    indices.dedup();
    let read = jobs::all(indices.len(), |at| {
        let i = indices[at];
        let file = std::fs::read(assets::find(&format!("scene/props/{}", PROP_SPECS[i].glb))?).ok()?;
        let mut shapes = glb::pieces(&file)?;
        if PROP_SPECS[i].glb.starts_with("71_altar_bamboo") {
            shapes = shapes.into_iter().map(|shape| Some(shape?.moved(super::gorge_scene::bend_curb))).collect();
        }
        if let Some(count) = super::gorge_herd::slices(PROP_PHYSICS[i].kind) {
            // It bends: it is posed slice by slice.
            shapes = shapes[0].as_ref()?.sliced(-0.5, 0.5, count);
        }
        let broad = shapes.iter().flatten().any(|shape| shape.longest_side() > SMALL_SIDE);
        Some(DecodedProp {
            idx: i,
            pieces: shapes.into_iter().map(|shape| Some(shape?.pack())).collect(),
            broad,
            baked: read_baked_pixels(&format!("scene/props/{}", PROP_SPECS[i].rgba)),
            shut: (i == PropKind::WindMother as usize).then(|| read_baked_pixels(SHUT_EYES)).flatten(),
        })
    });
    read.into_iter().collect()
}

fn upload_decoded_prop(decoded: DecodedProp) -> LoadedProp {
    let spec = &PROP_SPECS[decoded.idx];
    let load = |packed: crate::gpu::Packed| {
        let mesh = packed.upload();
        let (low, high) = mesh.bounds;
        let (low, high) = (V::new(low[0], low[1], low[2]), V::new(high[0], high[1], high[2]));
        Piece { mesh, ball: ((low + high) * 0.5, (high - low).length() * 0.5) }
    };
    LoadedProp {
        pieces: decoded.pieces.into_iter().map(|packed| packed.map(load)).collect(),
        rgba_tex: decoded.baked.and_then(upload_baked_pixels),
        shut_tex: decoded.shut.and_then(upload_baked_pixels),
        mat_class: spec.mat_class,
        casts_shadow: spec.casts_shadow,
        writes_gbuf: spec.writes_gbuf,
        broad: decoded.broad,
    }
}

fn upload_baked_pixels(mut pixels: BakedPixels) -> Option<rl::Texture2D> {
    unsafe {
        let mut tex = rl::LoadTextureFromImage(rl::Image {
            data: pixels.rgba.as_mut_ptr().cast(),
            width: pixels.w as i32,
            height: pixels.h as i32,
            mipmaps: 1,
            format: rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
        });
        if tex.id == 0 {
            return None;
        }
        rl::GenTextureMipmaps(&mut tex);
        rl::SetTextureFilter(tex, rl::TextureFilter::TEXTURE_FILTER_TRILINEAR as i32);
        rl::SetTextureWrap(tex, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
        Some(tex)
    }
}

impl Drop for LoadedProp {
    fn drop(&mut self) {
        for tex in [self.rgba_tex, self.shut_tex].into_iter().flatten() {
            unsafe { rl::UnloadTexture(tex) };
        }
    }
}

fn build_ch1_instances() -> Vec<PropInstance> {
    ch1_layout()
        .placements
        .iter()
        // The Water Spirit Mother breathes and the crystal lights up: they are in `populate_dynamic_instances`.
        .filter(|p| !matches!(p.kind, PropKind::MotherBody | PropKind::IceCrystal))
        .map(PropInstance::from)
        .collect()
}

fn populate_dynamic_instances(out: &mut Vec<PropInstance>, _hero: &Hero, story: &Story) {
    out.clear();
    let enc = &story.encounters;
    // The Water Spirit Mother, all droplets with their crowns, and the blossoms on the pedestals
    out.extend(pool::parts(enc).map(PropInstance::from));
    // Beetles, spores, buds and mushrooms, and all that Hero sets going
    out.extend(critters::parts(enc).map(PropInstance::from));
    out.extend(works::parts(enc).map(PropInstance::from));

    let mut push = |kind: PropKind, pos: V, rot_rad: V, scale: V, tint: [f32; 3], cull: f32| {
        out.push(PropInstance {
            kind,
            pos,
            xform: build_transform(pos, rot_rad, scale),
            tint,
            moss: 0.0,
            cull_radius: cull,
            loose: kind.moves(),
            shut: false,
            piece: 0,
        });
    };

    // West Creek Ridable Ferry Vine Rafts (`05_vine_wooden_raft.glb`), aligned lengthwise along the stream!
    for (i, raft) in enc.rafts.iter().enumerate() {
        let yaw = if i == 0 { 1.32 } else { 1.32 + std::f32::consts::PI };
        push(
            PropKind::VineRaft,
            V::new(raft.x, crate::scene::CREEK_WATER_LEVEL - 0.14, raft.z),
            V::new(0.0, yaw, 0.0),
            V::new(1.25, 1.08, 1.25),
            [1.0, 1.0, 1.0],
            3.5,
        );
    }

    // West Gorge Seesaw Wedge (`26_seesaw_log_wedge.glb`): the lever log lies with one end under the downhill foot of the
    // boulder it holds.
    let (wx, wz) = world_spec().west_wedge_pos;
    let (fx, fz) = lever_heading();
    let foot = V::new(wx, terrain(wx, wz) - 0.10, wz);
    out.push(PropInstance {
        kind: PropKind::SeesawLog,
        pos: foot,
        xform: unsafe {
            let turn = rl::MatrixMultiply(rl::MatrixRotateZ(enc.west_wedge_tilt), rl::MatrixRotateY((-fz).atan2(fx)));
            let sized = rl::MatrixMultiply(rl::MatrixScale(1.15, 1.15, 1.15), turn);
            rl::MatrixMultiply(sized, rl::MatrixTranslate(foot.x, foot.y, foot.z))
        },
        tint: [1.0, 1.0, 1.0],
        moss: 0.0,
        cull_radius: 3.5,
        loose: true,
        shut: false,
        piece: 0,
    });

    // West Gorge Boulder (`12_rolling_counterweight_stone`): tumbles about its own centre along its heading
    let wb = &enc.west_boulder;
    let size = BOULDER_RADIUS * 2.0 / 0.96;
    let middle = -BOULDER_FLAT / size;
    let centre = V::new(wb.x, wb.y, wb.z);
    out.push(PropInstance {
        kind: PropKind::RollingBoulder,
        pos: centre,
        xform: unsafe {
            let turn = rl::MatrixMultiply(rl::MatrixRotateZ(-wb.roll), rl::MatrixRotateY((-wb.heading.1).atan2(wb.heading.0)));
            let sized = rl::MatrixMultiply(rl::MatrixTranslate(0.0, middle, 0.0), rl::MatrixScale(size, size, size));
            rl::MatrixMultiply(rl::MatrixMultiply(sized, turn), rl::MatrixTranslate(centre.x, centre.y, centre.z))
        },
        tint: [1.0, 1.0, 1.0],
        moss: 0.0,
        cull_radius: 3.2,
        loose: true,
        shut: false,
        piece: 0,
    });
}

const HERO_RADIUS: f32 = 0.81 * SCALE;

/// How far the foreground that hides Hero has turned translucent.
#[derive(Clone, Copy, Default)]
pub struct Veil {
    /// The opening around Hero, `0..1`.
    pub strength: f32,
    /// How far the ground and its grass open with it: only when it is the ground that hides him, `0..1`. A bank behind a
    /// wall that hides him stays whole, or the wall would show its cut edge.
    pub land: f32,
    /// Behind the east mountain it widens to the lane before and after Hero, `0..1`.
    pub wide: f32,
    /// Height of the ground Hero walks on; a hop does not move it.
    pub ground: f32,
    /// How far the camera has drawn back before the mountain (`view.rs`), `0..1`.
    pub back: f32,
}

/// The small opening of `veil.glsl` in metres around Hero's centre: half width, how far its middle lies above, half height.
const OPENING: [f32; 3] = [2.6, 0.55, 2.05];

impl Veil {
    /// The foot height of a mesh whose vertices carry their own.
    const OWN_FOOT: f32 = -1000.0;

    pub fn is_open(&self) -> bool {
        self.strength > 0.004
    }

    /// The same for the ground and its grass.
    pub fn of_land(self) -> Self {
        Self { strength: self.land, ..self }
    }

    /// Eases towards `target` by the share `step`, and closes half as fast as it opens.
    pub fn follow(&mut self, target: Self, step: f32) {
        for (now, target) in [(&mut self.strength, target.strength), (&mut self.land, target.land), (&mut self.wide, target.wide)] {
            *now += (target - *now) * if target < *now { 1.0 - (1.0 - step).sqrt() } else { step };
            if *now < 0.002 && target == 0.0 {
                *now = 0.0;
            }
        }
        if self.wide > 0.9 {
            // About a second for the whole way at the pace of `main.rs`, and only behind the mist.
            let most = -0.1 * (1.0 - step).max(1e-6).ln();
            self.back += (target.back - self.back).clamp(-most, most);
        }
        // From one mountain layer to the next it glides, across the map it jumps.
        let rise = target.ground - self.ground;
        self.ground += if rise.abs() < 6.0 { rise * step } else { rise };
    }

    /// The centre the opening is measured from.
    fn centre(hero: &Hero) -> V {
        V::new(hero.x, hero.floor() + hero.height + 0.36, hero.z)
    }

    /// The part of a `width` x `height` picture that holds the small opening of `veil.glsl`, as
    /// `[left, bottom, width, height]` counted from the lower left corner. Behind the mountain it is the whole picture.
    fn window(&self, hero: &Hero, cam: Camera3D, width: i32, height: i32) -> Option<[i32; 4]> {
        if self.wide > 0.0 {
            return None;
        }
        let centre = Self::centre(hero);
        let sight = (centre - cam.position).normalize();
        let right = sight.cross(V::new(0.0, 1.0, 0.0)).normalize();
        let up = right.cross(sight);
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let corner = centre + right * (x * OPENING[0]) + up * (OPENING[1] + y * OPENING[2]);
            let at = unsafe { rl::GetWorldToScreenEx(corner, cam, width, height) };
            for (i, v) in [at.x, height as f32 - at.y].into_iter().enumerate() {
                low[i] = low[i].min(v);
                high[i] = high[i].max(v);
            }
        }
        let [x, y] = low.map(|v| v.floor() as i32 - 2);
        let [right, top] = high.map(|v| v.ceil() as i32 + 2);
        Some([x, y, right - x, top - y])
    }

    /// Where the opening lies this frame, in a picture of `width` x `height`.
    pub fn opening(&self, hero: &Hero, cam: Camera3D, width: i32, height: i32) -> Opening {
        let centre = Self::centre(hero);
        let to_hero = centre - cam.position;
        let distance = to_hero.length();
        let sight = to_hero * (1.0 / distance);
        let right = sight.cross(V::new(0.0, 1.0, 0.0)).normalize();
        let at = unsafe { rl::GetWorldToScreenEx(centre, cam, width, height) };
        // Metres at Hero's distance that one pixel is wide
        let forward = (cam.target - cam.position).normalize();
        let pixel = 2.0 * (cam.fovy.to_radians() * 0.5).tan() * to_hero.dot(forward) / height as f32;
        Opening {
            open: self.is_open(),
            land: self.of_land().is_open(),
            wide: self.wide > 0.0,
            ground: self.ground,
            hero: centre,
            eye: cam.position,
            sight,
            right,
            up: right.cross(sight),
            distance,
            window: [pixel, pixel, -at.x * pixel, -(height as f32 - at.y) * pixel],
        }
    }

    /// What `veil.glsl` asks for: `pass` 1 is the solid scene, 2 the translucent veil over it, 3 the veil's depth alone.
    pub fn uniforms(&self, hero: &Hero, pass: f32) -> [(&'static CStr, [f32; 4]); 3] {
        let centre = Self::centre(hero);
        [
            (c"uVeilHero", [centre.x, centre.y, centre.z, self.strength]),
            (c"uVeilSlope", [self.wide, 0.0, 0.0, 0.0]),
            self.pass(hero, pass, Self::OWN_FOOT),
        ]
    }

    /// The same for one prop that stands at the height `foot`.
    fn pass(&self, hero: &Hero, pass: f32, foot: f32) -> (&'static CStr, [f32; 4]) {
        (c"uVeilPass", [self.ground, if self.is_open() { pass } else { 0.0 }, foot, hero.time])
    }
}

/// The opening before Hero as the light tier cuts it: only what may hide him needs the shader that can.
#[derive(Clone, Copy, Default)]
pub struct Opening {
    open: bool,
    /// Whether the ground opens as well.
    land: bool,
    /// Behind the mountain it spans the whole picture.
    wide: bool,
    ground: f32,
    /// Hero's centre.
    hero: V,
    eye: V,
    sight: V,
    right: V,
    up: V,
    distance: f32,
    /// `uVeilWindow` of `lite_frag.glsl`.
    window: [f32; 4],
}

impl Opening {
    /// The same for the ground and its grass.
    pub fn of_land(self) -> Self {
        Self { open: self.land, ..self }
    }

    pub fn is_wide(&self) -> bool {
        self.open && self.wide
    }

    /// What `lite_frag.glsl` asks for on top of `Veil::uniforms`.
    pub fn uniforms(&self) -> [(&'static CStr, [f32; 4]); 1] {
        [(c"uVeilWindow", self.window)]
    }

    /// Whether it may cut anything of the box between `low` and `high`.
    pub fn touches(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        if !self.open || high[1] < self.ground + 0.12 {
            return false;
        }
        let middle = V::new(low[0] + high[0], low[1] + high[1], low[2] + high[2]) * 0.5 - self.eye;
        let half = V::new(high[0] - low[0], high[1] - low[1], high[2] - low[2]) * 0.5;
        let span = |axis: V| (middle.dot(axis), half.x * axis.x.abs() + half.y * axis.y.abs() + half.z * axis.z.abs());
        let (along, deep) = span(self.sight);
        if along - deep > self.distance - 0.2 {
            return false; // all of it behind Hero
        }
        // The opening narrows towards the camera.
        let share = ((along + deep) / self.distance).clamp(0.0, 1.0);
        let ((x, wide), (y, tall)) = (span(self.right), span(self.up));
        let [reach, middle, half] = OPENING;
        self.wide || (x.abs() - wide < reach * share && y - tall < (middle + half) * share && y + tall > (middle - half).min(0.0) * share)
    }
}

/// All that has to be true for the opening to cut ground, one bit each. Somewhere in a triangle a thing can be true only
/// if it is for one of the corners.
impl Opening {
    const BEFORE_HIM: u8 = 1;
    /// Higher above his lane than the lane itself gets.
    const HIGH: u8 = 2;
    /// The same where the wide opening is concerned.
    const HIGH_FOR_WIDE: u8 = 4;
    /// On the right side of each of the four borders of the small opening.
    const WITHIN: u8 = 8 | 16 | 32 | 64;

    /// What of that is true for ground at `at`.
    pub fn marks(&self, at: V) -> u8 {
        // So much nearer to Hero, or to the camera, the middle of a triangle can lie than a corner.
        const EDGE: f32 = 1.5;
        let ray = at - self.eye;
        let along = ray.dot(self.sight);
        if along > self.distance + EDGE {
            return 0;
        }
        let away = ((at.x - self.hero.x).hypot(at.z - self.hero.z) - EDGE).max(0.0);
        let rise = at.y - self.ground;
        // The opening narrows towards the camera.
        let share = along / self.distance;
        let (x, y) = (ray.dot(self.right), ray.dot(self.up));
        let [reach, middle, half] = OPENING;
        [
            along < self.distance - 0.2,
            rise > 0.12 + 0.55 * away,
            self.wide && rise > 0.15 + 0.30 * away,
            x > -reach * share,
            x < reach * share,
            y > (middle - half) * share,
            y < (middle + half) * share,
        ]
        .into_iter()
        .rev()
        .fold(0, |marks, is_true| marks << 1 | is_true as u8)
    }

    /// Whether it may cut a triangle whose corners have these marks between them.
    pub fn cuts(marks: u8) -> bool {
        let all = |needed: u8| marks & needed == needed;
        all(Self::BEFORE_HIM | Self::HIGH | Self::WITHIN) || all(Self::BEFORE_HIM | Self::HIGH_FOR_WIDE)
    }
}

/// Whether the way `ray` from `from` leads through the box of a model that stands at `m`: its middle and half sizes in
/// the model's own metres.
fn crosses(m: &Matrix, (middle, half): &([f32; 3], [f32; 3]), from: V, ray: V) -> bool {
    let (x, y, z) = (V::new(m.m0, m.m1, m.m2), V::new(m.m4, m.m5, m.m6), V::new(m.m8, m.m9, m.m10));
    let across = [y.cross(z), z.cross(x), x.cross(y)];
    let size = x.dot(across[0]);
    let start = from - V::new(m.m12, m.m13, m.m14);
    let (mut enters, mut leaves) = (0.0_f32, 1.0_f32);
    for i in 0..3 {
        let (at, step) = (start.dot(across[i]) / size - middle[i], ray.dot(across[i]) / size);
        let step = if step.abs() < 1e-6 { 1e-6 } else { step };
        let (a, b) = ((-half[i] - at) / step, (half[i] - at) / step);
        enters = enters.max(a.min(b));
        leaves = leaves.min(a.max(b));
    }
    enters < leaves
}

impl PropInstance {
    /// Whether it stands on the sight line `to_hero` from the camera to Hero, whose feet are that high.
    pub fn hides_hero(&self, hero_feet: f32, cam_pos: V, to_hero: V) -> bool {
        let m = &self.xform;
        if let Some(screens) = scenery::screens(self.kind) {
            return screens.iter().any(|screen| crosses(m, screen, cam_pos, to_hero));
        }
        let length = |x: f32, y: f32, z: f32| V::new(x, y, z).length();
        let scale = V::new(length(m.m0, m.m1, m.m2), length(m.m4, m.m5, m.m6), length(m.m8, m.m9, m.m10));
        prop_hides_hero(self.kind, self.pos, scale, self.cull_radius, hero_feet, cam_pos, to_hero)
    }
}

/// Whether a prop at `pos` stands on the sight line `to_hero` from the camera.
fn prop_hides_hero(kind: PropKind, pos: V, scale: V, cull_radius: f32, hero_feet: f32, cam_pos: V, to_hero: V) -> bool {
    // Tree crowns are far wider than the ball used for the rest: `(height of the middle, radius, half height)`.
    let crown = match kind {
        PropKind::CanopyTree => Some((2.85, 2.55, 2.05)),
        PropKind::CliffTree => Some((1.70, 1.90, 1.75)),
        PropKind::GreenPine | PropKind::DustedPine | PropKind::SnowPine => Some((2.40, 1.45, 2.30)),
        _ => None,
    };
    if let Some((middle, radius, half)) = crown {
        // Hero is a ball, not a point: half of it behind the leaves is hidden enough.
        let grown = |reach: f32, by: f32| reach * by + HERO_RADIUS;
        let squash = |v: V| V::new(v.x / grown(radius, scale.x), v.y / grown(half, scale.y), v.z / grown(radius, scale.z));
        let from = squash(cam_pos - pos - V::new(0.0, middle * scale.y, 0.0));
        let ray = squash(to_hero);
        let nearest = (-from.dot(ray) / ray.dot(ray)).clamp(0.0, 1.0);
        return (from + ray * nearest).length() < 1.0;
    }
    // Approximate prop centre slightly above its base
    let centre = V::new(pos.x, pos.y + cull_radius * 0.45, pos.z);
    if cull_radius < 1.4 || centre.y < hero_feet + 0.35 {
        return false;
    }
    let hero_dist = to_hero.length();
    let ray_dir = to_hero * (1.0 / hero_dist);
    let to_prop = centre - cam_pos;
    let along = to_prop.dot(ray_dir);
    let aside = (to_prop - ray_dir * along).length();
    along > 0.6 && along < hero_dist - 0.35 && aside < (cull_radius * 0.55).clamp(0.95, 2.05)
}

pub struct GouachePipeline {
    shadow: Material,
    /// The light tier does without ink outlines.
    gbuf: Option<Material>,
    /// In the light tier, a second one cuts an opening before Hero.
    prop: Vec<Material>,
    post: Material,
    frost: Material,
    rt_shadow: rl::RenderTexture2D,
    rt_gbuf: Option<rl::RenderTexture2D>,
    rt_scene: rl::RenderTexture2D,
    /// Others like it for the sizes that the light tier may change to: to make one takes longer than a frame may.
    spare: Vec<rl::RenderTexture2D>,
    /// The size of the screen all of them are for.
    screen: (i32, i32),
    /// Side of the picture as a share of the screen's: the light tier may paint fewer pixels than there are.
    /// `1` in a cave: there an outline only darkens.
    pub gloom: f32,
    pub scale: f32,
    /// Where the view of Hero is cut free in the picture at work.
    pub opening: Opening,
    rt_w: i32,
    rt_h: i32,
    quad: Mesh,
    props: Option<Vec<Option<LoadedProp>>>,
    instances: Vec<PropInstance>,
    dynamic_instances: Vec<PropInstance>,
    pub light_vp: Matrix,
    pub lantern0: [f32; 4],
    pub lantern1: [f32; 4],
}

/// Incremental main-thread builder for `GouachePipeline`: compiles at most 1 shader per frame and
/// uploads Tripo props within a strict wall-clock frame budget so loading animation stays silky-smooth.
pub struct GouacheBuilder {
    lite: bool,
    rw: i32,
    rh: i32,
    stage: u8,
    rt_shadow: Option<rl::RenderTexture2D>,
    rt_gbuf: Option<rl::RenderTexture2D>,
    rt_scene: Option<rl::RenderTexture2D>,
    quad: Option<Mesh>,
    shadow: Option<Material>,
    gbuf: Option<Material>,
    prop: Vec<Material>,
    post: Option<Material>,
    frost: Option<Material>,
    pending: Option<std::collections::VecDeque<DecodedProp>>,
    props: Option<Vec<Option<LoadedProp>>>,
    instances: Vec<PropInstance>,
}

impl GouacheBuilder {
    pub fn new(pending: Option<Vec<DecodedProp>>) -> Self {
        let (rw, rh) = unsafe { (rl::GetRenderWidth().max(1), rl::GetRenderHeight().max(1)) };
        Self {
            lite: quality::lite(),
            rw,
            rh,
            stage: 0,
            rt_shadow: None,
            rt_gbuf: None,
            rt_scene: None,
            quad: None,
            shadow: None,
            gbuf: None,
            prop: Vec::with_capacity(2),
            post: None,
            frost: None,
            pending: pending.map(std::collections::VecDeque::from),
            props: None,
            instances: Vec::new(),
        }
    }

    pub fn step(mut self, budget_ms: f32) -> Result<GouachePipeline, Self> {
        match self.stage {
            0 => {
                let shadow_size = if self.lite { CHUNK_SHADOW_SIZE } else { SHADOW_SIZE };
                let rt_shadow = unsafe { rl::LoadRenderTexture(shadow_size, shadow_size) };
                unsafe {
                    rl::SetTextureFilter(rt_shadow.texture, rl::TextureFilter::TEXTURE_FILTER_POINT as i32);
                    rl::SetTextureWrap(rt_shadow.texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
                }
                self.rt_shadow = Some(rt_shadow);
                self.rt_gbuf = (!self.lite).then(|| load_screen_rt(self.rw, self.rh));
                self.rt_scene = Some(load_screen_rt(self.rw, self.rh));
                self.quad = Some(build_screen_quad());
                crate::gpu::begin();
                self.stage = 1;
                Err(self)
            }
            1 => {
                self.shadow = Some(Material::new(SHADOW_VS, SHADOW_FS));
                crate::gpu::begin();
                self.stage = if self.lite { 3 } else { 2 };
                Err(self)
            }
            2 => {
                self.gbuf = Some(Material::new(GBUF_VS, &format!("{VEIL}{GBUF_FS}")));
                crate::gpu::begin();
                self.stage = 3;
                Err(self)
            }
            3 => {
                if self.lite {
                    let vertex = format!("{}{LIVING_WATER}{PROP_LITE_VS}", include_str!("lite_vert.glsl"));
                    let fragment = format!("{}{PROP_LITE_FS}", include_str!("lite_frag.glsl"));
                    self.prop.push(Material::with("", &vertex, &fragment));
                    crate::gpu::begin();
                    self.stage = 4;
                } else {
                    self.prop.push(Material::new(PROP_VS, &format!("{VEIL}{LIVING_WATER}{PROP_FS}")));
                    crate::gpu::begin();
                    self.stage = 5;
                }
                Err(self)
            }
            4 => {
                let vertex = format!("{}{LIVING_WATER}{PROP_LITE_VS}", include_str!("lite_vert.glsl"));
                let fragment = format!("{}{PROP_LITE_FS}", include_str!("lite_frag.glsl"));
                self.prop.push(Material::with("#define CUT\n", &vertex, &fragment));
                crate::gpu::begin();
                self.stage = 5;
                Err(self)
            }
            5 => {
                self.post = Some(Material::new(POST_VS, &format!("{VIVID}{}", if self.lite { POST_LITE_FS } else { POST_FS })));
                crate::gpu::begin();
                self.stage = 6;
                Err(self)
            }
            6 => {
                self.frost = Some(Material::new(POST_VS, &format!("{VIVID}{FROST_FS}")));
                crate::gpu::begin();
                self.stage = 7;
                Err(self)
            }
            7 => {
                let start = std::time::Instant::now();
                let mut uploaded = 0usize;
                if let Some(q) = self.pending.as_mut() {
                    let list = self.props.get_or_insert_with(|| Vec::with_capacity(q.len()));
                    while let Some(decoded) = q.pop_front() {
                        let idx = decoded.idx;
                        if list.len() <= idx {
                            list.resize_with(idx + 1, || None);
                        }
                        list[idx] = Some(upload_decoded_prop(decoded));
                        uploaded += 1;
                        crate::gpu::begin();
                        // Always upload at least 1 prop, then stop as soon as we hit the per-frame budget
                        // (or 1 prop max per frame on handheld lite tier to avoid Mipmap GPU spikes).
                        let limit = if self.lite { 1 } else { 3 };
                        if uploaded >= limit || start.elapsed().as_secs_f32() * 1000.0 >= budget_ms {
                            break;
                        }
                    }
                    if !q.is_empty() {
                        return Err(self);
                    }
                }
                self.pending = None;
                self.stage = 8;
                Err(self)
            }
            _ => {
                // The other chapters say themselves what stands where: see `stand`.
                if self.props.as_ref().is_some_and(|p| !p.is_empty()) && chapter::current() == Chapter::Valley {
                    self.instances = build_ch1_instances();
                }
                Ok(GouachePipeline {
                    shadow: self.shadow.take().unwrap(),
                    gbuf: self.gbuf.take(),
                    prop: self.prop,
                    post: self.post.take().unwrap(),
                    frost: self.frost.take().unwrap(),
                    rt_shadow: self.rt_shadow.take().unwrap(),
                    rt_gbuf: self.rt_gbuf.take(),
                    rt_scene: self.rt_scene.take().unwrap(),
                    spare: Vec::new(),
                    screen: (self.rw, self.rh),
                    scale: 1.0,
                    gloom: 0.0,
                    opening: Opening::default(),
                    rt_w: self.rw,
                    rt_h: self.rh,
                    quad: self.quad.take().unwrap(),
                    instances: self.instances,
                    props: self.props.take(),
                    dynamic_instances: Vec::with_capacity(24),
                    light_vp: Matrix::identity(),
                    lantern0: [0.0; 4],
                    lantern1: [0.0; 4],
                })
            }
        }
    }
}

impl GouachePipeline {
    pub fn begin_build(pending: Option<Vec<DecodedProp>>) -> GouacheBuilder {
        GouacheBuilder::new(pending)
    }

    pub fn new() -> Self {
        Self::with(decode_tripo_assets())
    }

    /// With these models, all in one go.
    pub fn with(props: Option<Vec<DecodedProp>>) -> Self {
        let mut builder = Self::begin_build(props);
        loop {
            match builder.step(10_000.0) {
                Ok(g) => return g,
                Err(next) => builder = next,
            }
        }
    }

    pub fn has_tripo_props(&self) -> bool {
        self.props.is_some()
    }

    /// `uPixel` of `lite_vert.glsl`, for the 3D camera in use.
    pub fn pixel(&self) -> [f32; 4] {
        let zoom = unsafe { rl::rlGetMatrixProjection() };
        [2.0 / (zoom.m5 * self.rt_h as f32), (zoom.m0 * zoom.m0).recip(), (zoom.m5 * zoom.m5).recip(), 0.0]
    }

    pub fn shadow_tex_id(&self) -> u32 {
        self.rt_shadow.texture.id
    }

    pub fn ensure_targets(&mut self) {
        let screen = unsafe { (rl::GetRenderWidth().max(1), rl::GetRenderHeight().max(1)) };
        if screen != self.screen {
            self.screen = screen;
            self.spare.drain(..).for_each(|rt| unsafe { rl::UnloadRenderTexture(rt) });
        }
        let (rw, rh) = self.size(self.scale);
        if (rw, rh) == (self.rt_w, self.rt_h) {
            return;
        }
        if let Some(gbuf) = self.rt_gbuf {
            unsafe { rl::UnloadRenderTexture(gbuf) };
        }
        self.rt_gbuf = self.rt_gbuf.map(|_| load_screen_rt(rw, rh));
        let kept = self.spare.iter().position(|rt| (rt.texture.width, rt.texture.height) == (rw, rh));
        let next = kept.map_or_else(|| load_screen_rt(rw, rh), |k| self.spare.swap_remove(k));
        let last = std::mem::replace(&mut self.rt_scene, next);
        if kept.is_some() {
            self.spare.push(last);
        } else {
            unsafe { rl::UnloadRenderTexture(last) };
        }
        (self.rt_w, self.rt_h) = (rw, rh);
    }

    /// Size of a picture that has the share `scale` of the screen's width and height.
    fn size(&self, scale: f32) -> (i32, i32) {
        let side = |screen: i32| ((screen as f32 * scale).round() as i32).max(1);
        (side(self.screen.0), side(self.screen.1))
    }

    /// Makes the targets for all `scales` ready, so that the picture can change between them from one frame to the
    /// next.
    pub fn keep_targets(&mut self, scales: impl Iterator<Item = f32>) {
        self.ensure_targets();
        for (w, h) in scales.map(|scale| self.size(scale)).collect::<Vec<_>>() {
            if (w, h) != (self.rt_w, self.rt_h) {
                self.spare.push(load_screen_rt(w, h));
            }
        }
    }

    /// Puts every model that moves where it is just now: before anything asks what hides Hero.
    pub fn place_moving(&mut self, hero: &Hero, story: &Story) {
        if self.props.is_some() {
            populate_dynamic_instances(&mut self.dynamic_instances, hero, story);
        }
    }

    /// Puts everything that never moves where it belongs, instead of what stood there.
    pub fn stand(&mut self, all: &[PropPlacement]) {
        self.instances = all.iter().map(PropInstance::from).collect();
    }

    /// Puts everything that moves where it is just now, instead of where it was.
    pub fn pose(&mut self, all: impl Iterator<Item = Posed>) {
        self.dynamic_instances.clear();
        self.dynamic_instances.extend(all.map(PropInstance::from));
    }

    /// Computes texel-snapped directional shadow matrix and picks 2 nearest lit lanterns.
    pub fn prepare_frame(&mut self, focus: V, story: &Story) {
        let ws = world_spec();
        let lit = (0..LANTERN_COUNT).map(|idx| {
            let l = ws.lanterns[idx];
            [l.x, terrain(l.x, l.z) + if idx % 2 == 0 { 1.13 } else { 1.02 }, l.z, story.lantern_glow[idx]]
        });
        self.light(focus, lit);
    }

    /// The same with the flames of any chapter, each as `[x, y, z, glow]`.
    pub fn light(&mut self, focus: V, flames: impl Iterator<Item = [f32; 4]>) {
        self.ensure_targets();
        self.light_vp = build_snapped_light_vp(focus, sun_dir());
        let mut best: [(f32, [f32; 4]); 2] = [(f32::INFINITY, [0.0; 4]), (f32::INFINITY, [0.0; 4])];
        for entry in flames.filter(|flame| flame[3] > 0.02) {
            let d2 = (entry[0] - focus.x).powi(2) + (entry[2] - focus.z).powi(2);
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

    /// Every prop that stands within `reach` metres of `(x, z)` and that `sight` holds.
    fn props_near(&self, (x, z): (f32, f32), reach: f32, sight: Frustum) -> impl Iterator<Item = (&PropInstance, &LoadedProp, &Piece)> {
        let assets = self.props.as_deref().unwrap_or_default();
        self.instances.iter().chain(&self.dynamic_instances).filter_map(move |ins| {
            let far = reach + ins.cull_radius;
            let asset = assets.get(ins.kind as usize)?.as_ref()?;
            let piece = asset.pieces.get(ins.piece as usize)?.as_ref()?;
            ((ins.pos.x - x).powi(2) + (ins.pos.z - z).powi(2) <= far * far && ins.is_seen(piece, &sight)).then_some((ins, asset, piece))
        })
    }

    /// PASS 1: 2048x2048 directional shadow map from procedural props + visible static & dynamic Tripo GLBs.
    pub fn render_shadow_pass(&self, focus: V, garden: &Garden) {
        self.cast_shadows(self.light_vp, (focus.x, focus.z), SHADOW_EXTENT, false, |shadow, sight| {
            garden.draw_props_with(shadow, sight, focus, SHADOW_EXTENT);
        });
    }

    /// Draws what the sun sees through `light_vp`: `others`, and the Tripo props within `reach` metres of
    /// `middle`, on demand only those that `stay` where they are.
    pub fn cast_shadows(&self, light_vp: Matrix, middle: (f32, f32), reach: f32, stay: bool, others: impl FnOnce(&Material, &Frustum)) {
        let sight = Frustum::of(&light_vp);
        unsafe {
            rl::BeginTextureMode(self.rt_shadow);
            rl::ClearBackground(rl::Color::WHITE);
            rl::rlEnableDepthTest();
            rl::rlDisableBackfaceCulling();
            rl::rlDisableColorBlend();
            self.shadow.set_mat(c"lightVP", light_vp);
            others(&self.shadow, &sight);
            for (ins, asset, piece) in self.props_near(middle, reach, sight) {
                if asset.casts_shadow && !(stay && ins.loose) {
                    self.shadow.draw_at(&piece.mesh, ins.xform, 0);
                }
            }
            flush();
            rl::rlEnableColorBlend();
            rl::EndTextureMode();
        }
    }

    /// Opens up when foreground canyon terrain or a large Tripo prop blocks the camera-to-Hero sightline.
    pub fn hero_occlusion_target(&self, hero: &Hero, cam_pos: V) -> Veil {
        let ground = hero.floor();
        let hero_feet = ground + hero.height;
        let hero_center = V::new(hero.x, hero_feet + 0.36, hero.z);
        if terrain_occludes_hero(hero_center, cam_pos) {
            let on_mountain = (hero.x - MOUNTAIN_AXIS.0).hypot(hero.z - MOUNTAIN_AXIS.1) < 125.0;
            return Veil { strength: 1.0, land: 1.0, wide: if on_mountain { 1.0 } else { 0.0 }, ground, ..Default::default() };
        }
        let hidden = self.props_hide(hero_feet, hero_center, cam_pos);
        Veil { strength: if hidden { 1.0 } else { 0.0 }, ground, ..Default::default() }
    }

    /// Whether any prop stands between the camera and Hero.
    pub fn props_hide(&self, hero_feet: f32, hero_center: V, cam_pos: V) -> bool {
        let to_hero = hero_center - cam_pos;
        let hero_dist = to_hero.length();
        if hero_dist < 1.0 {
            return false;
        }
        let (middle, half) = (hero_center - to_hero * 0.5, hero_dist * 0.5);
        let mut props = self.instances.iter().chain(&self.dynamic_instances);
        props.any(|ins| {
            // Nothing farther off than this can stand in the way, however wide its crown.
            let far = half + 4.0 + ins.cull_radius;
            if (ins.pos.x - middle.x).powi(2) + (ins.pos.z - middle.z).powi(2) > far * far {
                return false;
            }
            ins.hides_hero(hero_feet, cam_pos, to_hero)
        })
    }

    /// PASS 2: Screen-space G-Buffer (world normal + linear depth) for delicate gouache micro-silhouettes.
    pub fn render_gbuf_pass(
        &self,
        cam: Camera3D,
        hero: &Hero,
        veil: Veil,
        garden: &Garden,
    ) {
        let focus = cam.target;
        let (Some(gbuf), Some(target)) = (&self.gbuf, self.rt_gbuf) else { return };
        unsafe {
            rl::BeginTextureMode(target);
            rl::ClearBackground(rl::Color::new(128, 255, 128, 255));
            set_clip_planes(&cam);
            rl::BeginMode3D(cam);
            rl::rlDisableBackfaceCulling();
            rl::rlDisableColorBlend();
            let sight = Frustum::current();
            gbuf.set(c"uCamPos", [cam.position.x, cam.position.y, cam.position.z, drawn_back(&cam)]);
            for (name, value) in veil.of_land().uniforms(hero, 1.0) {
                gbuf.set(name, value);
            }
            garden.draw_ground_for_gbuf(gbuf, &sight, focus);
            for (name, value) in veil.uniforms(hero, 1.0) {
                gbuf.set(name, value);
            }
            garden.draw_props_with(gbuf, &sight, focus, SHADOW_EXTENT);
            for (ins, asset, piece) in self.props_near((focus.x, focus.z), 44.0, sight) {
                if asset.writes_gbuf {
                    let (name, value) = veil.pass(hero, 1.0, ins.pos.y);
                    gbuf.set(name, value);
                    gbuf.draw_at(&piece.mesh, ins.xform, 0);
                }
            }
            flush();
            rl::rlEnableColorBlend();
            rl::EndMode3D();
            rl::EndTextureMode();
        }
    }

    pub fn begin_scene_pass(&mut self, cam: Camera3D, hero: &Hero, veil: Veil) {
        self.opening = veil.opening(hero, cam, self.rt_w, self.rt_h);
        // Sky, or the mist of `veil.glsl` where the opening looks into the mountain and finds nothing there.
        let [r, g, b] = [(152., 226.), (206., 232.), (212., 227.)].map(|(sky, mist)| sky + (mist - sky) * veil.wide);
        unsafe {
            rl::BeginTextureMode(self.rt_scene);
            rl::ClearBackground(rl::Color::new(r as u8, g as u8, b as u8, 255));
            set_clip_planes(&cam);
            rl::BeginMode3D(cam);
            rl::rlDisableBackfaceCulling();
        }
        flat::look_from(cam.position);
    }

    /// Draws all visible static & dynamic Tripo hero GLB props with Style 01 Matte Gouache shading. Those of living
    /// water come later.
    pub fn draw_tripo_props(
        &self,
        cam_pos: V,
        cam_target: V,
        hero: &Hero,
        veil: Veil,
        time: f32,
    ) {
        self.prepare_tripo_pass(cam_pos, cam_target, hero, veil, 1.0, time);
        for (ins, asset, piece) in self.props_in_pass(cam_target, hero, 1.0).filter(|(_, asset, _)| !asset.is_water()) {
            self.draw_prop(ins, asset, piece, cam_target, hero, veil, 1.0);
        }
    }

    /// Draws what is made of living water, once everything is there that shines through it. The farthest comes first,
    /// and each lays down its depth before its colour, so that only its own nearest layer is blended.
    pub fn draw_living_water(&self, cam_pos: V, cam_target: V, hero: &Hero, veil: Veil, time: f32) {
        let ahead = cam_target - cam_pos;
        let mut seen: Vec<_> = self
            .props_in_pass(cam_target, hero, 1.0)
            .filter(|(_, asset, _)| asset.is_water())
            .map(|(ins, asset, piece)| ((ins.ball(piece).0 - cam_pos).dot(ahead), ins, asset, piece))
            .collect();
        if seen.is_empty() {
            return;
        }
        seen.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.prepare_tripo_pass(cam_pos, cam_target, hero, veil, 1.0, time);
        see_through(|| {
            for (_, ins, asset, piece) in seen {
                for visible in [false, true] {
                    unsafe { rl::rlColorMask(visible, visible, visible, visible) };
                    self.draw_prop(ins, asset, piece, cam_target, hero, veil, 1.0);
                }
            }
        });
    }

    /// Pass 3b: Draws ONLY the locally cut-out foreground Tripo prop veil smoothly translucent over the Hero.
    pub fn draw_tripo_cutout_overlay(
        &self,
        cam_pos: V,
        cam_target: V,
        hero: &Hero,
        veil: Veil,
        pass: f32,
        time: f32,
    ) {
        if !veil.is_open() {
            return;
        }
        self.prepare_tripo_pass(cam_pos, cam_target, hero, veil, pass, time);
        for (ins, asset, piece) in self.props_in_pass(cam_target, hero, pass) {
            self.draw_prop(ins, asset, piece, cam_target, hero, veil, pass);
        }
    }

    /// Runs `draw` twice for the translucent veil before Hero: once for its depth alone, once for its
    /// colour. Only the nearest layer is blended, so the veil meets its opaque surroundings without a seam.
    pub fn draw_veil(&mut self, hero: &Hero, cam: Camera3D, veil: Veil, mut draw: impl FnMut(&mut Self, f32)) {
        let window = veil.window(hero, cam, self.rt_scene.texture.width, self.rt_scene.texture.height);
        unsafe {
            flush();
            if let Some([x, y, width, height]) = window {
                rl::rlEnableScissorTest();
                rl::rlScissor(x, y, width, height);
            }
            rl::rlColorMask(false, false, false, false);
            draw(self, 3.0);
            flush();
            rl::rlColorMask(true, true, true, true);
            see_through(|| {
                rl::rlDisableDepthMask();
                draw(self, 2.0);
                flush();
                rl::rlEnableDepthMask();
            });
            rl::rlDisableScissorTest();
        }
    }

    /// The props that a pass has to draw.
    fn props_in_pass(&self, cam_target: V, hero: &Hero, pass_mode: f32) -> impl Iterator<Item = (&PropInstance, &LoadedProp, &Piece)> {
        let (middle, reach) = if pass_mode > 1.5 { ((hero.x, hero.z), 14.0) } else { ((cam_target.x, cam_target.z), 56.0) };
        self.props_near(middle, reach, Frustum::current())
    }

    /// Tells the shaders all that is the same for every prop of a pass.
    fn prepare_tripo_pass(
        &self,
        cam_pos: V,
        cam_target: V,
        hero: &Hero,
        veil: Veil,
        pass_mode: f32,
        time: f32,
    ) {
        let sun = sun_dir();
        flush();
        for prop in &self.prop {
            prop.set_mat(c"lightVP", self.light_vp);
            prop.set(c"uCamPos", [cam_pos.x, cam_pos.y, cam_pos.z, time]);
            prop.set(c"uSunDir", [sun.x, sun.y, sun.z, 0.0]);
            prop.set(c"uLantern0", self.lantern0);
            prop.set(c"uLantern1", self.lantern1);
            prop.set(c"uMossCol", [0.46, 0.72, 0.24, 0.0]);
            // The light tier's names for the same
            prop.set(c"camPos", [cam_pos.x, cam_pos.y, cam_pos.z, 0.0]);
            prop.set(c"player", [hero.x, hero.z, hero.height, time]);
            prop.set(c"view", [cam_target.x, cam_target.z, 0.0, 0.0]);
            for (name, value) in veil.uniforms(hero, pass_mode).into_iter().chain(self.opening.uniforms()) {
                prop.set(name, value);
            }
            prop.bind_texture_slot(c"uShadow", 1, self.rt_shadow.texture.id);
        }
    }

    fn draw_prop(&self, ins: &PropInstance, asset: &LoadedProp, piece: &Piece, cam_target: V, hero: &Hero, veil: Veil, pass_mode: f32) {
        let cut = self.prop.len() > 1 && {
            let (at, radius) = ins.ball(piece);
            self.opening.touches([at.x - radius, at.y - radius, at.z - radius], [at.x + radius, at.y + radius, at.z + radius])
        };
        let prop = &self.prop[cut as usize];
        let (name, value) = veil.pass(hero, pass_mode, ins.pos.y);
        prop.set(name, value);
        let more = if asset.is_water() { piece.ball.1 } else { ins.moss };
        prop.set(c"uBaseCol", [ins.tint[0], ins.tint[1], ins.tint[2], more]);
        let paint = asset.shut_tex.filter(|_| ins.shut).or(asset.rgba_tex).map(|t| t.id);
        let painted = if asset.broad { 2.0 } else { 1.0 };
        prop.set(c"uParams", [asset.mat_class, if paint.is_some() { painted } else { 0.0 }, cam_target.x, cam_target.z]);
        prop.draw_at(&piece.mesh, ins.xform, paint.unwrap_or_else(|| unsafe { rl::rlGetTextureIdDefault() }));
    }

    pub fn end_scene_pass(&self) {
        unsafe {
            flush();
            rl::rlEnableBackfaceCulling();
            rl::EndMode3D();
            forget_depth();
            rl::EndTextureMode();
        }
    }

    /// PASS 4: Composite `rt_scene` onto the main window with delicate G-Buffer ink outline + gouache grading,
    /// or a silky frosted-glass blur when the pause menu is open (`blur > 0.0`).
    pub fn present_post_pass(&self, dpi_scale: f32, blur: f32) {
        unsafe {
            rl::rlDisableDepthTest();
            rl::rlDisableBackfaceCulling();
            rl::rlDisableColorBlend();
            if blur > 0.001 {
                self.frost.set(c"uScreenSize", [self.rt_w as f32, self.rt_h as f32, dpi_scale, blur.clamp(0.0, 1.0)]);
                self.frost.bind_texture_slot(c"uSceneColor", 2, self.rt_scene.texture.id);
                self.frost.draw(&self.quad);
            } else {
                self.post.set(c"uScreenSize", [self.rt_w as f32, self.rt_h as f32, dpi_scale, self.gloom]);
                self.post.bind_texture_slot(c"uSceneColor", 2, self.rt_scene.texture.id);
                if let Some(gbuf) = self.rt_gbuf {
                    self.post.bind_texture_slot(c"uNormalDepth", 1, gbuf.texture.id);
                }
                self.post.draw(&self.quad);
            }
            flush();
            rl::rlEnableColorBlend();
            rl::rlEnableDepthTest();
        }
    }
}

impl Drop for GouachePipeline {
    fn drop(&mut self) {
        unsafe {
            rl::UnloadRenderTexture(self.rt_shadow);
            if let Some(gbuf) = self.rt_gbuf {
                rl::UnloadRenderTexture(gbuf);
            }
            rl::UnloadRenderTexture(self.rt_scene);
            self.spare.iter().for_each(|rt| rl::UnloadRenderTexture(*rt));
        }
    }
}

/// Runs `draw` with the usual blend, except that the picture's alpha keeps the share of the scene that is still seen
/// through what is drawn.
pub fn see_through(draw: impl FnOnce()) {
    let (over, under, add) = (rl::RL_SRC_ALPHA as i32, rl::RL_ONE_MINUS_SRC_ALPHA as i32, rl::RL_FUNC_ADD as i32);
    unsafe {
        rl::rlSetBlendFactorsSeparate(over, under, rl::RL_ZERO as i32, under, add, add);
        rl::BeginBlendMode(rl::BlendMode::BLEND_CUSTOM_SEPARATE as i32);
        draw();
        rl::EndBlendMode();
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

/// Pure-Rust sightline check: returns `true` if foreground canyon terrain rises into the
/// camera-to-Hero view ray (including slight lateral margin around Hero's silhouette).
pub fn terrain_occludes_hero(hero_center: V, cam_pos: V) -> bool {
    let to_cam = cam_pos - hero_center;
    let dist = to_cam.length();
    if dist < 1.2 {
        return false;
    }
    let dir = to_cam * (1.0 / dist);
    let side = V::new(-dir.z, 0.0, dir.x);
    let side = if side.length() > 1e-4 { side.normalize() } else { V::new(1.0, 0.0, 0.0) };
    let hides = |s: f32, slack: f32| {
        let p = hero_center + dir * s;
        [-0.42_f32, 0.0, 0.42].iter().any(|lat| rough_terrain(p.x + side.x * lat, p.z + side.z * lat) > p.y - slack)
    };
    let near = dist.min(18.0);
    if (1..=22).any(|step| hides(0.55 + (step as f32 / 22.0) * (near - 0.55), 0.52)) {
        return true;
    }
    // A higher shoulder of the mountain can stand in the way much closer to the camera.
    let mut s = near + 1.4;
    while s < dist - 1.0 && hero_center.y + dir.y * s < HIGHEST_GROUND {
        if hides(s, 0.0) {
            return true;
        }
        s += 1.4;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::RING_CENTER;

    #[test]
    fn the_valley_loads_only_its_props_and_the_renderer_follows_wpe_order() {
        assert_eq!(CH1_PROP_COUNT, PropKind::WindToad as usize + 1);
        assert!(build_ch1_instances().iter().all(|p| (p.kind as usize) < CH1_PROP_COUNT));
        let mut names = std::collections::HashSet::new();
        for (i, (asset, spec)) in PROP_SPECS.iter().zip(&PROP_PHYSICS).enumerate() {
            assert_eq!(i, spec.kind as usize);
            assert_eq!(asset.glb, spec.glb);
            assert!(names.insert(asset.glb), "duplicate {}", asset.glb);
            let name = asset.glb.trim_end_matches(".glb");
            assert_eq!(asset.rgba, format!("{name}_rgba.png"));
        }
    }

    #[test]
    fn empty_texture_space_takes_the_colour_of_the_nearest_island() {
        let (w, h) = (16, 12);
        let mut tex = BakedPixels { w, h, rgba: vec![0; w * h * 4] };
        let at = |x: usize, y: usize| (y * w + x) * 4;
        tex.rgba[at(1, 1)..at(1, 1) + 4].copy_from_slice(&[40, 90, 50, 200]);
        tex.rgba[at(14, 10)..at(14, 10) + 4].copy_from_slice(&[120, 80, 60, 180]);
        bleed_islands(&mut tex);
        assert_eq!(tex.rgba[at(1, 1)..at(1, 1) + 4], [40, 90, 50, 200], "Baked texels stay as they are");
        assert_eq!(tex.rgba[at(3, 2)..at(3, 2) + 4], [40, 90, 50, 200]);
        assert_eq!(tex.rgba[at(13, 9)..at(13, 9) + 4], [120, 80, 60, 180]);
        assert!(tex.rgba.chunks_exact(4).all(|p| p[..3] != [0, 0, 0]), "No black space may remain");
    }

    #[test]
    fn foreground_terrain_occlusion_triggers_behind_south_cliff_and_stays_clear_in_open_ring() {
        let cam_dir = V::new(4.4, 10.6, 13.5).normalize();
        // 1. Open Stone Still Ring: hero must NOT be falsely occluded by flat meadow
        let ring_y = terrain(RING_CENTER.0, RING_CENTER.1);
        let ring_hero = V::new(RING_CENTER.0, ring_y + 0.36, RING_CENTER.1);
        let ring_cam = ring_hero + cam_dir * 20.5;
        assert!(
            !terrain_occludes_hero(ring_hero, ring_cam),
            "Open Still Ring must not falsely trigger foreground terrain cutout"
        );

        // 2. Hero standing right behind the steep north-facing cliff of the East Mountain massif!
        let (hx, hz) = (150.0_f32, -88.0_f32);
        let hy = terrain(hx, hz);
        let cliff_hero = V::new(hx, hy + 0.36, hz);
        let cliff_cam = cliff_hero + cam_dir * 20.5;
        assert!(
            terrain_occludes_hero(cliff_hero, cliff_cam),
            "Foreground mountain cliff blocking Hero must trigger local translucent cutout"
        );
    }

    #[test]
    fn wherever_the_mountain_hides_hero_the_view_opens() {
        let ws = world_spec();
        let around_summit = (0..=100).flat_map(|i| (0..=100).map(move |j| (i as f32 * 0.8 - 40.0, j as f32 * 0.8 - 40.0)));
        let highest = around_summit.map(|(dx, dz)| terrain(MOUNTAIN_AXIS.0 + dx, MOUNTAIN_AXIS.1 + dz)).fold(0.0, f32::max);
        assert!(highest < HIGHEST_GROUND, "The summit rises to {highest}");
        let mut hidden = 0;
        for t in ws.trails.iter().filter(|t| t.walkable && t.mountain_layer > 0) {
            for i in 0..t.length_2d().ceil() as usize {
                let f = i as f32 / t.length_2d();
                let (x, z) = (t.ax + (t.bx - t.ax) * f, t.az + (t.bz - t.az) * f);
                let hero = V::new(x, terrain(x, z) + 0.36, z);
                let (cam, _) = crate::camera([x, hero.y, z], 0.0, 1.6);
                let to_cam = cam.position - hero;
                let steps = (to_cam.length() / 0.5) as usize;
                let behind = (2..steps).any(|k| {
                    let p = hero + to_cam * (k as f32 / steps as f32);
                    terrain(p.x, p.z) > p.y + 0.6
                });
                hidden += behind as usize;
                assert!(!behind || terrain_occludes_hero(hero, cam.position), "Hero is lost behind the mountain at ({x:.1}, {z:.1})");
            }
        }
        assert!(hidden > 200, "The far side of the mountain is steep: {hidden} m of lane lie hidden");
    }

    #[test]
    fn the_small_opening_is_drawn_whole_and_the_wide_one_everywhere() {
        let [half_width, middle, half_height] = OPENING;
        assert!(VEIL.contains(&format!("vec2(dx / {half_width}, (dy - {middle}) / {half_height})")), "`veil.glsl` cuts another opening");
        let (width, height) = (1152, 720);
        let small = Veil { strength: 1.0, ..Default::default() };
        for (x, z) in [(0.0, 0.0), (4.5, 2.0), (-4.5, -2.0), (0.0, 3.0)] {
            // The camera looks at one spot while Hero runs ahead of it or lags behind.
            let mut hero = Hero::new();
            hero.teleport_to(0.0, 0.0);
            let centre = Veil::centre(&hero);
            let (cam, _) = crate::camera([centre.x - x, centre.y, centre.z - z], 0.0, width as f32 / height as f32);
            let [left, bottom, w, h] = small.window(&hero, cam, width, height).expect("The small opening has a window");
            assert!(w * h < width * height * 2 / 5, "Only a small part of the picture is drawn again: {w} x {h}");
            let sight = (centre - cam.position).normalize();
            let right = sight.cross(V::new(0.0, 1.0, 0.0)).normalize();
            let up = right.cross(sight);
            for turn in 0..32 {
                let (sin, cos) = (turn as f32 / 32.0 * std::f32::consts::TAU).sin_cos();
                let rim = centre + right * (cos * half_width) + up * (middle + sin * half_height);
                // Nearer surfaces on the same line of sight share the rim.
                for share in [1.0, 0.6] {
                    let at = unsafe { rl::GetWorldToScreenEx(cam.position + (rim - cam.position) * share, cam, width, height) };
                    let (x, y) = (at.x, height as f32 - at.y);
                    let inside = x >= left as f32 && x <= (left + w) as f32 && y >= bottom as f32 && y <= (bottom + h) as f32;
                    assert!(inside, "({x}, {y}) lies outside {left}, {bottom}, {w} x {h}");
                }
            }
        }
        let wide = Veil { wide: 0.5, ..small };
        let (cam, _) = crate::camera([0.0; 3], 0.0, 1.6);
        assert_eq!(wide.window(&Hero::new(), cam, width, height), None, "Behind the mountain the whole picture changes");
    }

    /// How open `lite_frag.glsl` is at `at`, for ground.
    fn openness(opening: &Opening, wide: f32, at: V) -> f32 {
        let ray = at - opening.eye;
        let along = ray.dot(opening.sight);
        let rise = at.y - opening.ground;
        let rim = [(opening.distance - 0.20 - along) / 0.70, (rise - 0.12) / 0.42, (rise - 0.15) / 0.60, (rise - 1.2) / 3.8];
        if rim[0] <= 0.0 {
            return 0.0;
        }
        let share = opening.distance / along;
        let (x, y) = (ray.dot(opening.right) * share, ray.dot(opening.up) * share);
        let away = (at.x - opening.hero.x).hypot(at.z - opening.hero.z);
        let one = |v: f32| v.clamp(0.0, 1.0);
        let near = [one(rim[0]), one(rim[1] - away * 1.31), one(rim[2] - away * 0.50), one(rim[3])];
        let within = |x: f32, y: f32, steep: f32| one(steep * (1.0 - x * x - y * y));
        let small = within(x / 2.6, (y - 0.55) / 2.05, 1.254) * one((y + 0.95) / 0.85) * near[0] * near[1];
        let mass = near[2] * wide * one(0.35 * rim[0] - 0.40);
        let begun = |v: f32| v * v * (3.0 - 2.0 * v);
        let mass = mass * begun(near[2]) / near[2].max(1e-6);
        small.max(mass * within(x / 18.0, (y - 1.0) / 11.5, 1.434)).max(mass * begun(near[3]))
    }

    #[test]
    fn every_cell_that_the_opening_cuts_is_picked_and_few_others() {
        // Hero behind slopes of the valley, seen from in front of them; what counts is where he is really hidden.
        let ws = world_spec();
        let (mut cells, mut cut, mut picked) = (0, 0, 0);
        for t in ws.trails.iter().filter(|t| t.walkable && t.length_2d() > 6.0) {
            let (x, z) = ((t.ax + t.bx) * 0.5, (t.az + t.bz) * 0.5);
            let mut hero = Hero::new();
            hero.teleport_to_xyz(x, (t.ay + t.by) * 0.5 + 0.5, z);
            let centre = Veil::centre(&hero);
            let (cam, _) = crate::camera([centre.x, centre.y, centre.z], 0.0, 4.0 / 3.0);
            if !terrain_occludes_hero(centre, cam.position) {
                continue;
            }
            for wide in [0.0, 1.0] {
                let veil = Veil { strength: 1.0, land: 1.0, wide, ground: hero.floor(), back: 0.0 };
                let opening = veil.opening(&hero, cam, 640, 480);
                const STEP: f32 = 0.8;
                let corner = |i: i32, j: i32| {
                    let (x, z) = (centre.x + i as f32 * STEP, centre.z + j as f32 * STEP);
                    V::new(x, terrain(x, z), z)
                };
                for (i, j) in (-16..16).flat_map(|j| (-6..40).map(move |k| (j, k))) {
                    let [a, b, c, d] = [corner(i, j), corner(i + 1, j), corner(i, j + 1), corner(i + 1, j + 1)];
                    let is_picked = Opening::cuts([a, b, c, d].iter().fold(0, |marks, &at| marks | opening.marks(at)));
                    let is_cut = [(a, b, d), (a, d, c)].iter().any(|&(a, b, c)| {
                        (0..=5).flat_map(|u| (0..=5 - u).map(move |v| (u as f32 / 5.0, v as f32 / 5.0))).any(|(u, v)| {
                            openness(&opening, wide, a + (b - a) * u + (c - a) * v) > 0.01
                        })
                    });
                    assert!(is_picked || !is_cut, "with Hero at {x:.0}, {z:.0} the cell at {:.1}, {:.1} is cut open", a.x, a.z);
                    cells += 1;
                    cut += is_cut as usize;
                    picked += is_picked as usize;
                }
            }
        }
        assert!(cut > 1000, "{cut} of {cells}: that says little");
        assert!(picked < cut * 2, "{picked} of {cells} are picked for {cut}");
    }

    #[test]
    fn the_veil_glides_between_layers_and_jumps_across_the_map() {
        let shut = Veil { ground: 10.0, ..Default::default() };
        let open = Veil { strength: 1.0, wide: 1.0, ground: 13.2, ..Default::default() };
        let mut veil = shut;
        veil.follow(open, 0.25);
        assert!((veil.strength - 0.25).abs() < 1e-4 && (veil.wide - 0.25).abs() < 1e-4);
        assert!((veil.ground - 10.8).abs() < 1e-3, "One layer up it glides: {}", veil.ground);
        for _ in 0..60 {
            veil.follow(Veil { ground: 90.0, ..Default::default() }, 0.25);
        }
        assert_eq!((veil.strength, veil.wide, veil.is_open()), (0.0, 0.0, false), "It shuts completely");
        assert_eq!(veil.ground, 90.0);
    }
}
