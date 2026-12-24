in vec3 world;
in HALF float depth;
in HALF float wave;
in vec4 drift;
in HALF vec3 shade;
uniform vec4 player;
uniform vec4 mergeInfo;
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
    HALF float deep = clamp(depth * 0.85, 0.0, 1.0);
    HALF vec3 color = mix(vec3(0.37, 0.84, 0.85), vec3(0.10, 0.55, 0.75), deep * (2.0 - deep));
    if (world.y > -0.10 && world.y < 0.40) {
        color = mix(color, mix(vec3(0.68, 0.96, 0.99), vec3(0.38, 0.90, 0.94), clamp(depth * 1.8, 0.0, 1.0)), 0.45);
    }
    HALF float light = noise(drift.xy + vec2(ripple * 0.55, 0.0));
    color += vec3(0.20, 0.38, 0.40) * (smoothstep(0.50, 0.88, light) * 0.50 + smoothstep(0.76, 0.94, light) * 0.24);
    HALF float dim = max(1.0 - dot(shade.xy, shade.xy), 0.0);
    color *= 1.0 - vec3(0.58, 0.46, 0.32) * (dim * (2.0 - dim) * shade.z);
    HALF float shore = 1.0 - smoothstep(0.014, 0.075, abs(edge - 0.065));
    HALF float inner = (1.0 - smoothstep(0.012, 0.055, abs(edge - 0.22))) * 0.45 * smoothstep(0.40, 0.70, ripple);
    HALF float foam = max(shore * 0.92, inner);
    if (mergeInfo.x > 0.001) {
        vec2 away = world.xz - player.xy;
        float reach = length(away);
        float r = max(0.18, mergeInfo.w);
        foam *= mix(1.0, 0.15, (1.0 - smoothstep(0.40 * r, 1.12 * r, reach)) * mergeInfo.x);
        float ring = sin(reach * 12.2 - player.w * 2.8) * exp(-reach * 1.05) * smoothstep(0.24, 0.40, reach);
        foam += smoothstep(0.38, 0.78, ring) * 0.56 * smoothstep(1.45, 0.30, reach) * mergeInfo.x;
    }
    finalColor = vec4(mix(color, vec3(0.96, 0.99, 1.00), clamp(foam, 0.0, 1.0)), 1.0);
}
