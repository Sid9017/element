// Studio Matte Gouache Storybook World Shader (Style 01):
// 1. ZERO specular reflection on all solid environment surfaces (terrain, grass, stone, bark, moss)
// 2. Real 2048x2048 directional PCF soft shadows (`uShadow`) + warm sunlit planes + cool cerulean shadows
// 3. Silky anime curved light-pool water (ZERO Voronoi crack webs, crisp hand-drawn white shoreline foam)
// 4. Warm local hearth bounce light from the 2 closest ignited Stone Lanterns (`uLantern0`, `uLantern1`)
in vec3 world;
in vec3 pigment;
in float stream;
in vec3 wave;
in vec3 growth;
in vec3 surfNormal;
in float propAux;
in vec4 vLightSpace;

uniform sampler2D uShadow;   // slot 1: 2048x2048 directional shadow map
uniform vec4 player;
uniform vec4 forms;
uniform vec4 grid;
uniform vec4 view;
uniform vec4 mergeInfo;      // water_merge, vx, vz, radius
uniform vec4 camPos;
uniform vec4 waterFlow;      // x: river flow (0.06 stagnant Ch.1 -> 1.0 full flow), y: breeze
uniform vec4 uLantern0;      // xyz = nearest lit lantern hearth pos, w = glow
uniform vec4 uLantern1;      // xyz = 2nd nearest lit lantern hearth pos, w = glow
uniform vec4 uCutout;        // x: mode (0=off, 1=opaque cutout, 2=translucent veil), y: heroCenterY, z: heroFeetY, w: strength
out vec4 finalColor;

const vec3 SUN_DIR = vec3(-0.56053, 0.74070, -0.37035);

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

// Scheme D: Warm local hearth bounce light from the 2 closest ignited Stone Lanterns.
// Enhanced subtly on tall grass tips & silver pampas plumes so lantern firelight bathes surrounding grass!
vec3 computeLanternGlow(vec3 pos, bool isBlade, float tipFactor, float t) {
    vec3 glow = vec3(0.0);
    float flicker = 0.92 + 0.08 * sin(t * 5.2 + pos.x * 0.9) + 0.04 * sin(t * 11.4 - pos.z * 1.1);
    float bladeBoost = isBlade ? mix(0.85, 2.35, smoothstep(0.15, 0.90, tipFactor)) : 1.0;
    float reach = isBlade ? 5.0 : 4.0;
    if (uLantern0.w > 0.01) {
        float d0 = length(pos - uLantern0.xyz);
        float g0 = exp(-d0 * (isBlade ? 0.68 : 0.92)) * smoothstep(reach, 0.1, d0) * uLantern0.w;
        glow += vec3(1.00, 0.66, 0.18) * (g0 * 0.62 * bladeBoost * flicker);
    }
    if (uLantern1.w > 0.01) {
        float d1 = length(pos - uLantern1.xyz);
        float g1 = exp(-d1 * (isBlade ? 0.68 : 0.92)) * smoothstep(reach, 0.1, d1) * uLantern1.w;
        glow += vec3(1.00, 0.66, 0.18) * (g1 * 0.54 * bladeBoost * flicker);
    }
    return glow;
}

