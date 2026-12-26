// Light tier, vertex shaders: light and air are worked out per vertex and handed on as `color * gain + glow`.
const vec3 SUN_DIR = vec3(-0.56053, 0.74070, -0.37035);
uniform mat4 mvp;
uniform vec4 uPixel;    // metres one pixel covers a metre before the camera; one over the square of how far `mvp`
                        // draws things out sideways and upwards
uniform vec4 view;      // xy = what the camera looks at
uniform vec4 player;    // hero.x, hero.z, hero.height, hero.time
uniform vec4 uLantern0; // xyz = where, w = how bright
uniform vec4 uLantern1;

vec3 lanternAt(vec3 at, vec4 lantern) {
    if (lantern.w <= 0.01) {
        return vec3(0.0);
    }
    float away = distance(at, lantern.xyz);
    float flicker = 0.92 + 0.08 * sin(player.w * 5.2 + at.x * 0.9);
    return vec3(1.00, 0.66, 0.18) * (exp(-away * 0.88) * (1.0 - smoothstep(0.1, 4.4, away)) * lantern.w * 0.62 * flicker);
}

// Haze over whatever lies far from the camera's target.
void haze(vec3 at, inout vec3 gain, inout vec3 glow) {
    float far = smoothstep(58.0, 230.0, distance(at.xz, view.xy)) * 0.40;
    vec3 mist = mix(vec3(0.70, 0.87, 0.86), vec3(0.80, 0.90, 0.96), smoothstep(45.0, 100.0, at.y));
    gain *= 1.0 - far;
    glow = glow * (1.0 - far) + mist * far;
}

// Sun and sky on whatever stands in the valley.
vec3 daylight(float facing) {
    vec3 light = mix(vec3(0.42, 0.58, 0.72), vec3(1.02, 0.99, 0.91), smoothstep(-0.14, 0.30, facing));
    return mix(light, vec3(1.12, 1.08, 0.95), smoothstep(0.48, 0.84, facing) * 0.28);
}

// How many metres one pixel covers, as a power of 2, on a surface that faces `normal`: so fine a texture has to be
// there. In the pixel shader neighbours may take different branches, and then no texture can tell by itself.
// To be called once `gl_Position` is known, by what stands in the valley as it is.
float fineness(vec3 normal) {
    vec3 facing = (mvp * vec4(normal, 0.0)).xyw; // to the right, up, and away from the camera
    facing *= facing;
    float slant = max(facing.x * uPixel.y, facing.y * uPixel.z) / max(facing.z, 0.03);
    return log2(gl_Position.w * uPixel.x) + 0.5 * log2(1.0 + slant);
}

#ifdef CUT
// The opening before Hero, see `veil.glsl`. `rim` tells how far a spot lies before Hero, how high above the ground
// he walks on, how high its foot stands above his lane, and how high it rises towards the mist. Each counts
// evenly over every triangle; between 0 and 1 the opening fades in. The second and third count less the farther
// the spot is from Hero.
uniform vec4 camPos;
uniform vec4 uVeilHero;
uniform vec4 uVeilPass;
uniform vec4 uVeilSlope;
out vec4 rim;
out vec2 beside;

// To be called once `gl_Position` is known. `small`: all triangles around are much smaller than the opening.
void cut(vec3 at, float foot, bool small) {
    float ground = uVeilPass.x;
    vec3 sight = uVeilHero.xyz - camPos.xyz;
    float heroDist = length(sight);
    sight /= heroDist;
    vec3 ray = at - camPos.xyz;
    float along = dot(ray, sight);
    rim = vec4((heroDist - 0.20 - along) / 0.70, (at.y - ground - 0.12) / 0.42, (foot - ground - 0.15) / 0.60, (at.y - ground - 1.2) / 3.8);
    beside = at.xz - uVeilHero.xz;
    // What lies well within the opening is moved out of the picture, so that no pixel of it costs anything.
    // Never close to Hero, where triangles that end behind him would come to lie before him, nor close to the
    // camera, where one triangle spans half the picture. A broad triangle would leave a hole far beyond the opening.
    if (small && rim.x > 4.0 && along > 6.0) {
        vec3 off = ray * (heroDist / along) - sight * heroDist;
        vec3 right = normalize(cross(sight, vec3(0.0, 1.0, 0.0)));
        vec2 q = vec2(dot(off, right), dot(off, cross(right, sight)));
        vec2 near = vec2(q.x / 2.6, (q.y - 0.55) / 2.05);
        float away = length(beside);
        vec3 most = clamp(vec3(rim.y - away * 1.31, rim.z - away * 0.50, (q.y + 0.95) / 0.85), 0.0, 1.0);
        float open = clamp(1.254 * (1.0 - dot(near, near)), 0.0, 1.0) * most.x * most.z;
        if (uVeilSlope.x > 0.0) {
            vec2 wide = vec2(q.x / 18.0, (q.y - 1.0) / 11.5);
            open = max(open, most.y * uVeilSlope.x * clamp(1.434 * (1.0 - dot(wide, wide)), 0.0, 1.0));
        }
        if (open * uVeilHero.w > 0.95) {
            gl_Position.z = -1.01 * gl_Position.w;
        }
    }
}
#endif
