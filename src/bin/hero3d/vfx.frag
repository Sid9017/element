// Painterly Scheme C+D VFX Fragment Shader (OpenGL 3.3 & GLES 3.0 / WebGL 2 compatible):
//   kind == 0 : Soft Gaussian lantern hearth glow (ZERO hard circle edge!)
//   kind == 1 : Scheme C tumbling hammered gold-leaf flake with organic glint shimmer
//   kind == 2 : Scheme D restrained sunlit 4-point crystalline diamond glint
//   kind == 3 : Scheme D soft floating sunlit pollen / mushroom spore dust fleck
//   kind == 4 : Scheme C curling ink-wash celadon/gold spirit-mist ribbon
in vec2 vUv;
flat in vec3 vParam; // see `vfx.vert`
in vec4 vCol;

out vec4 finalColor;

#ifdef LITE
uniform sampler2D uNoise; // random values, one per whole number

float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(uNoise, (i + f + 0.5) / 256.0, 0.0).r;
}
#else
float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2(1.0, 0.0)), f.x),
        mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), f.x),
        f.y
    );
}
#endif

float fbm(vec2 p) {
    return vnoise(p) * 0.58 + vnoise(p * 2.13 + vec2(3.7, 1.9)) * 0.28 + vnoise(p * 4.31 - vec2(1.5, 2.6)) * 0.14;
}

