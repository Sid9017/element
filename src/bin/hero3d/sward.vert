// The meadow of the light tier (`sward.rs`). Its points come the way they stand in still air; here the wind bends
// them. A bed in which more is going on is drawn with STIRRED: that is `meadow.vert` without all that never changes.
in vec4 vertexPosition; // from the middle of the bed, in 8 m; w = how high above its foot
in vec4 vertexTexCoord; // where in the cell its row is rooted; sine and cosine of its own ripple
in vec4 vertexNormal;   // own colour; how far along the blade
in vec4 vertexColor;    // share of the own colour, whole for litter; lightness; how damp the shore is; chance
uniform mat4 mvp;
uniform vec4 uBed[3];
#define MIDDLE uBed[0]  // middle of the bed; w = phase of the slow waves there
#define SWELL uBed[1]   // how that phase changes per metre; middle of the bed as seen from what the camera looks at
#define PLACE uBed[2]   // corner of the cell in the painting, and its side
uniform vec4 uPush;     // how far the slow waves push the grass
uniform vec4 uRipple;
uniform sampler2D uPainting; // the ground under the grass in sun and shade (`lite.rs`)
out HALF vec3 paint;

#ifdef STIRRED
uniform sampler2D uFields; // `physics.rs`: height of the water, moisture, charred, heat
uniform sampler2D uTread;  // `tread.rs`: lean of the tips, trodden down, flash
uniform vec4 grid;         // size, spacing, contact radius, surface elevation
uniform vec4 uGridOrigin;
uniform vec4 player;       // hero.x, hero.z, hero.height, hero.time
uniform vec4 forms;
uniform vec4 camPos;
uniform vec4 uLantern0;
uniform vec4 uLantern1;

vec3 lanternAt(vec3 at, vec4 lantern) {
    float away = distance(at, lantern.xyz);
    float glow = exp(-away * 0.65) * (1.0 - smoothstep(0.1, 5.2, away)) * lantern.w;
    return vec3(1.00, 0.66, 0.18) * glow;
}
#endif

