// Light tier, fragment shaders: what stands between the camera and Hero is left out. The rim of the opening is
// strewn like through a sieve, so nothing has to be blended or drawn twice.
#ifdef CUT
in vec4 rim;              // see `lite_vert.glsl`
in vec2 beside;
uniform vec4 uVeilHero;
uniform vec4 uVeilSlope;
uniform vec4 uVeilWindow; // turns the place of a pixel into metres to the right of and above Hero

// How far what is left has dissolved into mist
HALF float opening() {
    if (rim.x <= 0.0) {
        return 0.0; // behind Hero, or beside him
    }
    vec2 q = gl_FragCoord.xy * uVeilWindow.xy + uVeilWindow.zw;
    HALF vec2 small = vec2(q.x / 2.6, (q.y - 0.55) / 2.05);
    HALF float away = length(beside);
    HALF vec4 near = clamp(rim - vec4(0.0, away * 1.31, away * 0.50, 0.0), 0.0, 1.0);
    HALF float open = clamp(1.254 * (1.0 - dot(small, small)), 0.0, 1.0) * clamp((q.y + 0.95) / 0.85, 0.0, 1.0) * near.x * near.y;
    HALF float mist = 0.0;
    HALF float mass = near.z * uVeilSlope.x * clamp(0.35 * rim.x - 0.40, 0.0, 1.0);
    if (mass > 0.0) {
        HALF vec2 wide = vec2(q.x / 18.0, (q.y - 1.0) / 11.5);
        HALF vec2 begun = near.zw * (3.0 - 2.0 * near.zw); // both begin gently
        mass *= begun.x;
        mist = mass * near.w * begun.y;
        open = max(open, max(mass * clamp(1.434 * (1.0 - dot(wide, wide)), 0.0, 1.0), 0.09 * mist));
    }
    float grain = fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy), vec2(0.06711056, 0.00583715))));
    HALF float strewn = open * uVeilHero.w * 1.90 - 0.22; // half open leaves only a sprinkle: Hero must show even close behind a wall
    if (strewn > grain) {
        discard;
    }
    return mist;
}

const HALF vec3 MIST = vec3(0.90, 0.92, 0.90);
#endif
