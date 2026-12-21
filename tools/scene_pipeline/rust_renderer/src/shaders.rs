//! V4 Studio-Grade GLSL 330 / GLES 3.0 Matte Fairytale Gouache Shaders.
//! - ZERO Voronoi crack webs!
//! - ZERO specular reflections on solid environment models (stone, wood, moss, terrain, foliage)!
//! - Samples per-asset Cycles-baked Hand-Painted Gouache Textures (`RGB = albedo`, `A = Cycles AO`)!
//! - Uses 512x512 smooth `uShoreSdf` for 100% razor-smooth anime shorelines (ZERO sawtooth triangles)!
//! - Warm local lantern point-light hearth glow + overhanging cliff turf shadows + floating petals!
//! - 2048x2048 physics-driven PCF soft shadow pass!

pub const HEADER: &str = "#version 330\n";

pub const SHADOW_VS: &str = r#"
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

pub const SHADOW_FS: &str = r#"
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

pub const GBUF_VS: &str = r#"
in vec3 vertexPosition;
in vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matModel;
out vec3 vNormal;
out float vLinDepth;
void main() {
    vNormal = normalize(mat3(matModel) * vertexNormal);
    vec4 cp = mvp * vec4(vertexPosition, 1.0);
    vLinDepth = clamp((cp.w - 1.0) / 36.0, 0.0, 1.0);
    gl_Position = cp;
}
"#;

pub const GBUF_FS: &str = r#"
in vec3 vNormal;
in float vLinDepth;
out vec4 finalColor;
void main() {
    vec3 n = normalize(vNormal) * 0.5 + 0.5;
    finalColor = vec4(n, vLinDepth);
}
"#;

pub const OPAQUE_VS: &str = r#"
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

pub const OPAQUE_FS: &str = r#"
in vec3 vWorldPos;
in vec3 vWorldNorm;
in vec3 vLocalPos;
in vec2 vUv;
in vec4 vLightSpace;

uniform sampler2D uAlbedoTex; // slot 0: Per-asset Cycles Gouache Bake (RGB=albedo, A=Cycles AO) OR terrain_albedo.png
uniform sampler2D uShadow;    // slot 1: 2048x2048 Directional Shadow Map

uniform vec4 uCamPos;         // xyz = cam pos, w = time
uniform vec4 uSunDir;         // xyz = normalized toward sun
uniform vec4 uLantern0;       // xyz = shrine lantern hearth pos
uniform vec4 uLantern1;       // xyz = cairn lantern hearth pos
uniform vec4 uBaseCol;        // rgb = material tint/albedo, a = moss_amount (0..1)
uniform vec4 uMossCol;        // rgb = moss tint
uniform vec4 uParams;         // x = styleId (0..7), y = matClass (0=stone,1=wood,2=terrain,3=foliage,4=actor,5=moss,6=lily,7=emissive,8=petal), z = hasAssetGouacheTex

