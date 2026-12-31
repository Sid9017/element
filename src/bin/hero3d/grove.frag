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
in float foot;
in vec4 vLightSpace;

uniform WHOLE sampler2D uShadow;
uniform sampler2D uTexMeadow;
uniform sampler2D uTexCliff;
uniform sampler2D uTexSnowIce;
uniform sampler2D uTexWood;
uniform sampler2D uTexStone;
uniform sampler2D uCarpet; // the blades of the meadow as the camera sees them on level ground: height, lightness
uniform sampler2D uPlots;  // its patches: tone, tallness, raggedness, flowers
uniform vec4 player;
uniform vec4 forms;
uniform vec4 grid;
uniform vec4 view;
uniform vec4 mergeInfo;
uniform vec4 camPos;
uniform vec4 waterFlow;
uniform vec4 uLantern0;
uniform vec4 uLantern1;
out vec4 finalColor;

const vec3 SUN_DIR = vec3(-0.56053, 0.74070, -0.37035);
const float SHADOW_WIDTH = 36.0; // metres the shadow map covers: twice SHADOW_EXTENT in gouache.rs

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

#ifdef LITE
uniform sampler2D uNoise; // random values, one per whole number

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3. - 2. * f);
    return texture(uNoise, (i + f + 0.5) / 256.0).r;
}
#else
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
#endif

float fbm(vec2 p) {
    return noise(p) * 0.62 + noise(p * 2.13 + vec2(3.1, 1.7)) * 0.28 + noise(p * 4.27 - vec2(1.4, 2.9)) * 0.10;
}

float unpackDepth(vec4 c) {
    return dot(c.rgb, vec3(1.0, 1.0 / 255.0, 1.0 / 65025.0));
}

