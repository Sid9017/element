// High-density fine-filament stylized waterfall & crisp aerated plunge foam with dynamic sun glints.
in vec2 uv;
in vec3 world;
in vec3 vNormal;
in float phaseOffset;
flat in vec3 run; // see `waterfall.vert`
uniform vec4 camPos;
out vec4 finalColor;

#ifdef LITE
uniform sampler2D uNoise; // random values, one per whole number

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return textureLod(uNoise, (i + f + 0.5) / 256.0, 0.0).r;
}
#else
float hash(vec2 p) {
    vec3 q = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
#endif

void main() {
    float t = run.x;
    if (run.z > 0.5) {
        // Tight, crisp aerated plunge-pool foam rings (high-frequency fine water spray, no big blurry disc).
        vec2 d = uv * 2.0 - 1.0;
        float r = length(d);
        float ang = atan(d.y, d.x);
        float fineN = noise(vec2(ang * 5.0, r * 14.0 - t * 3.8 + phaseOffset * 5.0));
        float wobble = 0.065 * sin(ang * 7.0 + t * 4.5 + phaseOffset * 6.28)
                     + 0.045 * cos(ang * 11.0 - t * 5.8);
        float rr = r + wobble;
        // Frothy white core right at the narrow impact line.
        float core = (1.0 - smoothstep(0.16, 0.40, rr)) * smoothstep(0.25, 0.65, fineN + 0.32);
        // Tight crisp high-frequency expanding capillary foam rings.
        float ringA = 1.0 - smoothstep(0.015, 0.065, abs(fract(rr * 2.4 - t * 0.95) - 0.5));
        ringA *= smoothstep(0.95, 0.42, rr) * smoothstep(0.18, 0.34, rr) * smoothstep(0.32, 0.72, fineN);
        float spray = smoothstep(0.68, 0.86, noise(vec2(ang * 9.0, rr * 18.0 - t * 4.4)))
                    * smoothstep(0.92, 0.30, rr);
        float foam = clamp(core * 0.95 + ringA * 0.78 + spray * 0.72, 0.0, 1.0);
        float edgeMask = 1.0 - smoothstep(0.76, 0.98, rr);
        vec3 col = mix(vec3(0.68, 0.95, 0.96), vec3(0.97, 1.0, 0.99), smoothstep(0.25, 0.75, foam));
        finalColor = vec4(col, foam * edgeMask * 0.86 * (2.0 - run.z));
        return;
    }

    // Band-limited fine vertical filaments matching crisp low-viscosity water (zero shimmer!).
    float u = uv.x;
    float v = uv.y;
    float f1 = noise(vec2(u * 12.0, v * 4.8 - t * 3.0 + phaseOffset * 5.0));
    float f2 = noise(vec2(u * 20.0 + f1 * 0.50, v * 8.2 - t * 4.2));
    float f3 = noise(vec2(u * 28.0, v * 11.0 - t * 5.2));

    vec3 deep = vec3(0.06, 0.48, 0.64);
    vec3 mid = vec3(0.18, 0.74, 0.77);
    vec3 bright = vec3(0.54, 0.93, 0.93);
    vec3 foamWhite = vec3(0.96, 1.0, 0.98);

    float tone = smoothstep(0.25, 0.76, f1 * 0.55 + f2 * 0.45 + (1.0 - v) * 0.14);
    vec3 col = mix(deep, mid, tone);
    col = mix(col, bright, smoothstep(0.58, 0.82, f2 * 0.7 + f3 * 0.3));

    // Fine lacy vertical filaments & anti-aliased sun specular glints.
    float fineStreaks = smoothstep(0.64, 0.80, f2 * 0.65 + f3 * 0.35);
    float microStreaks = smoothstep(0.72, 0.88, f3) * 0.78;
    float across = run.z > 0.0 ? 0.5 : u; // a skirt has no sides
    float sideFoam = smoothstep(0.78, 0.96, abs(across - 0.5) * 2.0 + (f2 - 0.5) * 0.20);
    float lipFoam = (1.0 - smoothstep(0.02, 0.14 + 0.06 * f2, v)) * smoothstep(0.22, 0.62, f2 + 0.25);
    float plungeFoam = smoothstep(0.78 - 0.09 * f1, 0.95, v) * smoothstep(0.20, 0.68, f2 + 0.30);

    vec3 V = normalize(camPos.xyz - world);
    vec3 L = normalize(vec3(-0.46, 0.80, -0.38));
    vec3 H = normalize(L + V);
    vec3 N = normalize(vNormal + vec3((f2 - 0.5) * 0.30, (f3 - 0.5) * 0.22, (f1 - 0.5) * 0.30));
    float ndh = max(0.0, dot(N, H));
    float fw = clamp(fwidth(ndh) * 1.8, 0.01, 0.05);
    float specGlint = smoothstep(0.91 - fw, 0.98 + fw, ndh) * smoothstep(0.45, 0.85, f3);

    float foam = clamp(max(max(fineStreaks * 0.72, microStreaks), max(sideFoam * 0.68, max(lipFoam * 0.92, plungeFoam * 0.98))), 0.0, 1.0);
    col = mix(col, foamWhite, foam);
    col += vec3(1.0, 0.98, 0.90) * specGlint * 0.85;

    float edgeFade = smoothstep(0.0, 0.07, across) * smoothstep(1.0, 0.93, across) * smoothstep(0.0, 0.03, v);
    float alpha = mix(0.78, 0.97, foam) * edgeFade * run.y;
    if (run.z < 0.0) {
        // Its head runs ahead, all foam.
        float ahead = v + run.z + 0.10 * (f1 - 0.5);
        col = mix(col, foamWhite, smoothstep(-0.16, -0.05, ahead) * 0.8);
        alpha *= (1.0 - smoothstep(-0.05, 0.0, ahead)) * (1.0 - smoothstep(0.93, 1.0, v));
    } else if (run.z > 0.0) {
        // Its foot breaks up into foam that spreads on the pool.
        float ragged = v + 0.20 * (f1 - 0.5) + 0.10 * (f3 - 0.5);
        col = mix(col, foamWhite, smoothstep(0.66, 0.88, ragged) * 0.75);
        alpha *= (1.0 - smoothstep(0.80, 0.96, ragged)) * (1.0 - smoothstep(0.92, 1.0, v));
    }
    finalColor = vec4(col, alpha);
}