void main() {
    float kind = vParam.x;
    float seed = vParam.y;
    float beat = vParam.z;

    if (kind < 0.5) {
        // 0. Soft Gaussian lantern hearth glow (pure atmospheric radiance, zero visible edge)
        float r2 = dot(vUv, vUv);
        if (r2 >= 1.0) discard;
        float r = sqrt(r2);
        float edge = smoothstep(1.0, 0.18, r);
        float core = exp(-r2 * 5.8);
        float halo = exp(-r2 * 2.1) * 0.44;
        float a = clamp((core + halo) * edge * beat, 0.0, 1.0) * vCol.a;
        // Fire is palest gold at its heart, the light of the water palest cyan.
        vec3 heart = vCol.r > vCol.b ? vec3(1.0, 0.97, 0.84) : vec3(0.78, 0.97, 1.0);
        vec3 col = mix(vCol.rgb, heart, core * 0.62);
        if (a < 0.004) discard;
        finalColor = vec4(col, a);
        return;
    }

    if (kind < 1.5) {
        // 1. Scheme C: Tumbling hammered gold-leaf flake (organic foil silhouette + specular tumble glint)
        float r = length(vUv);
        if (r >= 1.0) discard;
        float foreshorten = mix(0.36, 1.0, abs(beat));
        vec2 q = vec2(vUv.x / foreshorten, vUv.y);
        float irregular = (vnoise(q * 3.4 + vec2(seed * 9.3, seed * 4.7)) - 0.5) * 0.18;
        float diamond = abs(q.x) * 1.38 + abs(q.y) * 0.88 + irregular;
        float flake = 1.0 - smoothstep(0.28, 0.54, diamond);
        float softAura = exp(-r * r * 6.2) * 0.30;
        float flash = pow(abs(beat), 2.8);
        vec3 col = mix(vCol.rgb * 0.92, vec3(1.0, 0.98, 0.85), flash * 0.75 + flake * 0.20);
        float a = clamp(flake * (0.76 + 0.24 * flash) + softAura, 0.0, 1.0) * smoothstep(1.0, 0.60, r) * vCol.a;
        if (a < 0.005) discard;
        finalColor = vec4(col, a);
        return;
    }

    if (kind < 2.5) {
        // 2. Scheme D: Restrained sunlit 4-point crystalline diamond glint (morning dew on river stone)
        float r = length(vUv);
        if (r >= 1.0) discard;
        vec2 p = vUv;
        float rayH = exp(-abs(p.y) * 15.0) * exp(-abs(p.x) * 2.5);
        float rayV = exp(-abs(p.x) * 15.0) * exp(-abs(p.y) * 2.5);
        float diag = exp(-abs(p.x + p.y) * 13.0) * exp(-abs(p.x - p.y) * 4.8) * 0.28;
        float core = exp(-dot(p, p) * 16.0);
        float mask = clamp((rayH + rayV + diag + core * 0.95) * beat, 0.0, 1.0) * smoothstep(1.0, 0.50, r);
        vec3 col = mix(vCol.rgb, vec3(1.0, 0.995, 0.94), clamp(core + (rayH + rayV) * 0.55, 0.0, 1.0));
        float a = mask * vCol.a;
        if (a < 0.005) discard;
        finalColor = vec4(col, a);
        return;
    }

    if (kind < 3.5) {
        // 3. Scheme D: Soft floating sunlit pollen / mushroom spore dust fleck
        float r2 = dot(vUv, vUv);
        if (r2 >= 1.0) discard;
        float r = sqrt(r2);
        float core = exp(-r2 * 8.0);
        float halo = exp(-r2 * 2.6) * 0.28;
        float a = clamp((core + halo) * smoothstep(1.0, 0.42, r), 0.0, 1.0) * vCol.a;
        vec3 col = mix(vCol.rgb, vec3(1.0, 0.985, 0.90), core * 0.48);
        if (a < 0.005) discard;
        finalColor = vec4(col, a);
        return;
    }

    if (kind > 4.5) {
        // 5. Collectible Spirit Light Mote ("游萤灵露"): jewel-tinted aura + luminous pearl core + rotating 4-point star
        float r2 = dot(vUv, vUv);
        if (r2 >= 1.0) discard;
        float r = sqrt(r2);
        vec2 p = vUv;
        float core = exp(-r2 * 18.0);
        float aura = exp(-r2 * 3.8) * 0.68;
        float rayH = exp(-abs(p.y) * 13.0) * exp(-abs(p.x) * 2.4);
        float rayV = exp(-abs(p.x) * 13.0) * exp(-abs(p.y) * 2.4);
        float star = (rayH + rayV) * 0.72;
        float ring = exp(-pow(r - 0.56, 2.0) * 30.0) * 0.38 * beat;
        float mask = clamp((core + aura + star * beat + ring) * smoothstep(1.0, 0.32, r), 0.0, 1.0);
        vec3 pearl = vec3(1.0, 0.99, 0.90);
        vec3 col = mix(vCol.rgb, pearl, clamp(core * 0.72 + star * 0.22, 0.0, 1.0));
        float a = mask * vCol.a;
        if (a < 0.005) discard;
        finalColor = vec4(col, a);
        return;
    }

    // 4. Scheme C: Curling ink-wash spirit-mist ribbon (silky jade-white / warm-gold incense smoke)
    float u = vUv.x;
    float v = vUv.y;
    float lenFade = smoothstep(0.0, 0.20, u) * smoothstep(1.0, 0.70, u);
    float n1 = fbm(vec2(u * 3.0 - beat, v * 2.2 + seed * 5.7));
    float n2 = fbm(vec2(u * 6.2 - beat * 1.45 + n1 * 0.70, v * 3.8 - seed * 3.1));
    float vRaw = (v - 0.5) * 2.0;
    float vWarp = vRaw + (n1 - 0.5) * 0.52;
    float across = exp(-vWarp * vWarp * 4.5) * smoothstep(1.0, 0.62, abs(vRaw));
    float wisp = smoothstep(0.18, 0.78, n1 * 0.50 + n2 * 0.50 + 0.16);
    float silkThread = exp(-vWarp * vWarp * 15.0) * smoothstep(0.32, 0.80, n2);
    float a = clamp((across * wisp * 0.80 + silkThread * 0.44) * lenFade, 0.0, 1.0) * vCol.a;
    vec3 col = mix(vCol.rgb, vec3(0.98, 1.0, 0.97), silkThread * 0.52);
    if (a < 0.004) discard;
    finalColor = vec4(col, a);
}