// How much of the sun gets here, `0..1`, with soft edges. `aside` = metres by which the shadow is moved in the light's view
float softShadow(float bias, vec2 aside) {
    vec3 proj = vLightSpace.xyz / vLightSpace.w;
    proj = proj * 0.5 + 0.5;
    if (proj.x < 0.004 || proj.x > 0.996 || proj.y < 0.004 || proj.y > 0.996 || proj.z > 0.999) {
        return 1.0;
    }
    proj.xy += aside / SHADOW_WIDTH;
    vec2 texel = 1.55 / vec2(textureSize(uShadow, 0));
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

float sampleShadow(vec3 N, vec3 L) {
    return softShadow(max(0.0026 * (1.0 - max(dot(N, L), 0.0)), 0.00095), vec2(0.0));
}

vec3 computeLanternGlow(vec3 pos, float t) {
    if (uLantern0.w <= 0.01 && uLantern1.w <= 0.01) {
        return vec3(0.0);
    }
    vec3 glow = vec3(0.0);
    float flicker = 0.92 + 0.08 * sin(t * 5.2 + pos.x * 0.9);
    float reach = 4.4;
    if (uLantern0.w > 0.01) {
        float d0 = length(pos - uLantern0.xyz);
        if (d0 < reach) {
            float g0 = exp(-d0 * 0.88) * (1.0 - smoothstep(0.1, reach, d0)) * uLantern0.w;
            glow += vec3(1.00, 0.66, 0.18) * (g0 * 0.62 * flicker);
        }
    }
    if (uLantern1.w > 0.01) {
        float d1 = length(pos - uLantern1.xyz);
        if (d1 < reach) {
            float g1 = exp(-d1 * 0.88) * (1.0 - smoothstep(0.1, reach, d1)) * uLantern1.w;
            glow += vec3(1.00, 0.66, 0.18) * (g1 * 0.54 * flicker);
        }
    }
    return glow;
}

// A random value for the whole number `i`
float chance(vec2 i) {
#ifdef LITE
    return texture(uNoise, (i + 0.5) / 256.0).r;
#else
    return hash(i);
#endif
}

// What lies at the edge of a brook and on its bed: silt, or the stone of a cave (`stone` = 1), with pebbles in it. `strewn` = which
// share of the places for a pebble has one.
vec3 shoreBed(vec2 p, float stone, float strewn) {
    float grain = noise(p * 2.7) * 0.6 + noise(p * 9.0) * 0.4;
    vec3 bed = mix(mix(vec3(0.50, 0.41, 0.29), vec3(0.68, 0.57, 0.41), grain), mix(vec3(0.38, 0.41, 0.46), vec3(0.58, 0.59, 0.59), grain), stone);
    vec2 q = p * 2.9 + vec2(noise(p * 1.3), noise(p * 1.3 + 7.0)) * 0.5;
    vec2 cell = floor(q);
    float near = 1.0;
    float which = 0.0;
    for (int k = 0; k < 9; k++) {
        vec2 o = cell + vec2(float(k % 3) - 1.0, float(k / 3) - 1.0);
        float r = chance(o + 41.0);
        if (r > strewn) {
            continue;
        }
        float a = chance(o + 97.0), b = chance(o + 153.0);
        vec2 away = q - o - 0.5 - (vec2(a, b) - 0.5) * 0.55;
        // None is round, and each lies its own way.
        away = vec2(away.x + (b - 0.5) * away.y, away.y * (1.05 + 0.5 * a));
        float d = length(away) / (0.17 + 0.27 * fract(r * 13.7 + b));
        if (d < near) {
            near = d;
            which = fract(a * 7.0 + b);
        }
    }
    if (near < 1.0) {
        vec3 pebble = mix(mix(vec3(0.47, 0.49, 0.50), vec3(0.76, 0.72, 0.64), which), mix(vec3(0.36, 0.40, 0.46), vec3(0.62, 0.63, 0.63), which), stone);
        pebble *= 1.10 - 0.42 * near * near;
        bed = mix(pebble, bed * 0.70, smoothstep(0.82, 1.0, near));
    }
    return bed;
}

// How bright the pattern of the water is at `q`, drawn out along its run.
float ripples(vec2 q, vec2 along) {
    return noise(q * 3.4) * 0.36 + noise((q + along * 0.17) * 3.4) * 0.32 + noise((q - along * 0.17) * 3.4) * 0.32;
}

vec3 creek(vec2 p, float t, float depth) {
    float level = world.y - wave.z; // where the water would stand without its waves
    float isUpper = step(8.0, level);
    float isSanctuary = step(-0.10, level) * (1.0 - step(0.40, level));
    float riverFlow = mix(clamp(waterFlow.x, 0.12, 1.0), 0.72, isUpper);
    riverFlow = mix(riverFlow, 0.35, isSanctuary);

    // Water in a bed with a slope carries its pattern along: `wpe::runs`. All other water comes in white.
    vec2 from = p;
    if (pigment.b < 0.6) {
        from -= (pigment.rg * 2.0 - 1.0) * (pigment.b * 4.0 * t);
    }
    float n1 = noise(from * 1.85 + vec2(t * 0.22, -t * 0.16));
    float n2 = noise(from * 3.45 - vec2(t * 0.25, t * 0.20));
    float sunVis = softShadow(0.0022, vec2(n1 - 0.5, n2 - 0.5) * 0.12); // the edge of a shadow sways on the waves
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

    float poolA = noise(vec2(from.x * 1.15 + n1 * 0.55, from.y * 2.35 - t * 0.12 * (0.4 + riverFlow)));
    float poolB = noise(vec2(from.x * 2.05 - n2 * 0.40, from.y * 3.85 + t * 0.08 * (0.4 + riverFlow)));
    float causticBand = smoothstep(0.56, 0.82, poolA * 0.62 + poolB * 0.38);
    float brightGlint = smoothstep(0.72, 0.90, poolA * 0.55 + poolB * 0.45);
    col += vec3(0.20, 0.40, 0.42) * causticBand * mix(0.32, 0.95, sunVis) * 0.50;
    col += vec3(0.45, 0.62, 0.62) * brightGlint * mix(0.18, 0.88, sunVis) * 0.24;
    col *= mix(0.76, 1.0, sunVis);

    float wob = (n1 - 0.5) * 0.055 + wave.z * 0.28;
    float edgeD = depth + wob;
    if (edgeD < 0.0 && propAux < 0.5) {
        discard; // past the shoreline
    }
    float edgeFw = clamp(fwidth(edgeD) * 1.3, 0.010, 0.036);
    float shoreRibbon = 1.0 - smoothstep(0.014, 0.052 + edgeFw, abs(edgeD - 0.065));
    float brokenWave = smoothstep(0.38, 0.68, n2);
    float innerRipple = (1.0 - smoothstep(0.012, 0.045, abs(edgeD - 0.22))) * 0.42 * brokenWave;
    float foam = clamp(shoreRibbon * 0.92 + innerRipple, 0.0, 1.0);

    if (propAux > 0.5) {
        // A brook of the gorge. Where it is shallow one looks onto its bed, so that it has no edge of its own: it only gets
        // deeper. The pattern on it is carried along in two layers that take turns, each before it is drawn out too far.
        float stone = step(1.5, propAux);
        float d = depth + (noise(p * 2.3 + vec2(t * 0.10, -t * 0.07)) - 0.5) * 0.07 + (noise(p * 7.0) - 0.5) * 0.03 + wave.z * 0.28;
        if (d < 0.0) {
            discard;
        }
        vec2 run = (pigment.rg * 2.0 - 1.0) * (pigment.b * 4.0);
        float pace = length(run);
        vec2 along = run / max(pace, 0.05);
        float a = fract(t / 2.4), b = fract(a + 0.5);
        float light = mix(ripples(p - run * (a * 2.4), along), ripples(p - run * (b * 2.4) + 5.3, along), abs(2.0 * a - 1.0));
        float swell = noise(p * 1.1 + vec2(t * 0.16, t * 0.11));
        vec3 bed = shoreBed(p + (vec2(light, swell) - 0.5) * 0.10, stone, 0.62) * vec3(0.60, 0.74, 0.76);
        vec3 body = mix(vec3(0.36, 0.82, 0.82), vec3(0.17, 0.67, 0.78), smoothstep(0.08, 0.60, d + (swell - 0.5) * 0.24));
        col = mix(bed, body, min(1.0 - exp(-d * 4.6), 0.93));
        // Broad soft light, and in it a few fine glints
        col += vec3(0.10, 0.17, 0.17) * (smoothstep(0.42, 0.80, light) - 0.35) * smoothstep(0.02, 0.20, d) * mix(0.35, 1.0, sunVis);
        col += vec3(0.26, 0.32, 0.30) * smoothstep(0.66, 0.78, light) * smoothstep(0.50, 0.70, noise(p * 4.3 + vec2(-t * 0.31, t * 0.22))) * mix(0.25, 0.8, sunVis);
        col *= mix(0.74, 1.0, sunVis);
        // Foam only here and there: a thin hem where the water laps at its shore, and strands where it runs.
        float laps = smoothstep(0.52, 0.74, noise(p * 1.25 + vec2(-t * 0.13, t * 0.09)));
        // The hem is as wide where the bed falls off gently as where it is steep.
        float grade = length(vec2(dFdx(d), dFdy(d))) / max(length(vec4(dFdx(p), dFdy(p))), 1e-4);
        foam = (1.0 - smoothstep(0.012, 0.055, abs(d - 0.020) / max(grade, 0.10))) * laps * 0.62;
        foam += smoothstep(0.60, 0.86, light) * smoothstep(0.40, 0.70, swell) * smoothstep(0.12, 0.30, d) * smoothstep(0.10, 0.40, pace) * 0.36;
    }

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

    if (matId < -0.525) {
        // Cut stone: broad dry strokes over an even tone, no pattern of its own.
        float stroke = fbm(vec2(pos.x * 1.9 + pos.z * 0.7, pos.z * 3.4 - pos.x * 1.1) + pos.y * 1.7);
        float brush = dot(sampleDualPlanar(uTexSnowIce, pos.xz * 0.21), vec3(0.333));
        vec3 cut = baseCol * (0.86 + 0.20 * stroke) * (0.90 + 0.14 * brush);
        return cut * (lightCol * mix(0.62, 1.0, clamp(aux, 0.0, 1.0)) + lanternGlow);
    }
    if (matId < -0.45) {
        float grain = 0.90 + 0.20 * noise(pos.xz * 9.0 + pos.y * 7.0);
        return baseCol * grain * (lightCol * mix(0.66, 1.0, clamp(aux, 0.0, 1.0)) + lanternGlow);
    }

    // Moss settles on whatever lies open to the sky, in patches, up to the snow.
    float mossNoise = fbm(pos.xz * 1.65 + vec2(4.2, -2.7));
    float mossMask = smoothstep(0.62, 0.90, N.y + (mossNoise - 0.50) * 0.42)
                   * smoothstep(0.36, 0.78, mossNoise)
                   * (1.0 - smoothstep(65.0, 84.0, pos.y));
    vec3 moss = sampleDualPlanar(uTexMeadow, pos.xz * 0.22) * vec3(0.72, 0.76, 0.62);

    if (matId > -0.225) {
        vec3 stoneTex = sampleTriplanar(uTexStone, pos, N, 0.24);
        vec3 snowTex = sampleTriplanar(uTexSnowIce, pos, N, 0.18);
        vec3 stone = mix(stoneTex, stoneTex * baseCol * 1.42, 0.38);
        stone = mix(stone, moss, mossMask * 0.62);
        stone = mix(stone, snowTex, snowCap * 0.94);
        float ao = mix(0.68, 1.0, clamp(aux, 0.0, 1.0));
        return stone * lightCol * ao + stone * lanternGlow;
    }

    if (matId > -0.35) {
        vec3 woodTex = sampleTriplanar(uTexWood, pos, N, 0.22);
        vec3 snowTex = sampleTriplanar(uTexSnowIce, pos, N, 0.18);
        vec3 bark = mix(woodTex, woodTex * baseCol * 1.55, 0.34);
        bark = mix(bark, moss, mossMask * 0.70);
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

// Sun and sky on level ground, slopes and cliffs.
vec3 groundLight(vec3 N, float sunVis) {
    float ndl = dot(N, SUN_DIR);
    float lit = smoothstep(-0.14, 0.30, ndl) * sunVis;
    float topSun = smoothstep(0.48, 0.84, ndl) * sunVis;
    float alpineCool = smoothstep(72.0, 96.0, world.y);
    vec3 shadowTint = mix(vec3(0.54, 0.66, 0.69), vec3(0.72, 0.82, 0.93), alpineCool);
    vec3 gLight = mix(shadowTint, mix(vec3(1.01, 0.99, 0.91), vec3(1.00, 1.02, 1.05), alpineCool), lit);
    // Hollows and the feet of steps are darker, crests lighter: one sees at once where the ground rises.
    return mix(gLight, vec3(1.06, 1.06, 1.02), topSun * 0.16) * (1.0 - vec3(0.36, 0.30, 0.24) * wave.y + 0.18 * wave.z);
}

// The colour of the ground, from bottom to top: the painted blades of the meadow, trodden earth on the lanes,
// mossy strata on every slope and cliff, snow and glacial ice high up. `kind`: 0 meadow, 0.5 earth or snow, 1 rock.
vec3 groundPaint(vec3 N, out float kind) {
    vec2 p = world.xz;
    // A cliff is often one row of tall triangles whose corners all lie on level ground: there the paint
    // follows the slope of the triangle itself, or turf and earth would smear down its face.
    vec3 face = normalize(cross(dFdx(world), dFdy(world)));
    face = (face.y < 0.0) ? -face : face;
    float sheer = smoothstep(0.70, 0.46, face.y);
    float slopeY = mix(N.y, min(N.y, face.y), sheer);
    vec3 paintN = normalize(mix(N, face, sheer));
#ifdef BAKE
    // The strokes of the brush are added when the painting is shown: here everything has its mean colour.
    vec3 cliffTex = textureLod(uTexCliff, vec2(0.5), 20.0).rgb;
    vec3 snowTex = textureLod(uTexSnowIce, vec2(0.5), 20.0).rgb;
#else
    vec3 cliffTex  = sampleTriplanar(uTexCliff, world, paintN, 0.14);
    vec3 snowTex   = sampleTriplanar(uTexSnowIce, world, paintN, 0.11);
#endif

#ifdef BAKE
    vec3 groundPig = meadowPatch(pigment, texture(uPlots, p / PLOTS).r);
#else
    // Each blade in the paint has the tone of the spot it roots in, like the real ones above it.
    vec2 blade = texture(uCarpet, p / CARPET).rg;
    vec4 plot = texture(uPlots, (p + CAMERA_SIDE * (blade.x * CARPET_HEIGHT * 1.34)) / PLOTS);
    vec3 groundPig = meadowPatch(pigment, plot.r) * mix(0.88, 1.05, blade.x) * (0.95 + 0.09 * blade.y);
#endif

    // Trails: warm packed earth, pale and calm where feet go, darker and damp along the ragged rim of turf.
    float worn = propAux + (texture(uPlots, p / PLOTS).b - 0.5) * 0.46 + (noise(p * 5.3 + 7.1) - 0.5) * 0.20;
    float earthMask = smoothstep(0.38, 0.52, worn) * step(0.01, propAux) * (1.0 - smoothstep(66.0, 82.0, world.y));
    earthMask *= smoothstep(0.52, 0.72, slopeY);
    float grain = noise(p * 2.3) * 0.5 + noise(p * 6.1) * 0.3 + noise(p * 17.0) * 0.2;
#ifdef BAKE
    float brush = dot(textureLod(uTexMeadow, vec2(0.5), 20.0).rgb, vec3(0.333));
#else
    float brush = dot(sampleDualPlanar(uTexMeadow, p * 0.13), vec3(0.333));
#endif
    vec3 earth = mix(vec3(0.68, 0.52, 0.34), vec3(0.83, 0.67, 0.46), smoothstep(0.22, 0.74, grain)) * (0.80 + 0.44 * brush);
    earth *= mix(vec3(0.64, 0.58, 0.52), vec3(1.0), smoothstep(0.44, 0.82, worn));
    groundPig = mix(groundPig, earth, earthMask * 0.96);

    // Triplanar hand-painted mossy cliff strata on EVERY slope & cliff wall (eliminates flat bare slopes!)
    float strataNoise = noise(p * 0.35 + vec2(world.y * 0.25, -world.y * 0.18));
    // but the grassy steps beside the lanes. `wave.x`: how far turf covers the ground there.
    float cliffMask = smoothstep(0.82, 0.70, slopeY + 0.42 * wave.x + (strataNoise - 0.5) * 0.08) * (1.0 - earthMask * 0.7);
    vec3 rockTinted = mix(cliffTex, cliffTex * vec3(0.82, 0.89, 0.98), smoothstep(56.0, 88.0, world.y) * 0.52);
    groundPig = mix(groundPig, rockTinted, cliffMask);

    // In a cave everything is one bare stone, on the floor as on the walls: no turf, no earth, no moss.
    float cave = smoothstep(1.5, 2.0, propAux);
    if (cave > 0.0) {
        // Limestone as water leaves it: broad washes, soft bands along the walls, runnels of pale lime down them, and a
        // few dark seams. Nothing in it is laid or hewn.
        float side = p.x * 0.83 + p.y * 0.56;
        float steep = smoothstep(0.86, 0.60, slopeY);
        float wash = fbm(p * 0.55 + world.y * 0.4);
        float grit = fbm(p * 2.6 + world.y * 1.9);
        vec3 stone = mix(vec3(0.40, 0.43, 0.48), vec3(0.66, 0.65, 0.62), smoothstep(0.25, 0.78, wash));
        stone *= 0.84 + 0.30 * grit;
        float band = noise(vec2(world.y * 2.1 + 1.1 * noise(p * 0.6), 0.07 * side));
        stone *= mix(1.0, 0.80 + 0.36 * band, steep);
        float runnel = smoothstep(0.52, 0.82, noise(vec2(side * 1.7, world.y * 0.16 + 5.0)));
        stone = mix(stone, vec3(0.78, 0.76, 0.70) * (0.86 + 0.22 * grit), runnel * steep * 0.55);
        float seam = abs(fbm(p * 0.75 + vec2(world.y * 0.35, 9.0)) - 0.5);
        stone *= 1.0 - 0.26 * smoothstep(0.022, 0.003, seam) * smoothstep(0.50, 0.68, noise(p * 0.8 + 31.0));
        // On the floor it is worn paler where feet and water go over it, and wet in its hollows.
        float damp = smoothstep(0.56, 0.74, noise(p * 0.85 + 20.0)) * (1.0 - steep);
        stone = mix(stone, stone * vec3(0.66, 0.76, 0.84), damp * 0.7);
#ifndef BAKE
        stone *= 0.80 + 0.36 * dot(snowTex, vec3(0.333));
#endif
        groundPig = mix(groundPig, stone, cave);
        earthMask *= 1.0 - cave;
        cliffMask *= 1.0 - cave;
    }

    // Beside water the ground is a gully: grass or bare rock gives way raggedly to pebbles and silt, and these are wet and dark
    // where the water begins. `-stream` tells how near it is.
    float shore = clamp(-stream * 100.0 - 1.0, 0.0, 1.0);
    if (shore > 0.0) {
        float off = 1.3 - 1.7 * shore + (noise(p * 1.7 + 3.0) - 0.5) * 0.62 + (noise(p * 5.9) - 0.5) * 0.22;
        float level = smoothstep(0.55, 0.78, slopeY);
        float gravel = (1.0 - smoothstep(0.42, 0.62, off)) * level;
        vec3 bank = shoreBed(p, cave, 0.30 + 0.45 * (1.0 - smoothstep(0.10, 0.60, off)));
        groundPig = mix(groundPig, bank, gravel * mix(0.94, 0.70, cave));
        groundPig *= mix(vec3(1.0), vec3(0.60, 0.70, 0.74), 1.0 - smoothstep(0.02, 0.40, off));
        // The turf throws a little shade over the edge.
        groundPig *= 1.0 - 0.20 * level * (1.0 - cave) * smoothstep(0.34, 0.50, off) * (1.0 - smoothstep(0.52, 0.66, off));
        earthMask = max(earthMask, gravel);
        cliffMask *= 1.0 - gravel;
    }

    // High-altitude hand-painted snow blanket & pale-cyan glacial ice veins
    float snowNoise = noise(p * 0.55) * 0.55 + noise(p * 1.9) * 0.45;
    float snowMask = smoothstep(80.0, 92.0, world.y + (snowNoise - 0.5) * 5.0)
                   * smoothstep(0.42, 0.78, slopeY + 0.42 * wave.x + (snowNoise - 0.45) * 0.25);
    float iceVein = smoothstep(93.0, 102.0, world.y) * smoothstep(0.62, 0.86, sin(p.x * 0.22 + p.y * 0.19) * 0.5 + 0.5);
    groundPig = mix(groundPig, snowTex, snowMask);
    groundPig = mix(groundPig, mix(snowTex, vec3(0.74, 0.92, 0.99), 0.38), iceVein * 0.55);

    kind = mix(max(earthMask * 0.5, cliffMask), 0.5, max(max(snowMask, iceVein), cave));
    return groundPig;
}

#ifdef BAKE
void main() {
    vec3 N = normalize(surfNormal);
    float kind;
    vec3 paint = groundPaint(N, kind);
    finalColor = vec4(paint * groundLight(N, sampleShadow(N, SUN_DIR)), kind);
}
#else
void main() {
    vec3 veil = (stream > 0.0) ? vec3(0.0) : veilAt(world, foot, camPos.xyz);
    // The GPU picks a texture's mip level from 2x2 pixel blocks. A block that has lost a pixel picks a wrong
    // one, so pixels on the rim of the opening stay until every texture has been read.
    float rim = 2.0 * fwidth(veil.x);
    bool cut = veilCuts(veil.x);
    if (cut && (veilDepthOnly() || abs(veil.x - 0.004) >= rim)) {
        discard;
    }
    if (veilDepthOnly() || (veilPaints() && veil.y > 0.995)) {
        finalColor = veilPaint(vec3(0.0), veil); // nothing or pure mist to paint
        return;
    }
    vec2 p = world.xz;
    float t = player.w;
    vec3 color = pigment;
    bool isProp = stream < -0.12;
    bool isIce = stream < -0.025 && stream > -0.08;
    vec3 N = normalize(surfNormal);
    vec3 lanternGlow = computeLanternGlow(world, t);

    if (stream > 0.) {
        color = creek(p, t, stream - 1.);
    } else if (isProp) {
        float shadow = sampleShadow(N, SUN_DIR);
        color = shadeGouacheProp(pigment, stream, propAux, N, world, t, shadow, lanternGlow);
    } else {
        float sunVis = sampleShadow(N, SUN_DIR);
        vec3 gLight = groundLight(N, sunVis);

        if (isIce) {
            // WPE GlazeIce: hand-painted matte-gouache glacial ice strokes + crisp translucent rim!
            vec3 V = normalize(camPos.xyz - world);
            float fresnel = pow(1.0 - max(dot(N, V), 0.0), 2.4);
            vec3 iceTex = sampleTriplanar(uTexSnowIce, world, N, 0.16);
            vec3 iceCol = mix(iceTex * vec3(0.84, 0.98, 1.04), vec3(0.72, 0.92, 0.99), 0.26);
            color = iceCol * gLight + vec3(0.24, 0.36, 0.42) * fresnel * sunVis + iceCol * lanternGlow;
        } else {
            float kind;
            vec3 groundPig = groundPaint(N, kind);
            color = groundPig * gLight + groundPig * lanternGlow;
        }
    }

    if (stream < 0. && !isProp) {
        if (growth.z > 0.005) {
            color = mix(color, color * vec3(.57, .83, .96), growth.z * .66);
        }
        if (growth.x > 0.005 || growth.y > 0.005) {
            float ash = noise(p * 3.8) * .75 + noise(p * 8.5) * .25;
            color = mix(color, vec3(.12, .093, .086) + vec3(.22, .17, .14) * ash, smoothstep(.0, .91, growth.x));
            float ember = smoothstep(.40, .98, growth.y) * (.22 + .78 * ash);
            ember += smoothstep(.12, .6, growth.y) * smoothstep(.56, .84, ash) * growth.x;
            color += vec3(1., .20, .025) * ember;
        }
    }

    vec2 delta = p - player.xy;
    float h = stream > 0. ? max(0., player.z + grid.w - world.y) : player.z; // over water he may sit on something
    float r = grid.z;
    float contact = (1. - smoothstep(.19, 1.13, length(delta) / r)) * (1. - smoothstep(.0, .53, h));
    vec2 offset = delta - vec2(.41, .24) * (r + h);
    float hShadow = 1. - smoothstep(.57, 1.18 + h * .3, length(offset * vec2(.88, 1.)) / r);
    float occlude = max(contact * .82, hShadow * .58 / (1. + .65 * h)) * (1. - smoothstep(.35, .7, world.y - grid.w - player.z));
    occlude *= 1. - smoothstep(.9, 1.8, grid.w - world.y); // nothing of it on what lies deep below a bridge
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
    if (cut) {
        discard;
    }
    finalColor = veilPaint(color, veil);
}
#endif
