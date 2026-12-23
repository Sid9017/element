// Studio Matte Gouache Storybook World Shader (Style 01 + 4-Band Alpine Biome & Snow/Ice):
// 1. ZERO specular on matte earth/grass/stone/snow; subtle cool crystalline sheen ONLY on WPE GlazeIce
// 2. Real 2048x2048 directional PCF soft shadows (`uShadow`) + warm sunlit planes + cool cerulean shadows
// 3. Silky anime curved light-pool water + hand-drawn white shoreline foam
// 4. Automatic altitude snow blanket (`snowMask`) & Glaze Ice highlights above +82m!
in vec3 world;
in vec3 pigment;
in float stream;
in vec3 wave;
in vec3 growth;
in vec3 surfNormal;
in float propAux;
in vec4 vLightSpace;

uniform sampler2D uShadow;
uniform sampler2D uTexMeadow;
uniform sampler2D uTexCliff;
uniform sampler2D uTexAlpine;
uniform sampler2D uTexSnowIce;
uniform sampler2D uTexWood;
uniform sampler2D uTexStone;
uniform vec4 player;
uniform vec4 forms;
uniform vec4 grid;
uniform vec4 view;
uniform vec4 mergeInfo;
uniform vec4 camPos;
uniform vec4 waterFlow;
uniform vec4 uLantern0;
uniform vec4 uLantern1;
uniform vec4 uCutout;
out vec4 finalColor;

const vec3 SUN_DIR = vec3(-0.56053, 0.74070, -0.37035);

// Dual-scale anti-tiling planar sampler so hand-painted gouache brushstrokes never repeat visibly!
vec3 sampleDualPlanar(sampler2D tex, vec2 uv) {
    vec3 a = texture(tex, uv).rgb;
    mat2 rot = mat2(0.80, -0.60, 0.60, 0.80);
    vec3 b = texture(tex, rot * uv * 0.47 + vec2(0.37, 0.71)).rgb;
    return mix(a, b, 0.34);
}

// Crisp triplanar hand-painted matte-gouache sampler (zero UV stretching on steep slopes & cliff walls!)
vec3 sampleTriplanar(sampler2D tex, vec3 pos, vec3 N, float scale) {
    vec3 w = pow(abs(N), vec3(4.0));
    w /= max(w.x + w.y + w.z, 0.0001);
    vec3 tx = texture(tex, pos.zy * scale).rgb;
    vec3 ty = sampleDualPlanar(tex, pos.xz * scale);
    vec3 tz = texture(tex, pos.xy * scale).rgb;
    return tx * w.x + ty * w.y + tz * w.z;
}