// Painterly Anime / Matte Gouache Water: silky curved light-pools, razor-smooth white shoreline meniscus, ZERO Voronoi webs!
vec3 creek(vec2 p, float t, float depth) {
    float isUpper = step(1.1, world.y);
    float isDewBasin = step(0.18, world.y) * (1.0 - isUpper) * (1.0 - step(0.85, world.y));
    float riverFlow = mix(clamp(waterFlow.x, 0.05, 1.0), 0.65, isUpper);
    riverFlow = mix(riverFlow, 0.28, isDewBasin);
    float sunVis = sampleShadowWater();

    float n1 = noise(p * 1.85 + vec2(t * 0.22, -t * 0.16));
    float n2 = noise(p * 3.45 - vec2(t * 0.25, t * 0.20));
    vec2 refractP = p + vec2(n1 - 0.5, n2 - 0.5) * 0.14;

    // Bright turquoise gouache water palette matching `tools/scene/preview` Style 01
    vec3 shallowCol = vec3(0.32, 0.85, 0.88);
    vec3 deepCol    = vec3(0.08, 0.52, 0.74);
    vec3 foamCol    = vec3(0.96, 0.99, 1.00);

    float depthFac = 1.0 - exp(-depth * 0.95);
    vec3 waterBody = mix(shallowCol, deepCol, smoothstep(0.04, 0.86, depthFac));

    // Soft underwater pebble bed peeking through shallow turquoise water
    float bedN = noise(refractP * 2.2) * 0.65 + noise(refractP * 4.8) * 0.35;
    vec3 bedCol = mix(vec3(0.26, 0.68, 0.74), vec3(0.48, 0.84, 0.80), bedN);
    float bedVis = exp(-depth * 1.10);
    vec3 col = mix(waterBody, mix(bedCol, waterBody, 0.44), clamp(bedVis, 0.20, 0.82));

    // Luminous morning-dew clarity inside the Stone Still Ring central basin
    col = mix(col, mix(vec3(0.38, 0.88, 0.92), vec3(0.62, 0.95, 0.96), 1.0 - smoothstep(0.0, 0.45, depth)), isDewBasin * 0.55);

    // Silky curved anime water light-pools (ZERO Voronoi cracks, ZERO harsh pixel glitter!)
    float poolA = noise(vec2(p.x * 1.15 + n1 * 0.55, p.y * 2.35 - t * 0.12 * (0.4 + riverFlow)));
    float poolB = noise(vec2(p.x * 2.05 - n2 * 0.40, p.y * 3.85 + t * 0.08 * (0.4 + riverFlow)));
    float causticBand = smoothstep(0.56, 0.82, poolA * 0.62 + poolB * 0.38);
    float brightGlint = smoothstep(0.72, 0.90, poolA * 0.55 + poolB * 0.45);
    col += vec3(0.20, 0.40, 0.42) * causticBand * mix(0.32, 0.95, sunVis) * 0.50;
    col += vec3(0.45, 0.62, 0.62) * brightGlint * mix(0.18, 0.88, sunVis) * 0.24;
    col *= mix(0.76, 1.0, sunVis);

    // Clean hand-drawn thin white shoreline meniscus + inner gentle ripple
    float wob = (n1 - 0.5) * 0.055 + wave.z * 0.28;
    float edgeD = depth + wob;
    float edgeFw = clamp(fwidth(edgeD) * 1.3, 0.010, 0.036);
    float shoreRibbon = 1.0 - smoothstep(0.014, 0.052 + edgeFw, abs(edgeD - 0.065));
    float brokenWave = smoothstep(0.38, 0.68, n2);
    float innerRipple = (1.0 - smoothstep(0.012, 0.045, abs(edgeD - 0.22))) * 0.42 * brokenWave;
    float foam = clamp(shoreRibbon * 0.92 + innerRipple, 0.0, 1.0);

    // Concentric ripples around hero in water + swimming V-wake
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

// Style 01 Matte Gouache Shader for procedural props (flagstones, standing monoliths, ferns, foliage canopies)
vec3 shadeGouacheProp(vec3 baseCol, float matId, float aux, vec3 N, vec3 pos, float t, float shadow, vec3 lanternGlow) {
    vec3 L = SUN_DIR;
    vec3 V = normalize(camPos.xyz - pos);
    float ndl = dot(N, L);
    float ndv = clamp(dot(N, V), 0.0, 1.0);

    // 1. Emissive lantern firebox core (warm glowing amber hearth)
    if (matId < -0.225 && matId > -0.275) {
        float pulse = 0.90 + 0.10 * sin(t * 2.8 + pos.x * 1.3 + pos.z * 0.9);
        vec3 core = mix(vec3(1.00, 0.52, 0.10), vec3(1.00, 0.94, 0.64), smoothstep(0.15, 0.85, ndv));
        return core * (1.14 * pulse);
    }

    // Style 01 Matte Gouache light ramp (EXACT match with Tripo PROP_FS!)
    float lit = smoothstep(-0.14, 0.30, ndl) * shadow;
    float topSun = smoothstep(0.48, 0.84, ndl) * shadow;
    vec3 lightCol = mix(vec3(0.42, 0.58, 0.72), vec3(1.02, 0.99, 0.91), lit);
    lightCol = mix(lightCol, vec3(1.12, 1.08, 0.95), topSun * 0.28);

    // 2. Matte Gouache Sculpted Stone & Velvet Moss (-0.20) — ZERO specular rim!
    if (matId > -0.225) {
        float grain = fbm(pos.xz * 1.8 + vec2(pos.y * 1.1, -pos.y * 0.9));
        vec3 stone = baseCol * mix(0.90, 1.09, grain);
        float mossNoise = fbm(pos.xz * 1.65 + vec2(4.2, -2.7));
        float mossMask = smoothstep(0.56, 0.88, N.y + (mossNoise - 0.50) * 0.48) * smoothstep(0.32, 0.78, mossNoise);
        vec3 mossCol = mix(vec3(0.36, 0.60, 0.22), vec3(0.54, 0.76, 0.28), grain);
        stone = mix(stone, mossCol, mossMask * 0.78);
        float ao = mix(0.68, 1.0, clamp(aux, 0.0, 1.0));
        return stone * lightCol * ao + stone * lanternGlow;
    }

    // 3. Matte Gouache Gnarled Bark & Mossy Roots (-0.30) — ZERO specular rim!
    if (matId > -0.35) {
        float angleCoord = pos.x * 2.1 + pos.z * 1.9;
        float furrow = fbm(vec2(angleCoord * 2.4, pos.y * 1.25));
        vec3 bark = mix(baseCol * vec3(0.70, 0.64, 0.60), baseCol * vec3(1.14, 1.08, 0.96), smoothstep(0.28, 0.74, furrow));
        float mossPatch = fbm(pos.xz * 1.85 + pos.y * 0.7);
        float mossMask = smoothstep(0.42, 0.84, N.y + (mossPatch - 0.48) * 0.42) * smoothstep(0.34, 0.74, mossPatch);
        vec3 mossCol = mix(vec3(0.34, 0.58, 0.22), vec3(0.52, 0.74, 0.28), lit);
        bark = mix(bark, mossCol, mossMask * 0.76);
        float ao = mix(0.60, 1.0, clamp(aux, 0.0, 1.0));
        return bark * lightCol * ao + bark * lanternGlow;
    }

    // 4. Matte Velvet Leaf-Cluster Canopy & Understory Ferns (-0.40)
    float leafDapple = fbm(pos.xz * 2.1 + vec2(pos.y * 1.6, -pos.y * 1.3));
    vec3 deepCanopy = baseCol * vec3(0.46, 0.66, 0.64);
    vec3 midCanopy = baseCol * mix(vec3(0.92, 0.98, 0.82), vec3(1.08, 1.10, 0.84), leafDapple);
    vec3 sunLeaf = mix(baseCol * vec3(1.16, 1.20, 0.78), vec3(0.76, 0.90, 0.36), 0.35);
    float cLit = smoothstep(-0.20, 0.34, ndl + (leafDapple - 0.5) * 0.20) * mix(0.45, 1.0, shadow);
    float cTop = smoothstep(0.36, 0.80, ndl + N.y * 0.22) * shadow;
    vec3 col = mix(deepCanopy, midCanopy, cLit);
    col = mix(col, sunLeaf, cTop * 0.52);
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
    float perp = length(toFrag - rayDir * along);
    float radial = 1.0 - smoothstep(1.45, 3.05, perp);
    return radial * inFront * aboveBase * uCutout.w;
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
        // Terrain meadow, cliffs, Option 7 cel-windband emerald grass & Option 2 silvergrass plumes!
        float shadow = sampleShadow(N, SUN_DIR);
        // Gentle drifting storybook tree-canopy dappled shade across the meadow
        vec2 q = p + vec2(.08 * sin(t * .28 + p.y * 0.42), .05 * cos(t * .36 + p.x * 0.42));
        float canopy = noise(q * .30) + .22 * noise(q * 1.02);
        float dapple = smoothstep(.72, 1.02, canopy) * .38;
        float sunVis = shadow * (1.0 - dapple * 0.52);

        // Ultra-gentle, slow, low-contrast sunlit grass sheen (zero screen-flicker, peaceful matte gouache!)
        vec2 windDir = normalize(vec2(-0.80, -0.60));
        vec2 windPerp = vec2(-windDir.y, windDir.x);
        float along = dot(p, windDir);
        float across = dot(p, windPerp);
        float warp = (fbm(p * 0.12 + vec2(0.0, t * 0.02)) - 0.5) * 2.8
                   + sin(across * 0.20 + t * 0.18) * 1.4
                   + sin(along * 0.10 - across * 0.14 + t * 0.12) * 1.1;
        float gustSpeed = 0.60 + waterFlow.y * 1.2;
        float gustPhase = (along + warp) * 0.24 - t * gustSpeed * 0.24;
        float waveCrest = sin(gustPhase) * 0.5 + 0.5;
        float brushTex = fbm(vec2(along * 0.34 - t * 0.08, across * 0.24));
        float ribbonField = waveCrest * 0.68 + brushTex * 0.32;
        // Very soft, low-contrast sunlit tone shift (no flashing bright bands!)
        float bandMid = smoothstep(0.50, 0.84, ribbonField);
        float bandBright = smoothstep(0.70, 0.94, ribbonField);

        float ndl = dot(N, SUN_DIR);
        float lit = smoothstep(-0.14, 0.30, ndl) * sunVis;
        float topSun = smoothstep(0.48, 0.84, ndl) * sunVis;
        vec3 shadowTint = isPampas ? vec3(0.54, 0.64, 0.62) : vec3(0.46, 0.63, 0.74);
        vec3 gLight = mix(shadowTint, vec3(1.01, 0.99, 0.91), lit);
        gLight = mix(gLight, vec3(1.06, 1.04, 0.94), topSun * 0.16);

        if (isPampas) {
            // Option 2: Slender silky champagne-wheat plumes (soft matte sheen, ZERO overexposed white clip!)
            float plume = smoothstep(0.48, 0.72, propAux);
            float featherTex = noise(vec2(along * 4.5 + world.y * 5.2, across * 4.5));
            vec3 plumeCol = pigment * mix(0.89, 1.03, featherTex);
            vec3 baseLit = plumeCol * gLight * 0.95;
            vec3 backlitGold = vec3(0.98, 0.94, 0.80) * plume * (0.03 + 0.04 * bandMid + 0.03 * bandBright) * sunVis;
            color = baseLit + backlitGold + plumeCol * lanternGlow;
        } else if (isFlower) {
            // Pure matte gouache wildflower petals (untinted by green wind bands, still catching warm lantern firelight!)
            color = pigment * gLight + pigment * lanternGlow;
        } else if (isBlade) {
            // Soft low-contrast emerald meadow with calm sunlit green shimmer (ZERO screen flicker!)
            float tipMask = smoothstep(0.22, 0.90, propAux);
            float rootAO = mix(0.92, 1.02, propAux);
            vec3 baseEmerald = pigment * gLight * rootAO;
            vec3 celMidCol = mix(baseEmerald, vec3(0.46, 0.78, 0.32), 0.30);
            vec3 celCrestCol = mix(baseEmerald, vec3(0.58, 0.84, 0.38), 0.36);
            vec3 windLit = mix(baseEmerald, celMidCol, bandMid * tipMask * sunVis * 0.32);
            windLit = mix(windLit, celCrestCol, bandBright * tipMask * sunVis * 0.24);
            color = windLit + pigment * lanternGlow;
        } else {
            // Terrain floor: calm seamless emerald base beneath the tall grass
            vec3 baseGround = pigment * gLight;
            float flatGrass = smoothstep(0.84, 0.96, N.y) * smoothstep(0.32, 0.55, pigment.g - pigment.r * 0.45);
            vec3 subtleWave = mix(baseGround, vec3(0.46, 0.78, 0.32), bandMid * flatGrass * sunVis * 0.06);
            color = subtleWave + pigment * lanternGlow;
        }
    }

    // Interactive elemental moisture, char & embers on meadow/grass
    if (stream < 0. && !isProp) {
        float ash = noise(p * 3.8) * .75 + noise(p * 8.5) * .25;
        float fibre = isBlade ? .50 + .6 * pigment.g : 1.0;
        color = mix(color, color * vec3(.57, .83, .96), growth.z * .66);
        color = mix(color, (vec3(.12, .093, .086) + vec3(.22, .17, .14) * ash) * fibre, smoothstep(.0, .91, growth.x));
        float ember = smoothstep(.40, .98, growth.y) * (.22 + .78 * ash);
        ember += smoothstep(.12, .6, growth.y) * smoothstep(.56, .84, ash) * growth.x;
        color += vec3(1., .20, .025) * ember;
    }

    // Soft Hero contact & directional ground shadow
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

    // Gentle distant spring mist far from camera focus (keeps foreground vibrant & crisp!)
    float distFromTarget = length(world.xz - view.xy);
    float haze = smoothstep(22.0, 44.0, distFromTarget) * 0.26;
    color = mix(color, vec3(0.68, 0.86, 0.84), haze);
    float outAlpha = (uCutout.x > 1.5) ? mix(1.0, 0.24, lens) : 1.0;
    finalColor = vec4(color, outAlpha);
}
