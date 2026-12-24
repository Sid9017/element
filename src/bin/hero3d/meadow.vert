// The meadow (`meadow.rs`): every instance is one square of turf laid over one cell of the ground.
in vec4 vertexPosition; // root in the square, chance, length
in vec4 vertexTexCoord; // blades: share of the length, half width (signed), its direction; others: offset from the tip or root
in vec4 vertexNormal;   // lean as grown (0.5 = upright), width, lightness
in vec4 vertexColor;    // own colour; a = 0 blade, 0.25 litter, 0.5 flower, 1 plume of silvergrass
uniform mat4 mvp;
uniform mat4 lightVP;
uniform vec4 uCell[64];    // corner of the cell, shift of the turf in it
uniform vec4 uChunk;       // corner of the chunk, height its map counts from
uniform sampler2D uMap;    // ground height, blade length, wear (> 0) or silvergrass (< 0), sun on the slope
uniform sampler2D uPlots;  // tone, tallness, raggedness, flowers
uniform sampler2D uFields; // `physics.rs`: height of the water, moisture, charred, heat
uniform sampler2D uTread;  // `tread.rs`: lean of the tips, trodden down, flash
#ifdef LITE
uniform sampler2D uPainting; // the ground under the grass in sun and shade (`lite.rs`)
#else
uniform WHOLE sampler2D uShadow;
#endif
uniform vec4 grid;         // size, spacing, contact radius, surface elevation
uniform vec4 uGridOrigin;
uniform vec4 player;       // hero.x, hero.z, hero.height, hero.time
uniform vec4 forms;
uniform vec4 waterFlow;    // y: breeze
uniform vec4 camPos;
uniform vec4 view;         // xy = what the camera looks at
uniform vec4 uLantern0;
uniform vec4 uLantern1;
out vec3 paint;

const float LEAST = 0.20; // the shortest a middling blade grows
// How far a blade of the greatest width reaches from its middle, or a row of blades in the light tier
#ifdef LITE
const float SPREAD = 0.16;
#else
const float SPREAD = 0.06;
#endif

#ifndef LITE
float sunAt(vec3 at) {
    vec3 q = (lightVP * vec4(at, 1.0)).xyz * 0.5 + 0.5;
    if (q.x < 0.004 || q.x > 0.996 || q.y < 0.004 || q.y > 0.996 || q.z > 0.999) {
        return 1.0;
    }
    return step(q.z - 0.0022, dot(texture(uShadow, q.xy).rgb, vec3(1.0, 1.0 / 255.0, 1.0 / 65025.0)));
}
#endif

vec2 windAt(vec2 root, float chance) {
    const vec2 WIND = vec2(-0.80, -0.60);
    float t = player.w;
    float along = dot(root, WIND);
    float across = dot(root, vec2(0.60, -0.80));
    // Broad slow waves wander over the field. A breeze makes them deeper, never faster: no blade flutters.
    float swell = sin(along * 0.46 - t * 1.05 + 1.5 * sin(across * 0.21 + t * 0.19));
    float ripple = sin(along * 1.55 + across * 0.85 - t * 2.10 + chance * 2.4);
    float breeze = waterFlow.y;
    float crest = swell * 0.5 + 0.5;
    float push = 0.05 + 0.045 * swell + breeze * (0.16 + 0.30 * crest * crest);
    return WIND * push + vec2(0.60, -0.80) * ripple * (0.022 + 0.035 * breeze);
}

vec3 lanternAt(vec3 at, vec4 lantern) {
    float away = distance(at, lantern.xyz);
    float glow = exp(-away * 0.65) * (1.0 - smoothstep(0.1, 5.2, away)) * lantern.w;
    return vec3(1.00, 0.66, 0.18) * glow;
}