out vec4 finalColor;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}
float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2(1, 0)), f.x),
               mix(hash21(i + vec2(0, 1)), hash21(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) {
    return vnoise(p) * 0.58 + vnoise(p * 2.1 + 2.7) * 0.28 + vnoise(p * 4.3 - 1.5) * 0.14;
}

float unpackDepth(vec4 c) {
    return dot(c.rgb, vec3(1.0, 1.0/255.0, 1.0/65025.0));
}

float sampleShadow(vec3 wp, vec3 N, vec3 L, float radiusScale) {
    vec3 proj = vLightSpace.xyz / vLightSpace.w;
    proj = proj * 0.5 + 0.5;
    if (proj.x < 0.002 || proj.x > 0.998 || proj.y < 0.002 || proj.y > 0.998 || proj.z > 0.999) {
        return 1.0;
    }
    float ndl = max(dot(N, L), 0.0);
    float bias = max(0.0024 * (1.0 - ndl), 0.00085);
    vec2 texel = vec2((1.0 / 2048.0) * radiusScale);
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

// Dappled fairytale tree-canopy shadow framing the meadow edges (like target renders 2 & 4!)
float meadowCanopyShade(vec2 xz) {
    float n = fbm(xz * 0.34 + vec2(1.4, -0.7));
    float corner = smoothstep(3.1, 6.8, length(xz - vec2(0.8, 0.1)));
    float brCorner = smoothstep(2.4, 5.4, length(xz - vec2(5.0, 3.8)));
    float tlCorner = smoothstep(2.5, 5.8, length(xz - vec2(-4.8, -3.5)));
    float mask = clamp(corner * 0.65 + (1.0 - brCorner) * 0.45 + (1.0 - tlCorner) * 0.35, 0.0, 1.0);
    return clamp(smoothstep(0.42, 0.76, n) * (0.14 + 0.66 * mask), 0.0, 0.66);
}

void main() {
    int style = int(uParams.x + 0.5);
    int matClass = int(uParams.y + 0.5);
    bool hasGouache = uParams.z > 0.5;
    vec3 N = normalize(vWorldNorm);
    vec3 L = normalize(uSunDir.xyz);
    vec3 V = normalize(uCamPos.xyz - vWorldPos);

    // EMISSIVE LANTERN FIREBOX CORE (warm glowing amber hearth!)
    if (matClass == 7) {
        float ndv = clamp(dot(N, V), 0.0, 1.0);
        vec3 core = mix(vec3(1.00, 0.52, 0.10), vec3(1.00, 0.94, 0.64), smoothstep(0.15, 0.85, ndv));
        finalColor = vec4(core * 1.15, 1.0);
        return;
    }

    // FLOATING SPRING BLOSSOM PETALS (luminous pale sakura pink/cream!)
    if (matClass == 8) {
        float ndl = abs(dot(N, L));
        vec3 pCol = mix(vec3(0.98, 0.82, 0.84), vec3(1.00, 0.96, 0.93), 0.45 + 0.55 * ndl);
        finalColor = vec4(pCol, 1.0);
        return;
    }

    vec3 albedo = uBaseCol.rgb;
    float ao = 1.0;
    float mossAmt = uBaseCol.a;

    if (matClass == 0) {
        // HIGH-POLY SCULPTED STONE / SLAB WITH CYCLES-BAKED HAND-PAINTED GOUACHE TEXTURE!
        if (hasGouache) {
            vec4 gTex = texture(uAlbedoTex, vUv);
            // Apply material tint (warm stepping slab vs cool river stone vs neutral grey)
            albedo = gTex.rgb * uBaseCol.rgb;
            // Subtle world-space instance variation so repeated slabs never look identical!
            float instVar = vnoise(vWorldPos.xz * 0.65 + vec2(vWorldPos.y * 0.4));
            albedo *= mix(0.94, 1.06, instVar);
            // Baked Cycles Raytraced AO from texture alpha + grounded base contact AO
            float bakedAO = mix(0.55, 1.0, gTex.a);
            float baseAO = mix(0.84, 1.0, smoothstep(0.0, 0.22, vLocalPos.y));
            ao = bakedAO * baseAO;
            // Per-instance extra moss override from map editor (`moss` property in scene JSON)
            if (mossAmt > 0.35) {
                float mn = fbm(vWorldPos.xz * 1.65 + vec2(3.1, -1.9));
                float extraMoss = smoothstep(0.72, 0.88, N.y) * smoothstep(0.76 - mossAmt * 0.42, 0.82 - mossAmt * 0.36, mn);
                vec3 mCol = mix(uMossCol.rgb * 0.78, uMossCol.rgb * 1.14, instVar);
                albedo = mix(albedo, mCol, extraMoss * 0.88);
            }
        } else {
            float drift = vnoise(vWorldPos.xz * 0.8);
            albedo *= mix(0.92, 1.08, drift);
            ao = mix(0.78, 1.0, smoothstep(0.0, 0.28, vLocalPos.y));
        }
    } else if (matClass == 1) {
        // HIGH-DETAIL WOOD (hollow mossy trough, 7-log raft, ancient trunk, cliff roots)
        if (hasGouache) {
            vec4 gTex = texture(uAlbedoTex, vUv);
            albedo = gTex.rgb * uBaseCol.rgb;
            ao = mix(0.46, 1.0, gTex.a);
        } else {
            float grain = vnoise(vec2(vLocalPos.x * 6.0, vLocalPos.y * 2.5));
            albedo *= mix(0.86, 1.12, grain);
            ao = mix(0.76, 1.0, smoothstep(0.0, 0.32, vLocalPos.y));
        }
    } else if (matClass == 2) {
        // PAINTED GHIBLI MEADOW TERRAIN + OCHRE ROAD + WET-SAND SHORE + STRIATED BROWN EARTH CLIFF!
        albedo = texture(uAlbedoTex, vUv).rgb;
        ao = 1.0;
    } else if (matClass == 3) {
        // 4,000 VELVETY GRASS TUFTS + WILDFLOWERS (100% seamless ground-color root blending!)
        float uvY = 1.0 - vUv.y;
        if (vUv.x < 0.50) {
            float tu = clamp((vWorldPos.x + 7.8) / 15.6, 0.005, 0.995);
            float tv = clamp(1.0 - (-vWorldPos.z + 6.0) / 12.2, 0.005, 0.995);
            vec3 groundCol = texture(uAlbedoTex, vec2(tu, tv)).rgb;
            float t = clamp(uvY, 0.0, 1.0);
            vec3 tipCol = groundCol * vec3(1.13, 1.17, 0.93) + vec3(0.04, 0.055, 0.01);
            albedo = mix(groundCol * 0.95, tipCol, smoothstep(0.18, 0.96, t));
            ao = mix(0.88, 1.0, t);
            N = vec3(0.0, 1.0, 0.0);
        } else {
            // Delicate tiny buttercups & white daisies!
            albedo = (vUv.x < 0.74) ? vec3(0.99, 0.87, 0.34) : vec3(0.97, 0.97, 0.93);
            ao = 0.98;
            N = vec3(0.0, 1.0, 0.0);
        }
    } else if (matClass == 5) {
        // 3D VELVET MOSS CUSHIONS, VINE GARLAND & OVERHANGING CLIFF TURF LIP!
        float d = fbm(vWorldPos.xz * 2.6 + vec2(vWorldPos.y * 1.4));
        vec3 deepMoss = uBaseCol.rgb * vec3(0.72, 0.82, 0.78);
        vec3 midMoss  = uBaseCol.rgb * 1.05;
        vec3 tipMoss  = uMossCol.rgb * 1.12;
        float topMix = smoothstep(0.15, 0.85, N.y) * smoothstep(0.20, 0.78, d);
        albedo = mix(deepMoss, mix(midMoss, tipMoss, topMix), smoothstep(-0.15, 0.72, N.y));
        ao = mix(0.62, 1.03, smoothstep(-0.35, 0.75, N.y));
    } else if (matClass == 6) {
        // FLOATING LILY PAD (painted radial veins + crisp rim)
        float r = length(vLocalPos.xz) / 0.24;
        albedo = mix(uMossCol.rgb * 1.06, uBaseCol.rgb * 0.84, smoothstep(0.12, 0.95, r));
        N = vec3(0.0, 1.0, 0.0);
    } else {
        // REFERENCE ACTORS (matte velvet ink hero, translucent water hero, cute sprout NPC)
        if (vUv.x > 0.80) {
            finalColor = vec4(1.0, 0.99, 0.97, 1.0);
            return;
        }
        if (uBaseCol.r < 0.10 && uBaseCol.b < 0.10) {
            float ndv = max(dot(N, V), 0.0);
            vec3 col = uBaseCol.rgb + vec3(0.12, 0.16, 0.20) * pow(1.0 - ndv, 3.0) * 0.16;
            finalColor = vec4(col, 1.0);
            return;
        }
        if (uBaseCol.b > 0.70) {
            float ndv = max(dot(N, V), 0.0);
            vec3 H = normalize(L + V);
            float dotHi = smoothstep(0.95, 0.985, dot(N, H)) * 0.48;
            vec3 core = mix(vec3(0.07, 0.38, 0.90), vec3(0.28, 0.76, 0.99), 1.0 - ndv * 0.72);
            finalColor = vec4(core + vec3(0.52, 0.90, 1.0) * pow(1.0 - ndv, 2.2) * 0.55 + vec3(0.94, 0.99, 1.0) * dotHi, 1.0);
            return;
        }
        albedo = (vUv.x > 0.45) ? vec3(0.46, 0.78, 0.26) : uBaseCol.rgb;
        ao = 0.96;
    }

    // REAL 2048x2048 PHYSICS-DRIVEN PCF DIRECTIONAL SHADOW + DAPPLED CANOPY SHADE!
    float shadowRad = (style == 7) ? 0.75 : ((style == 6) ? 2.15 : 1.55);
    float shadow = sampleShadow(vWorldPos, N, L, shadowRad);
    float canopy = (matClass == 2 || matClass == 3 || matClass == 5) ? meadowCanopyShade(vWorldPos.xz) : 0.0;
    float sunVis = shadow * (1.0 - canopy * 0.58);

    float ndl = dot(N, L);
    float ndv = clamp(dot(N, V), 0.0, 1.0);

    // Warm local hearth glow from the two lit stone lanterns (like fire-spirit render!)
    vec3 lanternGlow = vec3(0.0);
    {
        float d0 = length(vWorldPos - uLantern0.xyz);
        float d1 = length(vWorldPos - uLantern1.xyz);
        float g0 = exp(-d0 * 1.15) * smoothstep(2.6, 0.1, d0);
        float g1 = exp(-d1 * 1.05) * smoothstep(2.8, 0.1, d1);
        lanternGlow = vec3(1.00, 0.58, 0.16) * (g0 * 0.34 + g1 * 0.42);
    }

    vec3 color = albedo;

    // 8 DISTINCT STUDIO MATTE FAIRYTALE STYLES (ZERO SPECULAR REFLECTIONS ON SOLID ENVIRONMENT!)
    if (style == 0) {
        // 01: Target Gouache Storybook (原画精准水粉绘本: 暖阳清透切面 + 冷青物理阴影 + 柔和暖灯晕)
        float lit = smoothstep(-0.14, 0.30, ndl) * sunVis;
        float topSun = smoothstep(0.48, 0.84, ndl) * sunVis;
        vec3 light = mix(vec3(0.42, 0.58, 0.72), vec3(1.02, 0.99, 0.91), lit);
        light = mix(light, vec3(1.12, 1.08, 0.95), topSun * 0.28);
        color = albedo * light * ao + albedo * lanternGlow;
    } else if (style == 1) {
        // 02: Ghibli Clean Ink Contour (吉卜力精描线稿: 干净彩绘明暗 + 细腻暖碳铅笔轮廓)
        float lit = smoothstep(-0.08, 0.24, ndl) * sunVis;
        float topSun = smoothstep(0.50, 0.80, ndl) * sunVis;
        vec3 light = mix(vec3(0.43, 0.57, 0.71), vec3(1.04, 1.00, 0.92), lit);
        light = mix(light, vec3(1.12, 1.09, 0.96), topSun * 0.26);
        float luma = dot(albedo, vec3(0.299, 0.587, 0.114));
        vec3 sat = mix(vec3(luma), albedo, 1.08);
        color = sat * light * ao + sat * lanternGlow * 0.95;
    } else if (style == 2) {
        // 03: Crisp Sculpted Facet Planes (立体切面彩绘: 零描边，纯粹靠冷暖雕塑切面与烘焙 AO 展现体积)
        float lit = smoothstep(-0.04, 0.18, ndl) * sunVis;
        float topPlane = smoothstep(0.50, 0.74, ndl) * sunVis;
        vec3 light = mix(vec3(0.32, 0.47, 0.66), vec3(0.98, 0.97, 0.90), lit);
        light = mix(light, vec3(1.18, 1.14, 0.98), topPlane * 0.46);
        color = albedo * light * mix(0.58, 1.02, ao) + albedo * lanternGlow;
    } else if (style == 3) {
        // 04: Sunlit Golden Meadow (晴日暖阳林荫: 金暖阳光 + 翡翠荫影 + 哑光背光暖边散射)
        float band1 = smoothstep(-0.06, 0.14, ndl * sunVis - (1.0 - sunVis) * 0.30);
        float band2 = smoothstep(0.50, 0.76, ndl) * sunVis;
        vec3 light = mix(vec3(0.34, 0.54, 0.66), vec3(1.06, 1.02, 0.88), band1);
        light = mix(light, vec3(1.20, 1.15, 0.92), band2 * 0.38);
        color = albedo * light * ao + albedo * lanternGlow * 1.15;
        float warmRim = smoothstep(0.50, 0.88, 1.0 - ndv) * smoothstep(-0.15, 0.65, ndl + 0.25);
        color += vec3(0.32, 0.35, 0.14) * warmRim * (0.34 + 0.66 * sunVis);
    } else if (style == 4) {
        // 05: Artisan Watercolor Paper (手绘水彩纸本: 冷压水彩纸肌理 + 柔和颜料水痕边缘 + 暖褐细线)
        float paper = fbm(vWorldPos.xz * 4.2 + vWorldPos.y * 2.8);
        float lit = smoothstep(-0.16, 0.30, ndl + (paper - 0.5) * 0.14) * sunVis;
        // Pigment pooling slightly darkens the exact shadow terminator like real watercolor!
        float edgePool = exp(-pow((lit - 0.48) * 5.0, 2.0)) * 0.10;
        vec3 light = mix(vec3(0.46, 0.58, 0.72), vec3(1.08, 1.03, 0.94), lit);
        vec3 wash = mix(albedo, vec3(0.92, 0.90, 0.84), 0.10) * (0.94 + 0.12 * paper - edgePool);
        color = wash * light * ao + wash * lanternGlow * 0.85;
    } else if (style == 5) {
        // 06: Pastel Spring Morning Mist (晨雾淡彩童话: 低反差柔雾空气透视 + 奶绿晨光)
        float wrap = clamp((ndl + 0.44) / 1.44, 0.0, 1.0);
        float lit = mix(0.38, 1.0, wrap * mix(0.48, 1.0, sunVis));
        vec3 light = mix(vec3(0.52, 0.68, 0.76), vec3(1.12, 1.08, 0.96), smoothstep(0.28, 0.92, lit));
        color = mix(albedo, vec3(0.88, 0.92, 0.88), 0.14) * light * ao + albedo * lanternGlow * 0.80;
        float mist = smoothstep(9.5, 22.5, length(uCamPos.xyz - vWorldPos)) * 0.30;
        color = mix(color, vec3(0.76, 0.89, 0.88), mist);
    } else if (style == 6) {
        // 07: Artisan Miniature Diorama (精雕微缩手作: 深接缝烘焙 AO + 浓郁哑光颜料 + 移轴虚化)
        float wrap = clamp((ndl + 0.32) / 1.32, 0.0, 1.0);
        float lit = mix(0.36, 1.0, wrap * mix(0.36, 1.0, sunVis));
        vec3 light = mix(vec3(0.40, 0.52, 0.66), vec3(1.10, 1.04, 0.91), lit);
        float luma = dot(albedo, vec3(0.299, 0.587, 0.114));
        vec3 rich = mix(vec3(luma), albedo, 1.18);
        color = rich * light * mix(0.48, 1.04, ao) + rich * lanternGlow * 1.30;
    } else {
        // 08: Gizlet Handheld Crisp Cel (掌机清锐二阶赛璐璐: 干净二阶明暗 + 清晰主轮廓 + 极高小屏可读性)
        float sStep = smoothstep(0.36, 0.56, sunVis);
        float lit = smoothstep(0.04, 0.14, ndl) * sStep;
        vec3 light = mix(vec3(0.38, 0.52, 0.70), vec3(1.08, 1.05, 0.94), lit);
        float luma = dot(albedo, vec3(0.299, 0.587, 0.114));
        vec3 vivid = mix(vec3(luma), albedo, 1.16);
        color = vivid * light * mix(0.74, 1.0, ao) + vivid * lanternGlow * 0.90;
    }

    finalColor = vec4(color, 1.0);
}
"#;

pub const WATER_VS: &str = r#"
in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 lightVP;
out vec3 vWorldPos;
out vec2 vUv;
out float vLinDepth;
out vec4 vLightSpace;
void main() {
    vec4 wp = matModel * vec4(vertexPosition, 1.0);
    vWorldPos = wp.xyz;
    vUv = vertexTexCoord;
    vec4 cp = mvp * vec4(vertexPosition, 1.0);
    vLinDepth = clamp((cp.w - 1.0) / 36.0, 0.0, 1.0);
    vLightSpace = lightVP * wp;
    gl_Position = cp;
}
"#;

pub const WATER_FS: &str = r#"
in vec3 vWorldPos;
in vec2 vUv;
in float vLinDepth;
in vec4 vLightSpace;

uniform sampler2D uSceneColor;  // slot 0: Opaque scene color (for refracted submerged rocks & pond bed!)
uniform sampler2D uNormalDepth; // slot 1: G-buffer normal + linear depth
uniform sampler2D uShadow;      // slot 2: 2048x2048 directional shadow map
uniform sampler2D uShoreSdf;    // slot 3: 512x512 smooth analytic shore SDF (ZERO sawtooth shorelines!)
uniform vec4 uCamPos;
uniform vec4 uScreenSize;
uniform vec4 uParams;           // x = styleId
out vec4 finalColor;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}
float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2(1, 0)), f.x),
               mix(hash21(i + vec2(0, 1)), hash21(i + vec2(1, 1)), f.x), f.y);
}
float unpackDepth(vec4 c) {
    return dot(c.rgb, vec3(1.0, 1.0/255.0, 1.0/65025.0));
}
float sampleShadowWater() {
    vec3 proj = vLightSpace.xyz / vLightSpace.w;
    proj = proj * 0.5 + 0.5;
    if (proj.x < 0.002 || proj.x > 0.998 || proj.y < 0.002 || proj.y > 0.998) return 1.0;
    return (proj.z - 0.0022 <= unpackDepth(texture(uShadow, proj.xy))) ? 1.0 : 0.0;
}