float hash(vec2 p) {
    vec3 q = fract(p.xyx * vec3(.1031, .1030, .0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3. - 2. * f);
    return mix(mix(hash(i), hash(i + vec2(1., 0.)), f.x),
               mix(hash(i + vec2(0., 1.)), hash(i + vec2(1., 1.)), f.x), f.y);
}

float fbm(vec2 p) {
    return noise(p) * 0.62 + noise(p * 2.13 + vec2(3.1, 1.7)) * 0.28 + noise(p * 4.27 - vec2(1.4, 2.9)) * 0.10;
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

float sampleShadowWater() {
    vec3 proj = vLightSpace.xyz / vLightSpace.w;
    proj = proj * 0.5 + 0.5;
    if (proj.x < 0.004 || proj.x > 0.996 || proj.y < 0.004 || proj.y > 0.996 || proj.z > 0.999) {
        return 1.0;
    }
    return (proj.z - 0.0022 <= unpackDepth(texture(uShadow, proj.xy))) ? 1.0 : 0.0;
}

vec3 computeLanternGlow(vec3 pos, bool isBlade, float tipFactor, float t) {
    if (uLantern0.w <= 0.01 && uLantern1.w <= 0.01) {
        return vec3(0.0);
    }
    vec3 glow = vec3(0.0);
    float flicker = 0.92 + 0.08 * sin(t * 5.2 + pos.x * 0.9);
    float bladeBoost = isBlade ? mix(0.85, 2.35, smoothstep(0.15, 0.90, tipFactor)) : 1.0;
    float reach = isBlade ? 5.2 : 4.4;
    if (uLantern0.w > 0.01) {
        float d0 = length(pos - uLantern0.xyz);
        if (d0 < reach) {
            float g0 = exp(-d0 * (isBlade ? 0.65 : 0.88)) * (1.0 - smoothstep(0.1, reach, d0)) * uLantern0.w;
            glow += vec3(1.00, 0.66, 0.18) * (g0 * 0.62 * bladeBoost * flicker);
        }
    }
    if (uLantern1.w > 0.01) {
        float d1 = length(pos - uLantern1.xyz);
        if (d1 < reach) {
            float g1 = exp(-d1 * (isBlade ? 0.65 : 0.88)) * (1.0 - smoothstep(0.1, reach, d1)) * uLantern1.w;
            glow += vec3(1.00, 0.66, 0.18) * (g1 * 0.54 * bladeBoost * flicker);
        }
    }
    return glow;
}

vec3 creek(vec2 p, float t, float depth) {
    float isUpper = step(8.0, world.y);
    float isSanctuary = step(-0.10, world.y) * (1.0 - step(0.40, world.y));
    float riverFlow = mix(clamp(waterFlow.x, 0.12, 1.0), 0.72, isUpper);
    riverFlow = mix(riverFlow, 0.35, isSanctuary);
    float sunVis = sampleShadowWater();

    float n1 = noise(p * 1.85 + vec2(t * 0.22, -t * 0.16));
    float n2 = noise(p * 3.45 - vec2(t * 0.25, t * 0.20));
    vec2 refractP = p + vec2(n1 - 0.5, n2 - 0.5) * 0.14;

    vec3 shallowCol = vec3(0.32, 0.85, 0.88);
    vec3 deepCol    = vec3(0.08, 0.52, 0.74);
    vec3 foamCol    = vec3(0.96, 0.99, 1.00);

    float depthFac = 1.0 - exp(-depth * 0.95);
    vec3 waterBody = mix(shallowCol, deepCol, smoothstep(0.04, 0.86, depthFac));

    float bedN = noise(refractP * 2.2) * 0.65 + noise(refractP * 4.8) * 0.35;
    vec3 bedCol = mix(vec3(0.26, 0.68, 0.74), vec3(0.48, 0.84, 0.80), bedN);
    float bedVis = exp(-depth * 1.10);
    vec3 col = mix(waterBody, mix(bedCol, waterBody, 0.44), clamp(bedVis, 0.20, 0.82));
    col = mix(col, mix(vec3(0.38, 0.90, 0.94), vec3(0.68, 0.96, 0.99), 1.0 - smoothstep(0.0, 0.55, depth)), isSanctuary * 0.52);

    float poolA = noise(vec2(p.x * 1.15 + n1 * 0.55, p.y * 2.35 - t * 0.12 * (0.4 + riverFlow)));
    float poolB = noise(vec2(p.x * 2.05 - n2 * 0.40, p.y * 3.85 + t * 0.08 * (0.4 + riverFlow)));
    float causticBand = smoothstep(0.56, 0.82, poolA * 0.62 + poolB * 0.38);
    float brightGlint = smoothstep(0.72, 0.90, poolA * 0.55 + poolB * 0.45);
    col += vec3(0.20, 0.40, 0.42) * causticBand * mix(0.32, 0.95, sunVis) * 0.50;
    col += vec3(0.45, 0.62, 0.62) * brightGlint * mix(0.18, 0.88, sunVis) * 0.24;
    col *= mix(0.76, 1.0, sunVis);

    float wob = (n1 - 0.5) * 0.055 + wave.z * 0.28;
    float edgeD = depth + wob;
    float edgeFw = clamp(fwidth(edgeD) * 1.3, 0.010, 0.036);
    float shoreRibbon = 1.0 - smoothstep(0.014, 0.052 + edgeFw, abs(edgeD - 0.065));
    float brokenWave = smoothstep(0.38, 0.68, n2);
    float innerRipple = (1.0 - smoothstep(0.012, 0.045, abs(edgeD - 0.22))) * 0.42 * brokenWave;
    float foam = clamp(shoreRibbon * 0.92 + innerRipple, 0.0, 1.0);

    float m = mergeInfo.x;
    if (m > 0.001) {
        vec2 delta = p - player.xy;
        float dist = length(delta);
        float r = max(0.18, mergeInfo.w);
        float spd = length(mergeInfo.yz);
        float underSkirt = 1.0 - smoothstep(0.40 * r, 1.12 * r, dist);
        foam *= mix(1.0, 0.15, underSkirt * m);
        float heroWave = sin(dist * 12.2 - t * 2.8) * exp(-dist * 1.05) * smoothstep(0.24, 0.40, dist);
        foam += smoothstep(0.38, 0.78, heroWave) * 0.56 * smoothstep(1.45, 0.30, dist) * m;
        if (spd > 0.25) {
            vec2 fwd = mergeInfo.yz / spd;
            float along = dot(delta, fwd);
            float across = abs(dot(delta, vec2(-fwd.y, fwd.x)));
            float arm = abs(across - (-along * 0.44 + r * 0.56));
            float vWake = smoothstep(-0.04, -0.18, along) * smoothstep(-2.1 * r, -0.22 * r, along)
                        * (1.0 - smoothstep(0.015, 0.095, arm)) * smoothstep(0.35, 0.75, n2 + 0.2);
            foam += vWake * m * clamp((spd - 0.22) * 0.26, 0.0, 0.58);
        }
    }
    return mix(col, foamCol, clamp(foam, 0.0, 1.0));
}

vec3 shadeGouacheProp(vec3 baseCol, float matId, float aux, vec3 N, vec3 pos, float t, float shadow, vec3 lanternGlow) {
    vec3 L = SUN_DIR;
    vec3 V = normalize(camPos.xyz - pos);
    float ndl = dot(N, L);
    float ndv = clamp(dot(N, V), 0.0, 1.0);

    if (matId < -0.225 && matId > -0.275) {
        float pulse = 0.90 + 0.10 * sin(t * 2.8 + pos.x * 1.3 + pos.z * 0.9);
        vec3 core = mix(vec3(1.00, 0.52, 0.10), vec3(1.00, 0.94, 0.64), smoothstep(0.15, 0.85, ndv));
        return core * (1.14 * pulse);
    }

    float lit = smoothstep(-0.14, 0.30, ndl) * shadow;
    float topSun = smoothstep(0.48, 0.84, ndl) * shadow;
    vec3 lightCol = mix(vec3(0.42, 0.58, 0.72), vec3(1.02, 0.99, 0.91), lit);
    lightCol = mix(lightCol, vec3(1.12, 1.08, 0.95), topSun * 0.28);

    // High-altitude snow dusting automatically caps stone & pine props above +82m!
    float snowCap = smoothstep(80.0, 92.0, pos.y) * smoothstep(0.45, 0.82, N.y);

    if (matId > -0.225) {
        vec3 stoneTex = sampleTriplanar(uTexStone, pos, N, 0.24);
        vec3 snowTex = sampleTriplanar(uTexSnowIce, pos, N, 0.18);
        vec3 stone = mix(stoneTex, stoneTex * baseCol * 1.42, 0.38);
        float mossNoise = fbm(pos.xz * 1.65 + vec2(4.2, -2.7));
        float mossMask = smoothstep(0.62, 0.90, N.y + (mossNoise - 0.50) * 0.42)
                       * smoothstep(0.36, 0.78, mossNoise)
                       * (1.0 - smoothstep(65.0, 84.0, pos.y));
        vec3 meadowTex = sampleDualPlanar(uTexMeadow, pos.xz * 0.22);
        stone = mix(stone, meadowTex * vec3(0.95, 1.04, 0.85), mossMask * 0.62);
        stone = mix(stone, snowTex, snowCap * 0.94);
        float ao = mix(0.68, 1.0, clamp(aux, 0.0, 1.0));
        return stone * lightCol * ao + stone * lanternGlow;
    }

    if (matId > -0.35) {
        vec3 woodTex = sampleTriplanar(uTexWood, pos, N, 0.22);
        vec3 snowTex = sampleTriplanar(uTexSnowIce, pos, N, 0.18);
        vec3 bark = mix(woodTex, woodTex * baseCol * 1.55, 0.34);
        bark = mix(bark, snowTex, snowCap * 0.88);
        float ao = mix(0.62, 1.0, clamp(aux, 0.0, 1.0));
        return bark * lightCol * ao + bark * lanternGlow;
    }

    vec3 brushTex = sampleTriplanar(uTexMeadow, pos, N, 0.36);
    vec3 snowBrush = sampleTriplanar(uTexSnowIce, pos, N, 0.24);
    float leafDapple = fbm(pos.xz * 2.1 + vec2(pos.y * 1.6, -pos.y * 1.3));
    vec3 paintedBase = mix(baseCol, brushTex * (baseCol * 1.65 + vec3(0.14)), 0.56);
    vec3 deepCanopy = paintedBase * vec3(0.46, 0.66, 0.68);
    vec3 midCanopy = paintedBase * mix(vec3(0.92, 0.98, 0.84), vec3(1.10, 1.12, 0.88), leafDapple);
    vec3 sunLeaf = mix(paintedBase * vec3(1.16, 1.20, 0.82), vec3(0.76, 0.90, 0.38), 0.30);
    float cLit = smoothstep(-0.20, 0.34, ndl + (leafDapple - 0.5) * 0.20) * mix(0.45, 1.0, shadow);
    float cTop = smoothstep(0.36, 0.80, ndl + N.y * 0.22) * shadow;
    vec3 col = mix(deepCanopy, midCanopy, cLit);
    col = mix(col, sunLeaf, cTop * 0.44);
    float leafSnow = smoothstep(82.0, 96.0, pos.y) * smoothstep(0.56, 0.88, N.y);
    col = mix(col, snowBrush, leafSnow * 0.72);
    float crownAO = mix(0.74, 1.02, clamp(aux, 0.0, 1.0));
    return col * crownAO + col * lanternGlow;
}

float foregroundLens(vec3 pos) {
    if (uCutout.x < 0.5 || uCutout.w <= 0.004 || stream > 0.0) {
        return 0.0;
    }
    vec3 heroCenter = vec3(player.x, uCutout.y, player.y);
    vec3 toHero = heroCenter - camPos.xyz;
    float heroDist = length(toHero);
    vec3 rayDir = toHero / max(heroDist, 0.001);
    vec3 toFrag = pos - camPos.xyz;
    float along = dot(toFrag, rayDir);
    float inFront = (1.0 - smoothstep(heroDist - 0.90, heroDist - 0.20, along)) * smoothstep(0.5, 1.8, along);
    if (inFront <= 0.001) {
        return 0.0;
    }
    float aboveBase = smoothstep(uCutout.z - 0.02, uCutout.z + 0.42, pos.y);
    if (aboveBase <= 0.001) {
        return 0.0;
    }
    vec3 camRight = normalize(cross(rayDir, vec3(0.0, 1.0, 0.0)));
    vec3 camUp = cross(camRight, rayDir);
    vec3 perpVec = toFrag - rayDir * along;
    float dx = dot(perpVec, camRight);
    float dy = dot(perpVec, camUp);
    float ellip = length(vec2(dx / 2.35, (dy - 0.55) / 1.85));
    float radial = 1.0 - smoothstep(0.52, 1.0, ellip);
    float aboveHeroFeetScreen = smoothstep(-0.42, -0.05, dy);
    return radial * aboveHeroFeetScreen * inFront * aboveBase * uCutout.w;
}

void main() {
    float lens = foregroundLens(world);
    if (uCutout.x > 0.5 && uCutout.x < 1.5 && lens > 0.004) {
        discard;
    }
    if (uCutout.x > 1.5 && lens <= 0.004) {
        discard;
    }
    vec2 p = world.xz;
    float t = player.w;
    vec3 color = pigment;
    bool isProp = stream < -0.12 && stream > -0.48;
    bool isIce = stream < -0.025 && stream > -0.08;
    bool isBlade = stream < -0.5;
    bool isFlower = stream < -1.25 && stream > -1.75;
    bool isPampas = stream < -1.75;
    vec3 N = isBlade ? vec3(0.0, 1.0, 0.0) : normalize(surfNormal);
    vec3 lanternGlow = computeLanternGlow(world, isBlade, propAux, t);

    if (stream > 0.) {
        color = creek(p, t, stream - 1.);
    } else if (isProp) {
        float shadow = sampleShadow(N, SUN_DIR);
        color = shadeGouacheProp(pigment, stream, propAux, N, world, t, shadow, lanternGlow);
    } else {
        float shadow = isBlade ? sampleShadowWater() : sampleShadow(N, SUN_DIR);
        vec2 q = p + vec2(.08 * sin(t * .28 + p.y * 0.42), .05 * cos(t * .36 + p.x * 0.42));
        float dapple = smoothstep(.62, .94, noise(q * .32)) * .34 * (1.0 - smoothstep(56.0, 82.0, world.y));
        float sunVis = shadow * (1.0 - dapple * 0.52);

        float waveCrest = isBlade ? wave.x : (sin(dot(p, vec2(-0.19, -0.14)) - t * 0.14) * 0.5 + 0.5);
        float bandMid = smoothstep(0.45, 0.85, waveCrest);
        float bandBright = smoothstep(0.68, 0.96, waveCrest);

        float ndl = dot(N, SUN_DIR);
        float lit = smoothstep(-0.14, 0.30, ndl) * sunVis;
        float topSun = smoothstep(0.48, 0.84, ndl) * sunVis;
        float alpineCool = smoothstep(72.0, 96.0, world.y);
        vec3 shadowTint = isPampas
            ? vec3(0.54, 0.64, 0.62)
            : mix(vec3(0.46, 0.63, 0.74), vec3(0.72, 0.82, 0.93), alpineCool);
        vec3 gLight = mix(shadowTint, mix(vec3(1.01, 0.99, 0.91), vec3(1.00, 1.02, 1.05), alpineCool), lit);
        gLight = mix(gLight, vec3(1.06, 1.06, 1.02), topSun * 0.16);

        if (isPampas) {
            float plume = smoothstep(0.48, 0.72, propAux);
            vec3 baseLit = pigment * gLight * 0.95;
            vec3 backlitGold = vec3(0.98, 0.94, 0.80) * plume * (0.03 + 0.05 * bandMid) * sunVis;
            color = baseLit + backlitGold + pigment * lanternGlow;
        } else if (isFlower) {
            color = pigment * gLight + pigment * lanternGlow;
        } else if (isBlade) {
            float tipMask = smoothstep(0.22, 0.90, propAux);
            float rootAO = mix(0.92, 1.02, propAux);
            vec3 baseEmerald = pigment * gLight * rootAO;
            vec3 celMidCol = mix(baseEmerald, vec3(0.46, 0.78, 0.32), 0.28);
            vec3 celCrestCol = mix(baseEmerald, vec3(0.58, 0.84, 0.38), 0.30);
            vec3 windLit = mix(baseEmerald, celMidCol, bandMid * tipMask * sunVis * 0.28);
            windLit = mix(windLit, celCrestCol, bandBright * tipMask * sunVis * 0.20);
            color = windLit + pigment * lanternGlow;
        } else if (isIce) {
            // WPE GlazeIce: hand-painted matte-gouache glacial ice strokes + crisp translucent rim!
            vec3 V = normalize(camPos.xyz - world);
            float fresnel = pow(1.0 - max(dot(N, V), 0.0), 2.4);
            vec3 iceTex = sampleTriplanar(uTexSnowIce, world, N, 0.16);
            vec3 iceCol = mix(iceTex * vec3(0.84, 0.98, 1.04), vec3(0.72, 0.92, 0.99), 0.26);
            color = iceCol * gLight + vec3(0.24, 0.36, 0.42) * fresnel * sunVis + iceCol * lanternGlow;
        } else {
            // Full Hand-Painted Matte-Gouache Triplanar Terrain:
            //   - Flat valley/forest -> hand-painted meadow turf (`uTexMeadow`)
            //   - Alpine Gold Ridge (56..86m) & NW Silvergrass -> hand-painted golden highland turf (`uTexAlpine`)
            //   - EVERY sloped hillside & cliff bank (N.y < 0.90) -> full triplanar layered mossy cliff strata (`uTexCliff`)!
            //   - High-altitude snow/ice (>= 80m) -> hand-painted snowdrifts & glacial ice (`uTexSnowIce`)!
            vec3 meadowTex = sampleDualPlanar(uTexMeadow, p * 0.13);
            vec3 alpineTex = sampleDualPlanar(uTexAlpine, p * 0.13);
            vec3 cliffTex  = sampleTriplanar(uTexCliff, world, N, 0.14);
            vec3 snowTex   = sampleTriplanar(uTexSnowIce, world, N, 0.11);

            float nwGold = smoothstep(-18.0, -48.0, world.x) * smoothstep(-36.0, -68.0, world.z) * (1.0 - smoothstep(26.0, 38.0, world.y));
            float alpineBand = max(smoothstep(48.0, 62.0, world.y), nwGold * 0.62);
            float mistCool = smoothstep(22.0, 34.0, world.y) * (1.0 - smoothstep(50.0, 62.0, world.y));
            vec3 flatTex = mix(meadowTex, alpineTex, alpineBand);
            flatTex = mix(flatTex, flatTex * vec3(0.78, 0.92, 0.88), mistCool * 0.45);
            // Gently harmonize painted texture with biome & dirt-path vertex color while preserving full brushstroke detail!
            vec3 groundPig = mix(flatTex, flatTex * (pigment * 1.48 + vec3(0.18)), 0.36);

            // Triplanar hand-painted mossy cliff strata on EVERY slope & cliff wall (eliminates flat bare slopes!)
            float strataNoise = noise(p * 0.35 + vec2(world.y * 0.25, -world.y * 0.18));
            float cliffMask = smoothstep(0.92, 0.68, N.y + (strataNoise - 0.5) * 0.08);
            vec3 rockTinted = mix(cliffTex, cliffTex * vec3(0.82, 0.89, 0.98), smoothstep(56.0, 88.0, world.y) * 0.52);
            groundPig = mix(groundPig, rockTinted, cliffMask);

            // High-altitude hand-painted snow blanket & pale-cyan glacial ice veins
            float snowNoise = noise(p * 0.55) * 0.55 + noise(p * 1.9) * 0.45;
            float snowMask = smoothstep(80.0, 92.0, world.y + (snowNoise - 0.5) * 5.0)
                           * smoothstep(0.42, 0.78, N.y + (snowNoise - 0.45) * 0.25);
            float iceVein = smoothstep(93.0, 102.0, world.y) * smoothstep(0.62, 0.86, sin(p.x * 0.22 + p.y * 0.19) * 0.5 + 0.5);
            groundPig = mix(groundPig, snowTex, snowMask);
            groundPig = mix(groundPig, mix(snowTex, vec3(0.74, 0.92, 0.99), 0.38), iceVein * 0.55);

            vec3 baseGround = groundPig * gLight;
            float flatGrass = smoothstep(0.84, 0.96, N.y) * (1.0 - snowMask) * (1.0 - smoothstep(50.0, 68.0, world.y));
            vec3 subtleWave = mix(baseGround, baseGround * vec3(1.06, 1.12, 0.96), bandMid * flatGrass * sunVis * 0.22);
            color = subtleWave + groundPig * lanternGlow;
        }
    }

    if (stream < 0. && !isProp) {
        if (growth.z > 0.005) {
            color = mix(color, color * vec3(.57, .83, .96), growth.z * .66);
        }
        if (growth.x > 0.005 || growth.y > 0.005) {
            float ash = noise(p * 3.8) * .75 + noise(p * 8.5) * .25;
            float fibre = isBlade ? .50 + .6 * pigment.g : 1.0;
            color = mix(color, (vec3(.12, .093, .086) + vec3(.22, .17, .14) * ash) * fibre, smoothstep(.0, .91, growth.x));
            float ember = smoothstep(.40, .98, growth.y) * (.22 + .78 * ash);
            ember += smoothstep(.12, .6, growth.y) * smoothstep(.56, .84, ash) * growth.x;
            color += vec3(1., .20, .025) * ember;
        }
    }

    vec2 delta = p - player.xy;
    float h = player.z;
    float r = grid.z;
    float contact = (1. - smoothstep(.19, 1.13, length(delta) / r)) * (1. - smoothstep(.0, .53, h));
    vec2 offset = delta - vec2(.41, .24) * (r + h);
    float hShadow = 1. - smoothstep(.57, 1.18 + h * .3, length(offset * vec2(.88, 1.)) / r);
    float occlude = max(contact * .82, hShadow * .58 / (1. + .65 * h)) * (1. - smoothstep(.35, .7, world.y - grid.w - h));
    if (stream > 0.) {
        occlude *= (1.0 - mergeInfo.x * 0.97);
    }
    if (stream < -0.225 && stream > -0.275) {
        occlude = 0.0;
    }
    color = mix(color, color * vec3(.34, .48, .64), occlude);
    color += vec3(.38, .11, .025) * forms.z * (1. - smoothstep(.0, 2.23 * r, length(delta))) / (1. + h);

    // Wide alpine horizon haze so the +116m snow summit gleams in soft Ghibli cerulean mist!
    float distFromTarget = length(world.xz - view.xy);
    float haze = smoothstep(58.0, 230.0, distFromTarget) * 0.40;
    vec3 mistCol = mix(vec3(0.70, 0.87, 0.86), vec3(0.80, 0.90, 0.96), smoothstep(45.0, 100.0, world.y));
    color = mix(color, mistCol, haze);
    float outAlpha = (uCutout.x > 1.5) ? mix(1.0, 0.24, lens) : 1.0;
    finalColor = vec4(color, outAlpha);
}