void main() {
    paint = vec3(0.0);
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0); // off the picture until this blade is known to stand
    vec4 cell = uCell[gl_InstanceID];
    vec2 root = cell.xy + fract(vertexPosition.xy + cell.zw) * 4.0;
    float chance = fract(vertexPosition.z + cell.z * 5.7 + cell.w * 3.1);
    vec2 mapAt = (root - uChunk.xy) / 32.8 + 0.5 / 41.0;
    vec4 map = texture(uMap, mapAt);
    HALF vec4 plot = texture(uPlots, root / PLOTS);
    bool litter = vertexColor.a > 0.15 && vertexColor.a < 0.40;
    bool flower = vertexColor.a > 0.40 && vertexColor.a < 0.75;
    bool plume = vertexColor.a > 0.75;
    float worn = map.z + (plot.b - 0.5) * 0.46;
    // Feet push pebbles aside: they gather where the grass begins.
    float rim = smoothstep(0.30, 0.46, worn) * mix(1.0, 0.07, smoothstep(0.56, 0.84, worn));
    if ((flower && chance > plot.a) || (plume && chance > -map.z) || (litter && (map.z < 0.01 || chance > rim))) {
        return;
    }
    // Grass ends in a ragged fringe, never in stubble, and does not climb rock: a sheer face often lies between
    // two level points of the map.
    vec2 rise = vec2(texture(uMap, mapAt + vec2(0.0076, 0.0)).x, texture(uMap, mapAt + vec2(0.0, 0.0076)).x) - map.x;
    if (map.y < 0.02 + 0.8 * LEAST * plot.b || dot(rise, rise) > 0.0576) {
        return;
    }
    float size = max(map.y, LEAST) * min(vertexPosition.w * 1.5 * (0.76 + 0.54 * plot.g), 1.40);
    if (map.z > 0.01) {
        size *= 1.0 - smoothstep(0.26, 0.54, worn);
    }
    vec2 cellAt = (root - uGridOrigin.xy) / grid.y + 0.5;
    vec4 field = vec4(0.0);
    if (cellAt.x > 1.5 && cellAt.x < grid.x - 1.5 && cellAt.y > 1.5 && cellAt.y < grid.x - 1.5) {
        field = texture(uFields, cellAt / grid.x);
    }
    // The grid of `tread.rs` wraps around every 16 m: only what is near Hero is meant.
    vec4 tread = texture(uTread, (root + 0.125) / 16.0) * (1.0 - smoothstep(6.4, 7.4, distance(root, player.xy)));
    size *= mix(1.0, 0.10 + 0.22 * chance, field.z) * (1.0 - 0.62 * tread.z);
#ifdef LITE
    size *= smoothstep(17.0, 13.5, distance(root, view.xy)); // beyond, only the painted blades are left
#endif
    if (litter) {
        size = 0.0;
    } else if (size < 0.07) {
        return;
    }
    vec3 foot = vec3(root.x, uChunk.z + map.x, root.y);
    if (veilCuts(veilAt(foot + vec3(0.0, size * 0.5, 0.0), foot.y, camPos.xyz).x)) {
        return;
    }

    float along = max(vertexTexCoord.x, 0.0);
    vec2 bend = (vertexNormal.xy * 2.0 - 1.0) + windAt(root, chance) + tread.xy * (0.86 + 0.28 * chance);
    vec3 at;
    if (litter) {
        at = vertexTexCoord.yzw * 0.25 + vec3(0.0, 0.035, 0.0);
    } else if (flower) {
        at = meadowBlade(1.0, size, bend, vec2(0.0)) + vertexTexCoord.yzw * 0.0625;
    } else {
        vec2 across = vertexTexCoord.zw * (vertexTexCoord.y * vertexNormal.z * SPREAD);
        at = meadowBlade(along, size, bend, across);
#ifdef LITE
        at.y += dot(across, rise) / 0.249; // a row follows the slope it stands on
#endif
    }
    at += foot - vec3(0.0, 0.035, 0.0);

    // One colour per blade, taken from the spot it roots in: neighbours melt into one painted field, and
    // only where a dark clump stands before a light patch do its tips draw a crisp edge.