void main() {
    int style = int(uParams.x + 0.5);
    float t = uCamPos.w;
    vec2 screenUV = gl_FragCoord.xy / uScreenSize.xy;
    vec2 wpXZ = vWorldPos.xz;

    // 1. WATERFALL & HOLLOW LOG TROUGH FLOW (UV.y > 0.55 after glTF V flip!)
    float uvY = 1.0 - vUv.y;
    if (uvY > 0.55) {
        float flowT = clamp((uvY - 0.65) / 0.35, 0.0, 1.0);
        // Layered silky anime waterfall streaks (like target render C & E!)
        float s1 = vnoise(vec2(vUv.x * 8.5, flowT * 10.0 - t * 3.6));
        float s2 = vnoise(vec2(vUv.x * 16.0 + 1.9, flowT * 18.0 - t * 5.2));
        float edgeFoam = smoothstep(0.22, 0.46, abs(vUv.x - 0.5)) * 0.78;
        float lipFoam  = (1.0 - smoothstep(0.0, 0.14, flowT)) * 0.82;
        float plunge   = smoothstep(0.76, 0.98, flowT) * 0.96;
        float streaks  = smoothstep(0.36, 0.72, s1 * 0.62 + s2 * 0.38) * 0.86;
        float foam = clamp(edgeFoam + lipFoam + plunge + streaks, 0.0, 1.0);
        // Feather waterfall bottom corners smoothly so it blends organically into plunge foam!
        float botFade = 1.0 - smoothstep(0.88, 1.0, flowT) * smoothstep(0.18, 0.48, abs(vUv.x - 0.5));
        vec3 baseW = (style == 5) ? vec3(0.38, 0.86, 0.90) : vec3(0.22, 0.78, 0.88);
        vec3 foamC = (style == 4) ? vec3(0.97, 0.98, 0.95) : vec3(0.96, 0.99, 1.00);
        finalColor = vec4(mix(baseW, foamC, (style == 7) ? step(0.42, foam) : foam), 0.94 * botFade);
        return;
    }

    // 2. SMOOTH ANALYTIC SHORE SDF + G-BUFFER WATER DEPTH!
    float tu = clamp((vWorldPos.x + 7.8) / 15.6, 0.005, 0.995);
    float tv = clamp(1.0 - (-vWorldPos.z + 6.0) / 12.2, 0.005, 0.995);
    vec2 sdfRG = (texture(uShoreSdf, vec2(tu, tv)).rg - 0.5) * 3.0;
    float shoreSdf = (vWorldPos.y > 0.60) ? sdfRG.g : sdfRG.r; // < 0 inside pond, ~0.08 at shoreline!

    float sceneLinDepth = texture(uNormalDepth, screenUV).a;
    float waterDepth = max(0.0, (sceneLinDepth - vLinDepth) * 36.0);

    // Gentle organic water ripples
    float n1 = vnoise(wpXZ * 1.85 + vec2(t * 0.22, -t * 0.16));
    float n2 = vnoise(wpXZ * 3.45 - vec2(t * 0.25, t * 0.20));
    vec2 slope = vec2(n1 - 0.5, n2 - 0.5) * 0.068;

    // Concentric anime ripples around blue water hero & waterfall plunge!
    vec2 dHero = wpXZ - vec2(-0.50, 1.38);
    float rHero = length(dHero);
    float heroWave = sin(rHero * 12.2 - t * 2.8) * exp(-rHero * 1.00) * smoothstep(0.28, 0.44, rHero);

    vec2 dPlunge = wpXZ - vec2(-1.02, 0.06);
    float rPlunge = length(dPlunge);
    float plungeWave = sin(rPlunge * 13.8 - t * 4.8) * exp(-rPlunge * 1.12);

    // Subtle refraction of submerged boulders & turquoise pond floor
    vec2 refractUV = clamp(screenUV + slope * 0.038 * smoothstep(0.0, 0.22, waterDepth), vec2(0.002), vec2(0.998));
    float refDepth = texture(uNormalDepth, refractUV).a;
    vec3 bedCol = (refDepth > vLinDepth) ? texture(uSceneColor, refractUV).rgb : texture(uSceneColor, screenUV).rgb;
    float sunVis = sampleShadowWater();

    // Per-style turquoise palette
    vec3 shallowCol = vec3(0.32, 0.85, 0.88);
    vec3 deepCol    = vec3(0.08, 0.52, 0.74);
    vec3 foamCol    = vec3(0.96, 0.99, 1.00);
    float clarity   = 0.76;
    if (style == 3)      { shallowCol = vec3(0.28, 0.86, 0.80); deepCol = vec3(0.07, 0.50, 0.66); }
    else if (style == 4) { shallowCol = vec3(0.38, 0.82, 0.86); deepCol = vec3(0.14, 0.54, 0.70); foamCol = vec3(0.97, 0.98, 0.94); }
    else if (style == 5) { shallowCol = vec3(0.46, 0.90, 0.90); deepCol = vec3(0.20, 0.64, 0.78); clarity = 0.82; }
    else if (style == 6) { shallowCol = vec3(0.30, 0.84, 0.88); deepCol = vec3(0.07, 0.48, 0.72); clarity = 0.84; }
    else if (style == 7) { shallowCol = vec3(0.26, 0.86, 0.92); deepCol = vec3(0.06, 0.48, 0.76); clarity = 0.68; }

    float depthFac = 1.0 - exp(-waterDepth * 1.15);
    vec3 waterBody = mix(shallowCol, deepCol, smoothstep(0.04, 0.86, depthFac));
    float bedVis = exp(-waterDepth * (1.32 - 0.56 * clarity));
    vec3 col = mix(waterBody, mix(bedCol, waterBody, 0.44), clamp(bedVis, 0.18, 0.84));

    // Painterly curved anime water light-pools / silky caustics (ZERO Voronoi webs!)
    float poolA = vnoise(vec2(wpXZ.x * 1.15 + n1 * 0.55, wpXZ.y * 2.35 - t * 0.12));
    float poolB = vnoise(vec2(wpXZ.x * 2.05 - n2 * 0.40, wpXZ.y * 3.85 + t * 0.08));
    float causticBand = smoothstep(0.56, 0.82, poolA * 0.62 + poolB * 0.38);
    float brightGlint = smoothstep(0.72, 0.90, poolA * 0.55 + poolB * 0.45);
    if (style == 7) {
        causticBand = step(0.48, causticBand) * 0.65;
        brightGlint = step(0.50, brightGlint) * 0.55;
    }
    col += vec3(0.20, 0.40, 0.42) * causticBand * mix(0.28, 0.95, sunVis) * 0.52;
    col += vec3(0.45, 0.62, 0.62) * brightGlint * mix(0.15, 0.90, sunVis) * 0.26;
    col *= mix(0.76, 1.0, sunVis);

    // 100% RAZOR-SMOOTH HAND-DRAWN THIN WHITE SHORELINE MENISCUS (ZERO sawtooth!)
    float wob = (n1 - 0.5) * 0.036;
    float shoreRibbon = smoothstep(-0.045, 0.035, shoreSdf + wob) * smoothstep(0.26, 0.075, shoreSdf + wob);
    float brokenWave = smoothstep(0.38, 0.68, n2);
    float innerRipple = smoothstep(-0.22, -0.17, shoreSdf + wob) * (1.0 - smoothstep(-0.15, -0.11, shoreSdf + wob)) * 0.42 * brokenWave;
    float insidePond = smoothstep(0.02, -0.12, shoreSdf);
    float objContact = (1.0 - smoothstep(0.008, 0.064, waterDepth + wob * 0.30)) * insidePond * 0.88;

    float heroFoam = smoothstep(0.36, 0.78, heroWave) * 0.68 * smoothstep(1.38, 0.34, rHero);
    float plungeFoam = smoothstep(0.76, 0.14, rPlunge) * smoothstep(0.20, 0.62, n2 + 0.40) * 0.94
                     + smoothstep(0.32, 0.72, plungeWave) * 0.72 * smoothstep(1.48, 0.24, rPlunge);

    float foam = clamp(shoreRibbon * 0.92 + innerRipple + objContact + heroFoam + plungeFoam, 0.0, 1.0);
    if (style == 7) foam = step(0.34, foam);

    col = mix(col, foamCol, foam);
    float alpha = clamp(smoothstep(0.0, 0.018, waterDepth) + foam * 0.96, 0.0, 1.0);
    finalColor = vec4(col, alpha);
}
"#;

