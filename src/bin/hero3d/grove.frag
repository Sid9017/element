// 3-Layer Hybrid Stylized Water:
// 1. Directional Flowmap advection (accelerating out of waterfall/wheel, deflecting around rocks)
// 2. Dual-phase high-frequency capillary micro-normals driving REAL perspective sun specular glints
// 3. Dual-layer scrolling Voronoi underwater caustics + shallow riverbed clarity + crisp shoreline foam
in vec3 world;
in vec3 pigment;
in float stream;
in vec3 wave;
in vec3 growth;
uniform vec4 player;
uniform vec4 forms;
uniform vec4 grid;
uniform vec4 view;
uniform vec4 mergeInfo; // water_merge, vx, vz, radius
uniform vec4 camPos;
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

// Analytical gradient of smooth value noise -> crisp, artifact-free micro-ripple normals!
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

// Procedural Voronoi cell-edge distance for crisp underwater caustics.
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

// Local 2D creek velocity field: gentle downstream current + waterfall/wheel outflow jets + rock deflection.
vec2 creekFlow(vec2 p, vec2 edgeGrad, float edge) {
    // Base gentle south-southwest current along curving creek.
    vec2 v = vec2(-0.14 + 0.10 * sin(p.y * 0.7), 0.72);
    // Outflow radial push from cliff waterfall (-4.55, -2.05) and waterwheel (-3.62, -0.42).
    vec2 dc = p - vec2(-4.55, -2.05);
    float lc = length(dc);
    v += (dc / max(0.12, lc)) * (1.55 * exp(-lc * lc * 0.55));
    vec2 dw = p - vec2(-3.62, -0.42);
    float lw = length(dw);
    v += (dw / max(0.12, lw)) * (1.25 * exp(-lw * lw * 0.85));
    // Smoothly deflect flow tangentially around boulders & curved banks!
    float gLen = length(edgeGrad);
    if (gLen > 0.0001 && edge < 0.75) {
        vec2 nOut = edgeGrad / gLen;
        float into = min(0.0, dot(v, nOut));
        float deflect = 1.0 - smoothstep(0.05, 0.75, edge);
        v -= nOut * into * deflect * 1.15;
    }
    return v;
}

// Dual-phase Catlike Coding flow advection sampling high-frequency low-viscosity capillary ripples!
vec2 advectedMicroSlope(vec2 p, vec2 flow, float t) {
    float speed = 0.42;
    float pA = fract(t * speed);
    float pB = fract(t * speed + 0.5);
    float wA = 1.0 - abs(1.0 - 2.0 * pA);
    float wB = 1.0 - abs(1.0 - 2.0 * pB);

    vec2 uvA = p - flow * pA * 1.05;
    vec2 uvB = p - flow * pB * 1.05 + vec2(3.7, 5.1);

    // Two smooth, cohesive capillary octaves (crisp flowing ripples without salt-and-pepper noise).
    vec2 gA = noiseGrad(uvA * 3.1) * 0.62 + noiseGrad(uvA * 6.8 + vec2(1.4, -2.1)) * 0.38;
    vec2 gB = noiseGrad(uvB * 3.1) * 0.62 + noiseGrad(uvB * 6.8 + vec2(-1.7, 2.3)) * 0.38;
    // Counter-traveling gentle breeze ripple shimmer.
    vec2 breeze = noiseGrad(p * 5.2 + vec2(t * 0.55, -t * 0.38)) * 0.24;
    return gA * wA + gB * wB + breeze;
}

