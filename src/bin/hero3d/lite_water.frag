in vec3 world;
in HALF float depth;
in HALF float wave;
in vec4 drift;
in vec4 carried;
in HALF vec4 bed;
in HALF vec2 turns;
in HALF vec3 shade;
in vec2 fromHero;
flat in vec3 melt;
uniform sampler2D uNoise;
out HALF vec4 finalColor;

HALF float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return texture(uNoise, (i + f + 0.5) / 256.0).r;
}

void main() {
    HALF float ripple = noise(drift.zw);
    HALF float edge = depth + (ripple - 0.5) * (0.055 + 0.03 * bed.a) + wave * 0.28;
    if (edge < 0.0) {
        discard; // past the shoreline
    }
    HALF vec3 color;
    HALF float foam;
    if (bed.a > 0.5) {
        // A brook of the gorge, as `grove.frag` has it: over its bed it only gets deeper.
        HALF float light = mix(noise(carried.xy), noise(carried.zw), turns.x);
        HALF vec3 body = mix(vec3(0.36, 0.82, 0.82), vec3(0.17, 0.67, 0.78), smoothstep(0.08, 0.60, edge + (ripple - 0.5) * 0.16));
        HALF float cover = 1.0 - clamp(1.0 - edge * 2.1, 0.0, 1.0) * clamp(1.0 - edge * 2.1, 0.0, 1.0);
        color = mix(bed.rgb * (0.80 + 0.40 * light), body, min(cover, 0.93));
        color += vec3(0.09, 0.15, 0.15) * (smoothstep(0.42, 0.90, light) - 0.30) * smoothstep(0.02, 0.20, edge);
        foam = (1.0 - smoothstep(0.010, 0.040, abs(edge - 0.034))) * smoothstep(0.52, 0.74, ripple) * 0.70;
        foam += smoothstep(0.74, 0.88, light) * smoothstep(0.45, 0.65, ripple) * smoothstep(0.12, 0.30, edge) * smoothstep(0.10, 0.40, turns.y) * 0.34;
    } else {
        color = creekTone(depth, world.y - wave) + creekLight(noise(drift.xy + vec2(ripple * 0.55, 0.0)));
        HALF float shore = 1.0 - smoothstep(0.014, 0.075, abs(edge - 0.065));
        HALF float inner = (1.0 - smoothstep(0.012, 0.055, abs(edge - 0.22))) * 0.45 * smoothstep(0.40, 0.70, ripple);
        foam = max(shore * 0.92, inner);
    }
    HALF float dim = 1.0 - dot(shade.xy, shade.xy);
    if (dim > 0.0) {
        color *= 1.0 - vec3(0.58, 0.46, 0.32) * (dim * (2.0 - dim) * shade.z);
    }
    float reach = length(fromHero);
    if (melt.x > 0.001 && reach < 1.45) {
        foam *= 1.0 - 0.85 * melt.x * (1.0 - smoothstep(0.40, 1.12, reach * melt.y));
        float ring = sin(reach * 12.2 - melt.z) * exp(-reach * 1.05) * smoothstep(0.24, 0.40, reach);
        foam += smoothstep(0.38, 0.78, ring) * 0.56 * smoothstep(1.45, 0.30, reach) * melt.x;
    }
    finalColor = vec4(mix(color, vec3(0.96, 0.99, 1.00), clamp(foam, 0.0, 1.0)), 1.0);
}