void main() {
    vec3 at = vertexPosition.xyz * 8.0;
    float rise = vertexPosition.w * 8.0;
    float along = vertexNormal.a;
    // Beyond 17 m only the painted blades are left: towards there the real ones sink into the ground.
    vec2 off = at.xz + SWELL.zw;
    float left = clamp(2.707 - dot(off, off) * 0.009368, 0.0, 1.0);
    float swell = sin(dot(at.xz, SWELL.xy) + MIDDLE.w);
    vec2 bend = vec2(-0.80, -0.60) * ((uPush.z * swell + uPush.y) * swell + uPush.x)
              + vec2(0.60, -0.80) * dot(vertexTexCoord.zw * 2.0 - 1.0, uRipple.xy);

    // One colour per row, taken from the spot it roots in: neighbours melt into one painted field, and only
    // where a dark clump stands before a light patch do its tips draw a crisp edge.
    HALF vec4 under = textureLod(uPainting, vertexTexCoord.xy * PLACE.z + PLACE.xy, 0.0);
    HALF float share = max(vertexColor.r, clamp((under.a - 0.12) * 3.6, 0.0, 1.0));
    HALF vec3 color = mix(under.rgb, vertexNormal.rgb, share);
    color *= (0.95 + 0.09 * vertexColor.g) * (vec3(0.90, 0.91, 0.94) + vec3(0.19, 0.16, 0.03) * along);
    // The light on the grass is in the painting. Pebbles take theirs from how bright the earth around them is.
    HALF vec3 earth = vec3(0.56, 0.67, 0.68) + vec3(0.46, 0.33, 0.25) * clamp(under.r * 5.0 - 2.0, 0.0, 1.0);
    color *= mix(vec3(1.0), earth, clamp(vertexColor.r * 100.0 - 99.0, 0.0, 1.0));
    float damp = vertexColor.b;

#ifdef STIRRED
    vec2 root = MIDDLE.xz - 2.0 + vertexTexCoord.xy * 4.0;
    vec3 foot = vec3(root.x, MIDDLE.y + at.y - rise, root.y);
    float chance = vertexColor.a;
    vec2 cell = (root - uGridOrigin.xy) / grid.y + 0.5;
    vec4 field = vec4(0.0);
    if (cell.x > 1.5 && cell.x < grid.x - 1.5 && cell.y > 1.5 && cell.y < grid.x - 1.5) {
        field = textureLod(uFields, cell / grid.x, 0.0);
    }
    // The grid of `tread.rs` wraps around every 16 m: only what is near Hero is meant.
    vec4 tread = textureLod(uTread, (root + 0.125) / 16.0, 0.0) * (1.0 - smoothstep(6.4, 7.4, distance(root, player.xy)));
    left *= mix(1.0, 0.10 + 0.22 * chance, field.z) * (1.0 - 0.62 * tread.z);
    // However far a blade is bent, it stays as long as it is.
    vec2 lean = (bend + tread.xy * (0.86 + 0.28 * chance)) * (0.30 + 0.70 * along);
    vec3 up = vec3(lean.x, 1.0, lean.y) * (rise * left * inversesqrt(1.0 + dot(lean, lean)));
    vec2 own = (MIDDLE.xz + at.xz - root) * mix(1.0, left, along);
    // What stands before Hero shrinks to nothing.
    if (veilCuts(veilAt(foot + vec3(0.0, rise * 0.5 / max(along, 0.25), 0.0), foot.y, camPos.xyz).x)) {
        up = vec3(0.0);
        own = vec2(0.0);
    }
    at = foot + vec3(own.x, 0.0, own.y) + up;

    // Where something parts the grass one looks down between the blades.
    color *= 1.0 - 0.42 * min(length(tread.xy), 1.0) * (1.0 - along);
    vec3 light = vec3(1.0);
    if (uLantern0.w > 0.01) {
        light += lanternAt(at, uLantern0) * mix(0.55, 1.45, along);
    }
    if (uLantern1.w > 0.01) {
        light += lanternAt(at, uLantern1) * mix(0.50, 1.30, along);
    }
    light += vec3(0.60, 0.72, 0.16) * (tread.w * mix(0.35, 1.25, along));
    color *= light;
    damp = max(damp, field.y);
#else
    float sway = rise * left * (0.27 + 0.64 * along);
    at.y -= rise * (1.0 - left) + dot(bend, bend) * sway * 0.45;
    at.xz += bend * sway;
    at += MIDDLE.xyz;
#endif
    color *= 1.0 - vec3(0.284, 0.112, 0.026) * damp;

#ifdef STIRRED
    color = mix(color, vec3(0.12, 0.093, 0.086) + vec3(0.22, 0.17, 0.14) * chance, smoothstep(0.0, 0.91, field.z));
    color += vec3(1.0, 0.20, 0.025) * (smoothstep(0.40, 0.98, field.w) * (0.22 + 0.78 * chance)
                                     + smoothstep(0.12, 0.60, field.w) * step(0.70, chance) * field.z);
    // Hero's own shade and the glow of his fire, as on the ground. Here a blade is in the shade as a whole or not
    // at all, which leaves the shadow an edge as ragged as the grass.
    vec2 fromHero = foot.xz - player.xy;
    float r = grid.z;
    float h = player.z;
    float ragged = length((fromHero - vec2(0.41, 0.24) * (r + h)) * vec2(0.88, 1.0)) / r + (chance - 0.5) * 0.80;
    float umbra = (1.0 - smoothstep(1.02, 1.12 + h * 0.3, ragged)) * (1.0 - smoothstep(0.35, 0.7, foot.y - grid.w - h))
                * (1.0 - smoothstep(0.9, 1.8, grid.w - foot.y));
    color = mix(color, color * vec3(0.42, 0.54, 0.62), umbra * mix(0.92, 0.72, along) / (1.0 + 0.65 * h));
    color += vec3(0.38, 0.11, 0.025) * forms.z * (1.0 - smoothstep(0.0, 2.23 * r, length(fromHero))) / (1.0 + h);
#endif
    paint = color;
    gl_Position = mvp * vec4(at, 1.0);
}