vec3 creek(vec2 p, float t, float depth) {
    // Screen-space SDF gradient for smooth boulder deflection & foam modulation.
    vec2 edgeGrad = vec2(dFdx(depth), dFdy(depth));
    vec2 flow = creekFlow(p, edgeGrad, depth);

    // 1. High-frequency low-viscosity capillary micro-normals + tight waterfall concentric ripples.
    vec2 micro = advectedMicroSlope(p, flow, t);
    // Fine high-frequency concentric capillary ripples radiating out from waterfall & wheel plunges.
    vec2 dc = p - vec2(-4.55, -2.05);
    float lc = length(dc);
    float cEnv = exp(-lc * 0.95) * smoothstep(0.10, 0.35, lc);
    vec2 cRip = (dc / max(0.08, lc)) * cos(lc * 22.0 - t * 11.5) * cEnv * 0.28;

    vec2 dw = p - vec2(-3.62, -0.42);
    float lw = length(dw);
    float wEnv = exp(-lw * 1.15) * smoothstep(0.08, 0.28, lw);
    vec2 wRip = (dw / max(0.08, lw)) * cos(lw * 26.0 - t * 13.0) * wEnv * 0.24;

    // Combine fine capillary normals with tightened physical 2D wave solver slope (no huge jelly blobs!).
    vec2 totalSlope = micro * 0.17 + cRip * 0.85 + wRip * 0.85 + clamp(wave.xy * 0.62, vec2(-0.42), vec2(0.42));
    vec3 N = normalize(vec3(-totalSlope.x, 1.0, -totalSlope.y));

    // Real perspective view direction V & oblique sunlight L tuned to the SE->NW 3/4 oblique camera
    // so flat water stays calm across the entire river and ONLY tilted crests catch jewel-like sparkles!
    vec3 V = normalize(camPos.xyz - world);
    vec3 L = normalize(vec3(-0.76, 0.53, -0.37));
    vec3 H = normalize(L + V);

    // 2. Shallow-to-deep translucent water palette + subtle refracted underwater pebbles & Voronoi caustics!
    vec2 refracted = p + N.xz * 0.18;
    float shallow = 1.0 - smoothstep(0.05, 1.55, depth);
    float midDeep = smoothstep(0.06, 2.35, depth + 0.08 * noise(refracted * 1.4 - flow * t * 0.2));

    // Refracted shallow riverbed warmth (pebbles/sand peeking faintly through clear shallow spring water).
    float bedTex = noise(refracted * 3.8) * 0.6 + noise(refracted * 9.5) * 0.4;
    vec3 bedColor = mix(vec3(0.30, 0.64, 0.56), vec3(0.50, 0.74, 0.62), bedTex);
    vec3 waterShallow = vec3(0.22, 0.75, 0.73);
    vec3 waterDeep = vec3(0.045, 0.42, 0.59);
    vec3 col = mix(waterShallow, waterDeep, midDeep);
    col = mix(col, mix(col, bedColor, 0.36), shallow * 0.72);

    // Dual-layer scrolling Voronoi underwater caustics (serene luminous glow in shallow spring water, soft fade in deep water).
    vec2 cUv1 = refracted * 1.95 - flow * t * 0.24;
    vec2 cUv2 = refracted * 2.35 * mat2(0.88, -0.47, 0.47, 0.88) - flow * t * 0.18 + vec2(1.9, -2.3);
    float v1 = 1.0 - smoothstep(0.012, 0.115, voronoiEdge(cUv1));
    float v2 = 1.0 - smoothstep(0.012, 0.125, voronoiEdge(cUv2));
    float caustic = clamp((v1 + v2) * 0.48 + v1 * v2 * 0.70, 0.0, 1.0);
    float causticMask = mix(0.07, 0.52, shallow);
    col += vec3(0.24, 0.44, 0.40) * caustic * causticMask;

    // 3. Dynamic Normal-Driven Sun Specular Glints & Perspective Fresnel Sky Sheen (calm, jewel-like, ZERO static lines!).
    float ndh = max(0.0, dot(N, H));
    float ndv = max(0.0, dot(N, V));
    float fresnel = pow(1.0 - ndv, 3.2);
    // Soft sky reflection tint at grazing angles & subtle cool-warm wave slope shading.
    col = mix(col, vec3(0.46, 0.80, 0.88), fresnel * 0.28);
    float slopeShade = clamp(dot(N, L) - 0.53, -0.14, 0.14);
    col += slopeShade * vec3(0.42, 0.54, 0.52);

    // Sparse, jewel-like cel-shaded sun glints: only genuinely angled ripple crests catch sunlight!
    float specBand = smoothstep(0.974, 0.990, ndh);
    // Subtle medium-fine facet sparkle modulated by flowing wave crests (no snowy salt-and-pepper noise!).
    vec2 sparkN = noiseGrad(p * 8.2 - flow * t * 0.85);
    vec3 Nspark = normalize(vec3(-(totalSlope.x + sparkN.x * 0.22), 1.0, -(totalSlope.y + sparkN.y * 0.22)));
    float ndhSpark = max(0.0, dot(Nspark, H));
    float glitter = smoothstep(0.990, 0.997, ndhSpark);
    // Crisp sunlit sparkle pools that dance gracefully along flowing water crests.
    vec3 sunGlint = vec3(1.0, 0.97, 0.86) * (glitter * 0.88 + specBand * 0.36);
    col += sunGlint;

    // 4. Crisp, fine organic shoreline & boulder foam (lacy water-density foam, no blobby bands!).
    float foamNoise = noise(p * 6.5 - flow * t * 0.45) * 0.6 + noise(p * 14.0 + vec2(t * 0.3, -t * 0.4)) * 0.4;
    float edgeWobble = depth + (foamNoise - 0.5) * 0.075 + wave.z * 0.35;
    float shoreRibbon = 1.0 - smoothstep(0.008, 0.036, abs(edgeWobble - 0.055));
    float shoreLace = (1.0 - smoothstep(0.02, 0.16, edgeWobble)) * smoothstep(0.46, 0.72, foamNoise) * 0.75;
    // Fine dynamic wave-crest foam ONLY on crisp sharp ripples (not blurry halos).
    float crest = wave.z + dot(totalSlope, vec2(-0.5, 0.7)) * 0.022;
    float crestFoam = smoothstep(0.022, 0.052, crest) * 0.65;
    float plungeMist = (cEnv * smoothstep(0.42, 0.78, foamNoise + cos(lc * 22.0 - t * 11.5) * 0.25)
                      + wEnv * smoothstep(0.45, 0.80, foamNoise + cos(lw * 26.0 - t * 13.0) * 0.25)) * 0.55;
    float foam = clamp(shoreRibbon * 0.92 + shoreLace + crestFoam + plungeMist, 0.0, 1.0);

    // Subtle silky wake & quiet liquid collar around merged Water hero.
    float m = mergeInfo.x;
    if (m > 0.001) {
        vec2 delta = p - player.xy;
        float dist = length(delta);
        float r = max(0.18, mergeInfo.w);
        float spd = length(mergeInfo.yz);
        // Keep water under the liquid meniscus clean so hero melts seamlessly into it!
        float underSkirt = 1.0 - smoothstep(0.40 * r, 1.12 * r, dist);
        foam *= mix(1.0, 0.15, underSkirt * m);
        // Fine, high-frequency V-wake sparkles only when swimming.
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

void main() {
    vec2 p = world.xz;
    float t = player.w;
    vec3 color = pigment;
    if (stream > 0.) color = creek(p, t, stream - 1.);
    vec2 q = p + vec2(.12 * sin(t * .42 + p.y), .07 * cos(t * .55 + p.x));
    float canopy = noise(q * .35) + .26 * noise(q * 1.36) + .085 * noise(q * 4.2);
    float shade = smoothstep(.76, .89, canopy) * .52 + smoothstep(.88, .91, canopy) * .25;
    color = mix(color, color * vec3(.53, .73, .87) + vec3(.020, .042, .070), shade);
    if (stream > -.1 && stream < 0. && world.x > -4.8) {
        vec3 n = normalize(cross(dFdx(world), dFdy(world)));
        float cliff = 1. - smoothstep(.54, .83, abs(n.y));
        float planes = dot(n, normalize(vec3(-.55, .8, -.24)));
        float blocks = noise(p * 2.45 + world.y * 1.16);
        vec3 stone = mix(vec3(.24, .31, .31), vec3(.57, .52, .4), smoothstep(.38, .73, blocks));
        color = mix(color, stone * (.83 + .41 * planes), cliff * .69);
    }
    if (stream < 0.) {
        float ash = noise(p * 4.1) * .65 + noise(p * 17.0) * .35;
        float fibre = stream < -.5 ? .50 + .6 * pigment.g : 1.0;
        color = mix(color, color * vec3(.57, .83, .96), growth.z * .66);
        color = mix(color, (vec3(.12, .093, .086) + vec3(.22, .17, .14) * ash) * fibre, smoothstep(.0, .91, growth.x));
        float ember = smoothstep(.40, .98, growth.y) * (.22 + .78 * ash);
        ember += smoothstep(.12, .6, growth.y) * smoothstep(.56, .84, ash) * growth.x;
        color += vec3(1., .20, .025) * ember;
    }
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
    color = mix(color, color * vec3(.22, .35, .53) + vec3(.025, .029, .071), occlude);
    color += vec3(.38, .11, .025) * forms.z * (1. - smoothstep(.0, 2.23 * r, length(delta))) / (1. + h);
    vec2 uv = (p - view.xy) * vec2(1., .75) / view.zw;
    color *= 1. - .09 * smoothstep(.88, 1.75, length(uv));
    // Soft sunlit aerial valley haze strictly in the far upper background so perspective depth breathes naturally!
    float distFromTarget = length(world.xz - view.xy);
    float haze = smoothstep(9.5, 22.0, distFromTarget) * 0.48;
    color = mix(color, vec3(0.64, 0.85, 0.82), haze);
    finalColor = vec4(color, 1.);
}