pub const POST_VS: &str = r#"
in vec3 vertexPosition;
in vec2 vertexTexCoord;
out vec2 vUv;
void main() {
    vUv = vertexTexCoord;
    gl_Position = vec4(vertexPosition.xy, 0.0, 1.0);
}
"#;

pub const POST_FS: &str = r#"
in vec2 vUv;
uniform sampler2D uSceneColor;
uniform sampler2D uNormalDepth;
uniform vec4 uScreenSize;
uniform vec4 uParams;
out vec4 finalColor;

float hash21(vec2 p) {
    p = fract(p * vec2(127.1, 311.7));
    p += dot(p, p + 34.12);
    return fract(p.x * p.y);
}

void main() {
    int style = int(uParams.x + 0.5);
    vec2 texel = 1.0 / uScreenSize.xy;
    vec3 col = texture(uSceneColor, vUv).rgb;

    // Style 07: Artisan Miniature Diorama subtle tilt-shift focus framing
    if (style == 6) {
        float focusDist = abs(vUv.y - 0.50);
        float blurAmt = smoothstep(0.24, 0.50, focusDist) * 2.3;
        if (blurAmt > 0.05) {
            vec3 acc = col * 0.24;
            acc += texture(uSceneColor, vUv + vec2( blurAmt,  blurAmt) * texel).rgb * 0.14;
            acc += texture(uSceneColor, vUv + vec2(-blurAmt,  blurAmt) * texel).rgb * 0.14;
            acc += texture(uSceneColor, vUv + vec2( blurAmt, -blurAmt) * texel).rgb * 0.14;
            acc += texture(uSceneColor, vUv + vec2(-blurAmt, -blurAmt) * texel).rgb * 0.14;
            acc += texture(uSceneColor, vUv + vec2( blurAmt * 1.4, 0.0) * texel).rgb * 0.10;
            acc += texture(uSceneColor, vUv + vec2(-blurAmt * 1.4, 0.0) * texel).rgb * 0.10;
            col = acc;
        }
    }

    // Clean Hand-Drawn Silhouette + Subtle Normal-Crease Definition (Depth + Normal G-Buffer)
    float depthInk = 0.0;
    float normInk  = 0.0;
    vec3 inkCol    = vec3(0.20, 0.24, 0.27);
    float edgeRad  = 0.90;

    if (style == 0) {
        // Target Gouache Storybook: ultra-delicate warm-slate micro-silhouette (matches concept art clarity!)
        depthInk = 0.26; normInk = 0.08; inkCol = vec3(0.22, 0.26, 0.28); edgeRad = 0.85;
    } else if (style == 1) {
        // Ghibli Clean Ink Contour: crisp charcoal hand-drawn outline + bevel ridge ink!
        depthInk = 0.62; normInk = 0.24; inkCol = vec3(0.16, 0.19, 0.22); edgeRad = 1.00;
    } else if (style == 4) {
        // Watercolor Paper: soft sepia-brown ink pen line
        depthInk = 0.36; normInk = 0.12; inkCol = vec3(0.26, 0.22, 0.19); edgeRad = 0.90;
    } else if (style == 7) {
        // Gizlet Handheld Crisp Cel: crisp readable dark-slate silhouette contour
        depthInk = 0.68; normInk = 0.18; inkCol = vec3(0.14, 0.18, 0.24); edgeRad = 1.05;
    }

    if (depthInk > 0.01) {
        vec2 r = texel * edgeRad;
        vec4 gL = texture(uNormalDepth, vUv + vec2(-r.x, 0.0));
        vec4 gR = texture(uNormalDepth, vUv + vec2( r.x, 0.0));
        vec4 gU = texture(uNormalDepth, vUv + vec2(0.0,  r.y));
        vec4 gD = texture(uNormalDepth, vUv + vec2(0.0, -r.y));
        float dEdge = smoothstep(0.015, 0.048, abs(gL.a - gR.a) + abs(gU.a - gD.a));
        vec3 nL = gL.rgb * 2.0 - 1.0;
        vec3 nR = gR.rgb * 2.0 - 1.0;
        vec3 nU = gU.rgb * 2.0 - 1.0;
        vec3 nD = gD.rgb * 2.0 - 1.0;
        float nEdge = smoothstep(0.55, 1.15, length(nL - nR) + length(nU - nD));
        float line = clamp(dEdge * depthInk + nEdge * normInk, 0.0, 0.78);
        col = mix(col, inkCol, line);
    }

    // Style 05: Cold-press watercolor paper tactile grain
    if (style == 4) {
        col += (hash21(floor(gl_FragCoord.xy * 0.75)) - 0.5) * 0.036;
    }

    // Gentle storybook vignette + subtle ACES filmic rolloff
    vec2 centered = (vUv - 0.5) * vec2(1.0, 0.85);
    col *= 1.0 - 0.10 * smoothstep(0.48, 0.96, length(centered));
    vec3 a = col * (2.51 * col + 0.03);
    vec3 b = col * (2.43 * col + 0.59) + 0.14;
    col = mix(col, clamp(a / b, 0.0, 1.0), 0.28);
    finalColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#;