#ifdef LITE
    HALF vec4 under = texture(uPainting, ((root - uChunk.xy) * (511.0 / 32.0) + 0.5) / 512.0);
    HALF vec3 grass = mix(under.rgb, meadowPatch(meadowTone(foot), plot.r), smoothstep(0.12, 0.40, under.a));
#else
    HALF vec3 grass = meadowPatch(meadowTone(foot), plot.r);
#endif
    grass *= 0.95 + 0.09 * vertexNormal.w;
    HALF vec3 color = grass * mix(vec3(0.90, 0.91, 0.94), vec3(1.09, 1.07, 0.97), along);
    // Where something parts the grass one looks down between the blades.
    color *= 1.0 - 0.42 * min(length(tread.xy), 1.0) * (1.0 - along);
    if (litter) {
        color = vertexColor.rgb * mix(vec3(1.0), vec3(0.84, 0.92, 1.02), smoothstep(42.0, 62.0, foot.y));
    } else if (flower) {
        color = vertexColor.rgb;
    } else if (plume) {
        color = mix(color, vertexColor.rgb, smoothstep(0.12, 0.55, along));
    }
#ifdef LITE
    // The light on the grass is in the painting. Pebbles take theirs from how bright the earth around them is.
    HALF vec3 light = vec3(1.0);
    if (litter) {
        light = mix(vec3(0.56, 0.67, 0.68), vec3(1.02, 1.00, 0.93), smoothstep(0.40, 0.60, under.r));
    }
#else
    float sun = sunAt(foot + vec3(0.0, 0.12, 0.0)) * map.w;
    HALF vec3 light = mix(vec3(0.56, 0.67, 0.68), vec3(1.02, 1.00, 0.93), sun);
#endif
    if (uLantern0.w > 0.01) {
        light += lanternAt(at, uLantern0) * mix(0.55, 1.45, along);
    }
    if (uLantern1.w > 0.01) {
        light += lanternAt(at, uLantern1) * mix(0.50, 1.30, along);
    }
    light += vec3(0.60, 0.72, 0.16) * (tread.w * mix(0.35, 1.25, along));
    color *= light;

    color = mix(color, color * vec3(0.57, 0.83, 0.96), field.y * 0.66);
    color = mix(color, vec3(0.12, 0.093, 0.086) + vec3(0.22, 0.17, 0.14) * chance, smoothstep(0.0, 0.91, field.z));
    color += vec3(1.0, 0.20, 0.025) * (smoothstep(0.40, 0.98, field.w) * (0.22 + 0.78 * chance)
                                     + smoothstep(0.12, 0.60, field.w) * step(0.70, chance) * field.z);

    // Hero's own shade and the glow of his fire, as on the ground (`grove.frag`). Here a blade is in the shade
    // as a whole or not at all, which leaves the shadow an edge as ragged as the grass.
    vec2 fromHero = foot.xz - player.xy;
    float r = grid.z;
    float h = player.z;
    float ragged = length((fromHero - vec2(0.41, 0.24) * (r + h)) * vec2(0.88, 1.0)) / r + (chance - 0.5) * 0.80;
    float umbra = (1.0 - smoothstep(1.02, 1.12 + h * 0.3, ragged)) * (1.0 - smoothstep(0.35, 0.7, foot.y - grid.w - h))
                * (1.0 - smoothstep(0.9, 1.8, grid.w - foot.y));
    color = mix(color, color * vec3(0.42, 0.54, 0.62), umbra * mix(0.92, 0.72, along) / (1.0 + 0.65 * h));
    color += vec3(0.38, 0.11, 0.025) * forms.z * (1.0 - smoothstep(0.0, 2.23 * r, length(fromHero))) / (1.0 + h);

    paint = color;
    gl_Position = mvp * vec4(at, 1.0);
}
