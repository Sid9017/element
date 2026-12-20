// Breath-of-the-Wild / Ghibli Painterly World Shader:
// 1. 3-Layer Hybrid Stylized Water (flowmap advection + anti-aliased sun glints + Voronoi caustics)
// 2. BotW Procedural Natural Materials with 2-band soft cel-shading, warm/cool ambient bounce,
//    sky rim-light, triplanar stone grain & moss, fibrous tree bark, and backlit leaf canopies!
in vec3 world;
in vec3 pigment;
in float stream;
in vec3 wave;
in vec3 growth;
in vec3 surfNormal;
in float propAux;
uniform vec4 player;
uniform vec4 forms;
uniform vec4 grid;
uniform vec4 view;
uniform vec4 mergeInfo; // water_merge, vx, vz, radius
uniform vec4 camPos;
uniform vec4 waterFlow; // x: river flow (0.06 stagnant Ch.1 -> 1.0 full flow), y: breeze
out vec4 finalColor;

float hash(vec2 p) {
    vec3 q = fract(p.xyx * vec3(.1031, .1030, .0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

vec2 hash2(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * vec3(.1031, .1030, .0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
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

vec2 noiseGrad(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3. - 2. * f);
    vec2 du = 6. * f * (1. - f);
    float a = hash(i);
    float b = hash(i + vec2(1., 0.));
    float c = hash(i + vec2(0., 1.));
    float d = hash(i + vec2(1., 1.));
    float dx = du.x * (b - a + (a - b - c + d) * u.y);
    float dy = du.y * (c - a + (a - b - c + d) * u.x);
    return vec2(dx, dy);
}

float voronoiEdge(vec2 p) {
    vec2 n = floor(p);
    vec2 f = fract(p);
    float d1 = 8.0, d2 = 8.0;
    for (int j = -1; j <= 1; j++) {
        for (int i = -1; i <= 1; i++) {
            vec2 g = vec2(float(i), float(j));
            vec2 o = hash2(n + g);
            vec2 r = g + o - f;
            float d = dot(r, r);
            if (d < d1) {
                d2 = d1;
                d1 = d;
            } else if (d < d2) {
                d2 = d;
            }
        }
    }
    return sqrt(d2) - sqrt(d1);
}

// Local 2D creek velocity field: pure world-space analytical flow (ZERO screen-space UV swimming).
vec2 creekFlow(vec2 p) {
    vec2 v = vec2(-0.14 + 0.10 * sin(p.y * 0.7), 0.72);
    vec2 dc = p - vec2(-11.6, -10.2);
    float lc = length(dc);
    v += (dc / max(0.16, lc)) * (1.55 * exp(-lc * lc * 0.35));
    vec2 dw = p - vec2(-9.8, -7.2);
    float lw = length(dw);
    v += (dw / max(0.16, lw)) * (1.25 * exp(-lw * lw * 0.55));
    return v;
}

vec2 advectedMicroSlope(vec2 p, vec2 flow, float t, float detailAtten) {
    float speed = 0.36;
    float pA = fract(t * speed);
    float pB = fract(t * speed + 0.5);
    float wA = 1.0 - abs(1.0 - 2.0 * pA);
    float wB = 1.0 - abs(1.0 - 2.0 * pB);

    vec2 uvA = p - flow * pA * 0.95;
    vec2 uvB = p - flow * pB * 0.95 + vec2(3.7, 5.1);

    vec2 gA = noiseGrad(uvA * 2.6) * 0.72 + noiseGrad(uvA * 5.2 + vec2(1.4, -2.1)) * (0.28 * detailAtten);
    vec2 gB = noiseGrad(uvB * 2.6) * 0.72 + noiseGrad(uvB * 5.2 + vec2(-1.7, 2.3)) * (0.28 * detailAtten);
    vec2 breeze = noiseGrad(p * 3.8 + vec2(t * 0.45, -t * 0.32)) * (0.18 * detailAtten);
    return gA * wA + gB * wB + breeze;
}

vec3 creek(vec2 p, float t, float depth) {
    float isUpper = step(1.1, world.y);
    float isDewBasin = step(0.18, world.y) * (1.0 - isUpper);
    float riverFlow = mix(clamp(waterFlow.x, 0.05, 1.0), 0.65, isUpper);
    riverFlow = mix(riverFlow, 0.28, isDewBasin);
    float liveCascade = (1.0 - isUpper) * (1.0 - isDewBasin) * smoothstep(0.18, 0.85, waterFlow.x);

    float camDist = length(camPos.xyz - world);
    float detailAtten = 1.0 - smoothstep(14.0, 34.0, camDist);

    vec2 flow = creekFlow(p) * mix(0.08, 1.0, riverFlow) * (1.0 - 0.85 * isDewBasin);

    vec2 micro = advectedMicroSlope(p, flow, t * mix(0.22, 1.0, riverFlow), detailAtten);
    vec2 dc = p - vec2(-11.6, -10.2);
    float lc = length(dc);
    float cEnv = exp(-lc * 0.72) * smoothstep(0.12, 0.42, lc) * liveCascade;
    vec2 cRip = (dc / max(0.08, lc)) * cos(lc * 18.0 - t * 10.5) * cEnv * 0.24 * detailAtten;

    vec2 dw = p - vec2(-9.8, -7.2);
    float lw = length(dw);
    float wEnv = exp(-lw * 0.88) * smoothstep(0.10, 0.34, lw) * liveCascade;
    vec2 wRip = (dw / max(0.08, lw)) * cos(lw * 21.0 - t * 11.5) * wEnv * 0.20 * detailAtten;

    float microGain = mix(0.055, 0.145, riverFlow) + waterFlow.y * 0.035;
    vec2 totalSlope = micro * microGain + cRip * 0.80 + wRip * 0.80 + clamp(wave.xy * 0.55, vec2(-0.38), vec2(0.38));
    vec3 N = normalize(vec3(-totalSlope.x, 1.0, -totalSlope.y));

    vec3 V = normalize(camPos.xyz - world);
    vec3 L = normalize(vec3(-0.76, 0.53, -0.37));
    vec3 H = normalize(L + V);

    vec2 refracted = p + N.xz * 0.15;
    float shallowSpan = mix(2.55, 1.55, riverFlow);
    float shallow = 1.0 - smoothstep(0.05, shallowSpan, depth);
    float midDeep = smoothstep(0.06, mix(3.45, 2.35, riverFlow), depth + 0.08 * noise(refracted * 1.4 - flow * t * 0.2));

    float bedTex = noise(refracted * 3.4) * 0.68 + noise(refracted * 7.2) * (0.32 * detailAtten);
    vec3 bedColor = mix(vec3(0.32, 0.64, 0.55), vec3(0.56, 0.75, 0.61), bedTex);
    vec3 waterShallow = mix(vec3(0.28, 0.72, 0.68), vec3(0.22, 0.75, 0.73), riverFlow);
    vec3 waterDeep = mix(vec3(0.11, 0.48, 0.57), vec3(0.045, 0.42, 0.59), riverFlow);
    vec3 col = mix(waterShallow, waterDeep, midDeep);
    col = mix(col, mix(col, bedColor, mix(0.54, 0.36, riverFlow)), shallow * mix(0.84, 0.72, riverFlow));
    // Luminous morning-dew turquoise tint inside the Stone Still Ring central basin!
    col = mix(col, mix(vec3(0.32, 0.80, 0.83), vec3(0.58, 0.91, 0.92), 1.0 - smoothstep(0.0, 0.45, depth)), isDewBasin * 0.65);

    float cTime = t * mix(0.16, 1.0, riverFlow);
    vec2 cUv1 = refracted * (1.85 + 1.15 * isDewBasin) - flow * cTime * 0.22;
    vec2 cUv2 = refracted * (2.20 + 1.25 * isDewBasin) * mat2(0.88, -0.47, 0.47, 0.88) - flow * cTime * 0.16 + vec2(1.9, -2.3);
    float cSoft = mix(0.155, 0.115, detailAtten);
    float v1 = 1.0 - smoothstep(0.015, cSoft, voronoiEdge(cUv1));
    float v2 = 1.0 - smoothstep(0.015, cSoft + 0.01, voronoiEdge(cUv2));
    float caustic = clamp((v1 + v2) * 0.46 + v1 * v2 * 0.65, 0.0, 1.0);
    float causticMask = mix(0.07, mix(0.32, 0.48, riverFlow), shallow) * (0.55 + 0.45 * detailAtten);
    col += vec3(0.24, 0.44, 0.40) * caustic * causticMask;

    float ndh = max(0.0, dot(N, H));
    float ndv = max(0.0, dot(N, V));
    float fresnel = pow(1.0 - ndv, 3.2);
    col = mix(col, vec3(0.46, 0.80, 0.88), fresnel * 0.28);
    float slopeShade = clamp(dot(N, L) - 0.53, -0.14, 0.14);
    col += slopeShade * vec3(0.42, 0.54, 0.52);

    float specFw = clamp(fwidth(ndh) * 1.8, 0.006, 0.028);
    float specBand = smoothstep(0.968 - specFw, 0.990 + specFw, ndh);
    vec2 sparkN = noiseGrad(p * 5.2 - flow * t * 0.65);
    vec3 Nspark = normalize(vec3(-(totalSlope.x + sparkN.x * 0.16 * detailAtten), 1.0, -(totalSlope.y + sparkN.y * 0.16 * detailAtten)));
    float ndhSpark = max(0.0, dot(Nspark, H));
    float sparkFw = clamp(fwidth(ndhSpark) * 2.2, 0.008, 0.036);
    float glitter = smoothstep(0.984 - sparkFw, 0.996 + sparkFw, ndhSpark) * detailAtten;
    vec3 sunGlint = vec3(1.0, 0.97, 0.86) * (glitter * 0.62 + specBand * 0.34);
    col += sunGlint;

    float foamNoise = noise(p * 5.2 - flow * t * 0.40) * 0.72 + noise(p * 10.0 + vec2(t * 0.25, -t * 0.32)) * (0.28 * detailAtten);
    float edgeWobble = depth + (foamNoise - 0.5) * 0.072 + wave.z * 0.32;
    float edgeFw = clamp(fwidth(edgeWobble) * 1.4, 0.012, 0.045);
    float shoreRibbon = 1.0 - smoothstep(0.012, 0.036 + edgeFw, abs(edgeWobble - 0.055));
    float shoreLace = (1.0 - smoothstep(0.02, 0.16, edgeWobble)) * smoothstep(0.46, 0.74, foamNoise) * 0.72;
    float crest = wave.z + dot(totalSlope, vec2(-0.5, 0.7)) * 0.020;
    float crestFoam = smoothstep(0.024, 0.055, crest) * 0.58;
    float plungeMist = (cEnv * smoothstep(0.42, 0.78, foamNoise + cos(lc * 18.0 - t * 10.5) * 0.22)
                      + wEnv * smoothstep(0.45, 0.80, foamNoise + cos(lw * 21.0 - t * 11.5) * 0.22)) * 0.52;
    float foamScale = mix(0.24, 1.0, riverFlow);
    float foam = clamp((shoreRibbon * 0.90 + shoreLace) * foamScale + crestFoam + plungeMist, 0.0, 1.0);

    float m = mergeInfo.x;
    if (m > 0.001) {
        vec2 delta = p - player.xy;
        float dist = length(delta);
        float r = max(0.18, mergeInfo.w);
        float spd = length(mergeInfo.yz);
        float underSkirt = 1.0 - smoothstep(0.40 * r, 1.12 * r, dist);
        foam *= mix(1.0, 0.15, underSkirt * m);
        if (spd > 0.25) {
            vec2 fwd = mergeInfo.yz / spd;
            float along = dot(delta, fwd);
            float across = abs(dot(delta, vec2(-fwd.y, fwd.x)));
            float arm = abs(across - (-along * 0.44 + r * 0.56));
            float vWake = smoothstep(-0.04, -0.18, along) * smoothstep(-2.1 * r, -0.22 * r, along)
                        * (1.0 - smoothstep(0.015, 0.095, arm)) * smoothstep(0.35, 0.75, foamNoise + 0.2);
            foam += vWake * m * clamp((spd - 0.22) * 0.26, 0.0, 0.58);
        }
    }

    return mix(col, vec3(0.95, 1.0, 0.98), clamp(foam, 0.0, 1.0));
}

// Breath-of-the-Wild style painterly natural material shader (stone, gnarled bark, sunlit leaf canopies, firefly glow).
vec3 shadeBotWProp(vec3 baseCol, float matId, float aux, vec3 N, vec3 pos, float t) {
    vec3 L = normalize(vec3(-0.56, 0.78, -0.28));
    vec3 V = normalize(camPos.xyz - pos);
    float ndl = dot(N, L);
    float ndv = clamp(dot(N, V), 0.0, 1.0);
    float rim = pow(1.0 - ndv, 2.8) * smoothstep(-0.2, 0.65, ndl + 0.35);
    float camDist = length(camPos.xyz - pos);
    float det = 1.0 - smoothstep(14.0, 34.0, camDist);

    // 1. Warm living firefly lantern hearth (emissive natural golden glow guiding the player!)
    if (matId < -0.225 && matId > -0.275) {
        float pulse = 0.88 + 0.12 * sin(t * 2.8 + pos.x * 1.3 + pos.z * 0.9);
        vec3 core = mix(vec3(1.0, 0.76, 0.34), vec3(1.0, 0.95, 0.74), 0.55 + 0.45 * ndv);
        return core * (1.12 * pulse);
    }

    // Soft BotW 2-band cel shading with warm sunlit highlight & cool cerulean-teal sky bounce in shadows!
    float celMain = smoothstep(-0.12, 0.26, ndl);
    float celHi = smoothstep(0.48, 0.76, ndl);
    vec3 shadowTint = vec3(0.56, 0.66, 0.77);
    vec3 midLight = vec3(0.97, 0.98, 0.93);
    vec3 sunHi = vec3(1.12, 1.09, 0.96);
    vec3 lightCol = mix(shadowTint, midLight, celMain);
    lightCol = mix(lightCol, sunHi, celHi * 0.55);

    // 2. Weathered Chiseled Natural Stone & Moss (-0.20)
    if (matId > -0.225) {
        // Triplanar stone grain + gentle horizontal sedimentary bands + velvety moss on upward faces!
        float grain = fbm(pos.xz * 2.6 + vec2(pos.y * 1.4, -pos.y * 1.1));
        float fine = noise(vec2(pos.x * 5.8 + pos.z * 4.9, pos.y * 6.4)) * det;
        float strata = noise(vec2(pos.x * 1.1 + pos.z * 1.1, pos.y * 4.2));
        float crevice = smoothstep(0.24, 0.46, abs(strata - 0.5) * 2.0);
        vec3 stone = baseCol * mix(0.84, 1.12, grain) * (0.93 + 0.10 * fine);
        stone *= mix(0.86, 1.0, crevice);
        // Subtle natural moss creeping onto upward-facing rock crowns & damp crevices.
        float mossNoise = fbm(pos.xz * 1.65 + vec2(4.2, -2.7));
        float mossMask = smoothstep(0.46, 0.86, N.y + (mossNoise - 0.48) * 0.55) * smoothstep(0.25, 0.78, mossNoise);
        vec3 mossCol = mix(vec3(0.32, 0.52, 0.28), vec3(0.54, 0.72, 0.34), smoothstep(0.3, 0.8, mossNoise));
        stone = mix(stone, mossCol, mossMask * 0.72);
        // Ground-contact AO passed in propAux (0.45 at base -> 1.0 higher up).
        float ao = mix(0.72, 1.0, clamp(aux, 0.0, 1.0));
        vec3 res = stone * lightCol * ao;
        res += vec3(0.22, 0.27, 0.25) * rim * 0.34;
        return res;
    }

    // 3. Fibrous Gnarled Tree Bark & Mossy Roots / Logs (-0.30)
    if (matId > -0.35) {
        // Vertically stretched fibrous bark furrows wrapped cleanly in world space!
        float angleCoord = (pos.x * 2.3 + pos.z * 2.1);
        float furrow = fbm(vec2(angleCoord * 2.8, pos.y * 1.35 + (pos.x - pos.z) * 0.55));
        float ridge = smoothstep(0.28, 0.74, furrow);
        float detailBark = noise(vec2(angleCoord * 6.2, pos.y * 2.4)) * det;
        vec3 barkDark = baseCol * vec3(0.62, 0.56, 0.54);
        vec3 barkLight = baseCol * vec3(1.18, 1.10, 0.96);
        vec3 bark = mix(barkDark, barkLight, ridge * 0.78 + detailBark * 0.22);
        // Soft forest moss along upper horizontal roots & damp trunk bases.
        float mossPatch = fbm(pos.xz * 1.85 + pos.y * 0.7);
        float mossMask = smoothstep(0.36, 0.82, N.y + (mossPatch - 0.46) * 0.45) * smoothstep(0.30, 0.72, mossPatch);
        vec3 mossCol = mix(vec3(0.28, 0.50, 0.24), vec3(0.55, 0.74, 0.32), celMain);
        bark = mix(bark, mossCol, mossMask * 0.78);
        float ao = mix(0.66, 1.0, clamp(aux, 0.0, 1.0));
        vec3 res = bark * lightCol * ao;
        res += vec3(0.26, 0.24, 0.18) * rim * 0.28;
        return res;
    }

    // 4. BotW Layered Painterly Leaf-Card Canopy (-0.40)
    // Uses smooth spherical crown normals + hand-painted leaf-dapple + sunlit lime-gold subsurface rim!
    float leafDapple = fbm(pos.xz * 2.1 + vec2(pos.y * 1.8, -pos.y * 1.4));
    float leafFine = noise(pos.xz * 5.2 + pos.y * 4.5) * det;
    vec3 deepCanopy = baseCol * vec3(0.48, 0.68, 0.66); // cool BotW teal-emerald interior shadow
    vec3 midCanopy = baseCol * mix(vec3(0.90, 0.96, 0.84), vec3(1.06, 1.08, 0.86), leafDapple);
    vec3 sunLeaf = mix(baseCol * vec3(1.22, 1.24, 0.80), vec3(0.82, 0.92, 0.44), 0.38);
    float lit = smoothstep(-0.22, 0.34, ndl + (leafDapple - 0.5) * 0.22);
    float topSun = smoothstep(0.32, 0.78, ndl + N.y * 0.25 + (leafFine - 0.4) * 0.16);
    vec3 col = mix(deepCanopy, midCanopy, lit);
    col = mix(col, sunLeaf, topSun * 0.62);
    // Warm translucent sunlight filtering through outer leaf edges (iconic BotW rim glow!).
    col += vec3(0.36, 0.44, 0.16) * rim * 0.58;
    float crownAO = mix(0.76, 1.04, clamp(aux, 0.0, 1.0));
    return col * crownAO;
}

void main() {
    vec2 p = world.xz;
    float t = player.w;
    vec3 color = pigment;
    bool isProp = stream < -0.12 && stream > -0.48;
    if (stream > 0.) {
        color = creek(p, t, stream - 1.);
    } else if (isProp) {
        color = shadeBotWProp(pigment, stream, propAux, normalize(surfNormal), world, t);
    }

    // Smooth, softly-filtered dappled canopy shade (skip on emissive lantern cores!).
    if (!(stream < -0.225 && stream > -0.275)) {
        vec2 q = p + vec2(.10 * sin(t * .32 + p.y * 0.45), .06 * cos(t * .42 + p.x * 0.45));
        float canopy = noise(q * .32) + .22 * noise(q * 1.10);
        float shade = smoothstep(.70, .98, canopy) * .48;
        color = mix(color, color * vec3(.58, .76, .88) + vec3(.016, .036, .060), shade);
    }

    if (stream < 0. && !isProp) {
        float ash = noise(p * 3.8) * .75 + noise(p * 8.5) * .25;
        float fibre = stream < -.5 ? .50 + .6 * pigment.g : 1.0;
        color = mix(color, color * vec3(.57, .83, .96), growth.z * .66);
        color = mix(color, (vec3(.12, .093, .086) + vec3(.22, .17, .14) * ash) * fibre, smoothstep(.0, .91, growth.x));
        float ember = smoothstep(.40, .98, growth.y) * (.22 + .78 * ash);
        ember += smoothstep(.12, .6, growth.y) * smoothstep(.56, .84, ash) * growth.x;
        color += vec3(1., .20, .025) * ember;
    }

    // Hero contact shadow (skip on emissive lantern cores & tall foliage canopies above hero).
    vec2 delta = p - player.xy;
    float h = player.z;
    float r = grid.z;
    float contact = (1. - smoothstep(.19, 1.13, length(delta) / r)) * (1. - smoothstep(.0, .53, h));
    vec2 offset = delta - vec2(.41, .24) * (r + h);
    float shadow = 1. - smoothstep(.57, 1.18 + h * .3, length(offset * vec2(.88, 1.)) / r);
    float occlude = max(contact * .88, shadow * .65 / (1. + .65 * h)) * (1. - smoothstep(.35, .7, world.y - grid.w - h));
    if (stream > 0.) {
        occlude *= (1.0 - mergeInfo.x * 0.97);
    }
    if (stream < -0.225 && stream > -0.275) {
        occlude = 0.0;
    }
    color = mix(color, color * vec3(.22, .35, .53) + vec3(.025, .029, .071), occlude);
    color += vec3(.38, .11, .025) * forms.z * (1. - smoothstep(.0, 2.23 * r, length(delta))) / (1. + h);

    vec2 uv = (p - view.xy) * vec2(1., .75) / view.zw;
    color *= 1. - .09 * smoothstep(.88, 1.75, length(uv));
    float distFromTarget = length(world.xz - view.xy);
    float haze = smoothstep(14.0, 32.0, distFromTarget) * 0.42;
    color = mix(color, vec3(0.64, 0.85, 0.82), haze);
    finalColor = vec4(color, 1.);
}
