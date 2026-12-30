// The mist on the altar: soft heads of cloud in gouache, white where the sun meets them and mint in their folds. How thick it lies
// and how it flows comes from `gorge_mist.rs`; here it only gets its shape.
in vec3 world;
in float share;
in float over;
in vec4 vLightSpace;
uniform vec4 uCourt;  // middle x, z, height of the ground, side of the field
uniform vec4 uSheets; // how many, height of the topmost, time, usual depth
uniform vec4 uSunDir;
uniform vec4 uEye;
uniform sampler2D uMist;  // depth, flow x, flow z, how stirred up
uniform sampler2D uPuffs; // heads of cloud from above: large, small
uniform WHOLE sampler2D uShadow;
out vec4 finalColor;

// How high the cloud stands over `p`, as a share of its depth there.
float heads(vec2 p, vec2 flow, float churn, float t) {
    vec2 drift = p + vec2(0.03, 0.02) * t;
    // The pattern runs with the flow for a while; two of them take turns, so that neither is ever drawn out for long. They do so
    // at another moment everywhere, or the whole court would seem to pulse.
    float when = t * 0.36 + 0.30 * sin(p.x * 0.43 + 1.3 * sin(p.y * 0.37));
    float a = fract(when), b = fract(when + 0.5);
    float turn = abs(2.0 * a - 1.0);
    vec2 way = flow * 2.78 / (1.0 + 0.7 * length(flow));
    vec2 one = drift - way * (a - 0.5);
    vec2 two = drift - way * (b - 0.5) + vec2(3.1, 1.7);
#ifdef LITE
    vec2 both = mix(texture(uPuffs, one / 7.4).rg, texture(uPuffs, two / 7.4).rg, turn);
    float large = both.r;
    float small = both.g;
#else
    float large = mix(texture(uPuffs, one / 7.4).r, texture(uPuffs, two / 7.4).r, turn);
    float small = mix(texture(uPuffs, one / 5.2 + 0.31).g, texture(uPuffs, two / 5.2 + 0.31).g, turn);
#endif
    // Slow, broad hollows wander over the court.
    float thin = 0.5 + 0.5 * sin(dot(p, vec2(0.52, 0.31)) + 1.7 * sin(p.y * 0.36 - t * 0.09) + t * 0.13);
    return 0.12 + 1.10 * large + (0.34 + 0.30 * churn) * (small - 0.5) - 0.24 * thin * thin;
}

float sunAt() {
    vec3 q = vLightSpace.xyz / vLightSpace.w * 0.5 + 0.5;
    if (q.x < 0.004 || q.x > 0.996 || q.y < 0.004 || q.y > 0.996 || q.z > 0.999) {
        return 1.0;
    }
    float lit = 0.0;
    for (int i = 0; i < 4; i++) {
        vec2 aside = vec2(float(i & 1) - 0.5, float(i >> 1) - 0.5) * 0.006;
        lit += step(q.z - 0.0022, dot(texture(uShadow, q.xy + aside).rgb, vec3(1.0, 1.0 / 255.0, 1.0 / 65025.0)));
    }
    return lit * 0.25;
}

void main() {
    vec2 at = (world.xz - uCourt.xy) / uCourt.w + 0.5;
    vec4 mist = texture(uMist, at);
    // The floor of the court: under all of it lies mist too deep to look through.
    float court = smoothstep(9.0, 8.1, distance(world.xz, uCourt.xy));
    bool lowest = share * uSheets.x < 1.0;
    if (mist.x < 0.012 && !(lowest && court > 0.0)) {
        discard;
    }
    // Every pixel looks a little higher or lower, or one would see the sheets.
    float grain = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    float up = over + (grain - 0.5) * uSheets.y / uSheets.x;
    float t = uSheets.z;
    vec2 flow = mist.yz * min(1.0, 2.2 / max(length(mist.yz), 0.01));
    // Where it runs out only its heads are left.
    float ends = mix(0.05, 0.13, court) * (1.0 - smoothstep(0.04, 0.34, mist.x));
    float shape = heads(world.xz, flow, mist.w, t);
    float high = mist.x * shape - ends;
    float rises = high - up;
    // Thin mist is a veil, thick mist a cloud.
    float body = smoothstep(0.02, 0.24, mist.x);
    float soft = mix(0.05, 0.15, body);
    float alpha = smoothstep(0.0, soft, rises) * body;
    if (lowest) {
        alpha = max(alpha, court);
    }
    if (alpha < 0.004) {
        discard;
    }
#ifdef LITE
    float sun = 1.0;
    float side = 0.0;
#else
    // Lit is whatever stands higher than what lies towards the sun.
    float beyond = mist.x * heads(world.xz + uSunDir.xz * 0.55, flow, mist.w, t) - ends;
    float side = clamp(0.5 + (high - beyond) * 3.2, 0.0, 1.0);
    float sun = sunAt();
#endif
    float crest = clamp(up / max(mist.x * 1.15, 0.05), 0.0, 1.0);
    vec3 deep = vec3(0.47, 0.72, 0.74);
    vec3 fold = vec3(0.78, 0.905, 0.875);
    vec3 light = vec3(1.0, 0.985, 0.925);
#ifdef LITE
    // Too few sheets to tell a head from a fold: that is told by how high the cloud stands here.
    float tone = (high / max(mist.x, 0.05) - 0.30) * 0.78;
#else
    float tone = crest * 0.55 + side * 0.60;
#endif
    if (lowest) {
        tone = max(tone, court * (0.24 + 0.16 * shape));
    }
    // Three tones with soft edges, as they are laid on with a brush
    vec3 col = mix(deep, fold, smoothstep(0.08, 0.40, tone));
    col = mix(col, light, smoothstep(0.38, 0.74, tone));
    col = mix(col * vec3(0.70, 0.83, 0.90), col, sun);
    // The sheets together make up one body: the more of them, the less each has to cover.
    float each = 1.0 - pow(1.0 - 0.96, 4.6 / uSheets.x);
#ifdef LITE
    each = 0.90;
#endif
    finalColor = vec4(col, lowest ? max(alpha * each, court) : alpha * each);
}
