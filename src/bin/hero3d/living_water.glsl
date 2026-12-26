// The water spirits are water themselves: deep where one looks into them, bright on their rim and where the light that
// fell in from above leaves them again, and never quite still. Both tiers paint them by this, the light one corner by
// corner. It is multiplied by their paint, so that their dark eyes stay dark.
//
// `n` points outwards, `sun` and `toEye` to the sun and the camera, `at` is the spot as seen from their foot; `size` =
// metres from their middle to their rim, `lit` = how much of the sun reaches them.
// Returns the light on them and how much of what lies behind them shows through.
vec4 livingWater(vec3 n, vec3 sun, vec3 toEye, vec3 at, float size, float lit, float t) {
    const vec3 PAINT = vec3(0.30, 0.76, 0.98); // most of it is painted like this
    vec3 p = at / size;
    float big = smoothstep(0.6, 2.0, size);
    // Ripples run over the skin.
    n = normalize(n + 0.11 * sin(vec3(8.0, 6.0, 7.0) * p.yzx + vec3(1.9, -1.5, 1.7) * t));
    float facing = dot(n, sun);
    float side = clamp(dot(n, toEye), 0.0, 1.0);
    float rim = pow(1.0 - side, 2.3);
    float gloss = max(0.0, dot(n, normalize(sun + toEye)));

    vec3 light = mix(vec3(0.20, 0.52, 0.86), vec3(1.06, 1.08, 1.03), smoothstep(-0.25, 0.84, facing) * mix(0.55, 1.0, lit));
    vec3 glow = vec3(0.04, 0.34, 0.30) * smoothstep(0.05, 0.85, -n.y) + vec3(0.03, 0.22, 0.20) * smoothstep(0.0, 0.9, -facing);
    glow += 0.30 * rim + vec3(0.34, 0.60, 0.66) * smoothstep(mix(0.20, 0.40, big), mix(0.34, 0.52, big), rim);
#ifdef LITE
    // Corners lie too far apart for fine lines: broad patches of light wander through them.
    float web = smoothstep(0.35, 0.95, sin(p.x * 9.0 + t * 1.3 + p.z * 6.0) * sin(p.y * 7.0 - t * 0.9));
    glow += 0.36 * smoothstep(0.93, 1.0, gloss);
#else
    // The light draws its web in there, a little way below the skin.
    vec3 q = (p - 0.22 * side * toEye) * mix(10.0, 19.0, big);
    q += 0.60 * sin(q.zxy * 0.7 + vec3(0.9, -0.7, 0.8) * t);
    float web = abs(dot(sin(q), cos(q.yzx + vec3(0.5, 0.3, -0.4) * t)));
    web = 1.0 - smoothstep(0.0, 0.42, web);
    web *= web * smoothstep(-0.45, 0.75, sin(2.3 * p.x + 0.5 * t) * cos(2.9 * p.y + p.z - 0.4 * t)); // only here and there
    glow += 0.20 * pow(gloss, 20.0) + 0.26 * smoothstep(0.965, 0.975, gloss) + 0.44 * smoothstep(0.988, 0.993, gloss);
#endif
    glow += vec3(0.16, 0.30, 0.28) * web * mix(0.45, 1.0, lit) * (1.0 - rim);
    // The thicker the water, the less of what lies behind it is still to be made out.
    return vec4(light + glow / PAINT, mix(0.30, 0.08, big) * (1.0 - smoothstep(0.05, 0.45, rim)));
}
