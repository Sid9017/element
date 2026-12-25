in vec3 world;
in HALF float depth;
in HALF float wave;
in vec4 drift;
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
    HALF float edge = depth + (ripple - 0.5) * 0.055 + wave * 0.28;
    if (edge < 0.0) {
        discard; // past the shoreline
    }
    HALF vec3 color = creekTone(depth, world.y - wave) + creekLight(noise(drift.xy + vec2(ripple * 0.55, 0.0)));
    HALF float dim = 1.0 - dot(shade.xy, shade.xy);
    if (dim > 0.0) {
        color *= 1.0 - vec3(0.58, 0.46, 0.32) * (dim * (2.0 - dim) * shade.z);
    }
    HALF float shore = 1.0 - smoothstep(0.014, 0.075, abs(edge - 0.065));
    HALF float inner = (1.0 - smoothstep(0.012, 0.055, abs(edge - 0.22))) * 0.45 * smoothstep(0.40, 0.70, ripple);
    HALF float foam = max(shore * 0.92, inner);
    float reach = length(fromHero);
    if (melt.x > 0.001 && reach < 1.45) {
        foam *= 1.0 - 0.85 * melt.x * (1.0 - smoothstep(0.40, 1.12, reach * melt.y));
        float ring = sin(reach * 12.2 - melt.z) * exp(-reach * 1.05) * smoothstep(0.24, 0.40, reach);
        foam += smoothstep(0.38, 0.78, ring) * 0.56 * smoothstep(1.45, 0.30, reach) * melt.x;
    }
    finalColor = vec4(mix(color, vec3(0.96, 0.99, 1.00), clamp(foam, 0.0, 1.0)), 1.0);
}
