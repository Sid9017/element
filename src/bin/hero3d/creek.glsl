// The creeks of the light tier. Hero melts into them (`lite_actor.frag`), so both are painted by this.

// Where the two layers of light on the water have wandered to by the time `t`.
vec4 creekDrift(vec3 at, float t, float flow) {
    float speed = (at.y > 8.0) ? 0.72 : (at.y > -0.10 && at.y < 0.40) ? 0.35 : clamp(flow, 0.12, 1.0);
    return vec4(at.xz * vec2(1.15, 2.35) - vec2(0.0, t * 0.12 * (0.4 + speed)), at.xz * 1.85 + vec2(t * 0.22, -t * 0.16));
}

// The water `depth` metres from its shoreline, at the height `level`.
HALF vec3 creekTone(HALF float depth, float level) {
    HALF float deep = clamp(depth * 0.85, 0.0, 1.0);
    HALF vec3 tone = mix(vec3(0.37, 0.84, 0.85), vec3(0.10, 0.55, 0.75), deep * (2.0 - deep));
    if (level > -0.10 && level < 0.40) {
        tone = mix(tone, mix(vec3(0.68, 0.96, 0.99), vec3(0.38, 0.90, 0.94), clamp(depth * 1.8, 0.0, 1.0)), 0.45);
    }
    return tone;
}

// What the light adds where its pattern is that bright.
HALF vec3 creekLight(HALF float light) {
    return vec3(0.20, 0.38, 0.40) * (smoothstep(0.50, 0.88, light) * 0.50 + smoothstep(0.76, 0.94, light) * 0.24);
}
