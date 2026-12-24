// Hero in the light tier. He looks as in `actor.frag`, but only the forms he has at this moment are painted, and
// all that is the same everywhere on him comes ready-made from `actor.vert`.
in vec3 local;
in vec3 normal;
in vec4 look;        // place on his face from the middle between the eyes, place on the disc he covers
in float above;      // height above the water he has melted into
in vec4 drift;       // where the two layers of light on the creek have wandered to
flat in vec4 weights;    // water, wind, flame, stone
flat in vec4 eyes;       // half their distance, one over their width and over their height, how far they are closed
flat in vec4 lids;       // how tight they are pinched, then the stroke of each lid
flat in vec4 mood;       // glow of the rim, sparks, how far the fire has cooled, phase of the flames
flat in vec4 melt;       // how far he has melted into the water, how opaque he is, phases of the ripples in him
flat in vec3 creek;      // the water around him
uniform vec4 uEye;       // unit vector towards the camera
uniform vec4 uGloss;     // halfway between that and the sun
uniform sampler2D uNoise;
out HALF vec4 finalColor;

const vec3 SUN = vec3(-0.46092, 0.80160, -0.38076);

float band(float edge, float v) {
    float w = max(0.001, fwidth(v) * 0.65);
    return smoothstep(edge - w, edge + w, v);
}

HALF float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return texture(uNoise, (i + f + 0.5) / 256.0).r;
}

void main() {
    HALF float m = melt.x;
    HALF float skirt = mix(1.0, smoothstep(0.0, 0.055, above), m);
    if (skirt < 0.01) {
        discard;
    }
    vec3 n = normalize(normal);
    float ndl = dot(n, SUN);
    HALF float side = clamp(dot(n, uEye.xyz), 0.0, 1.0);
    HALF float rim = pow(1.0 - side, 2.3);
    float h = max(0.0, dot(n, uGloss.xyz));

    // Eyes, or two lids pinched together: > <
    vec2 at = vec2(abs(look.x) - eyes.x, look.y);
    float smile = 0.022 - 0.88 * abs(at.x);
    float eye = length(vec2(at.x * eyes.y, (at.y - eyes.w * smile) * eyes.z));
    if (lids.x > 0.0) {
        vec2 from = vec2(at.x + lids.y, abs(at.y));
        float share = clamp((from.x * lids.z + from.y * 0.086) * lids.w, 0.0, 1.0);
        eye = mix(eye, length(from - vec2(lids.z, 0.086) * share) * 31.25, lids.x);
    }
    HALF float shine = (0.22 * pow(h, 20.0) + 0.26 * band(0.971, h) + 0.41 * band(0.991, h)) * smoothstep(1.4, 2.7, eye);

    HALF vec3 body = vec3(0.0);
    HALF float ink = 1.0 - dot(weights, vec4(1.0));
    if (ink > 0.001) {
        HALF vec3 tone = mix(vec3(0.022, 0.024, 0.047), vec3(0.068, 0.075, 0.124), smoothstep(-0.16, 0.8, ndl));
        tone += smoothstep(0.34, 0.99, ndl) * vec3(0.048, 0.052, 0.066) + 0.012 * smoothstep(-0.55, 0.05, -local.y) * vec3(1.0, 0.35, 1.0);
        tone += vec3(0.049, 0.066, 0.087) * rim + vec3(0.034, 0.036, 0.032) * max(0.0, -n.y);
        body += tone * (ink * (0.86 + 0.14 * smoothstep(0.0, 0.12, side)));
    }
    if (weights.x > 0.001) {
        HALF vec3 water = mix(vec3(0.025, 0.29, 0.70), vec3(0.09, 0.76, 0.99), smoothstep(0.0, 0.84, ndl));
        water += vec3(0.06, 0.56, 0.44) * smoothstep(0.1, 0.72, -n.y) + 0.35 * rim;
        water += vec3(0.38, 0.68, 0.82) * band(0.54, rim) + 0.71 * shine;
        water += 0.24 * band(0.7, sin(local.x * 11.0 + melt.z + local.z * 7.0) * sin(local.y * 14.0 + melt.w)) * smoothstep(0.15, 0.65, -local.y);
        if (m > 0.0) {
            // Melted into the creek: a skirt that is the creek itself (`lite_water.frag`), out of which his head
            // rises like a drop of deeper water with a wet shine.
            HALF vec3 around = creek + creekLight(noise(drift.xy + vec2(noise(drift.zw) * 0.55, 0.0)));
            HALF vec3 crown = mix(mix(around * vec3(0.56, 0.78, 0.96), vec3(0.05, 0.44, 0.76), 0.48),
                                  mix(around * vec3(0.95, 1.08, 1.12), vec3(0.18, 0.84, 0.95), 0.55), smoothstep(-0.12, 0.82, ndl));
            crown += vec3(0.27, 0.52, 0.55) * (rim * smoothstep(0.055, 0.17, above)) + 0.95 * shine * smoothstep(0.040, 0.13, above);
            water = mix(water, mix(around, crown, smoothstep(0.020, 0.155, above)), m);
        }
        body += water * weights.x;
    }
    if (weights.y > 0.001) {
        HALF vec3 wind = mix(vec3(0.29, 0.74, 0.74), vec3(0.84, 0.96, 0.89), smoothstep(-0.4, 0.8, ndl));
        body += (wind + vec3(0.065, 0.05, 0.04) * band(0.44, ndl) + rim * 0.2) * weights.y;
    }
    if (weights.z > 0.001) {
        HALF float heart = 1.0 - length(vec2(look.z * 1.5, (look.w + 0.19) * 1.32)) + 0.095 * sin(12.0 * local.x - mood.w + local.z * 9.0);
        HALF float hot = heart + mood.y;
        HALF vec3 fire = mix(vec3(0.98, 0.15, 0.035), vec3(1.0, 0.54, 0.045), smoothstep(0.08, 0.42, hot));
        fire = mix(fire, vec3(1.0, 0.88, 0.30), smoothstep(0.39, 0.76, hot)) + rim * vec3(1.0, 0.55, 0.06);
        // Dying embers as the fire goes out
        HALF vec3 ember = mix(vec3(0.78, 0.16, 0.05), vec3(0.10, 0.04, 0.05), clamp(mood.z * (1.50 - 0.35 * clamp(heart, 0.0, 1.0)), 0.0, 1.0));
        body += mix(fire, ember, clamp(mood.z * 1.35, 0.0, 1.0)) * weights.z;
    }
    if (weights.w > 0.001) {
        // Three steps of umber and sandstone, and a light along the chiselled edges
        HALF vec3 stone = mix(vec3(0.25, 0.20, 0.18), vec3(0.48, 0.38, 0.32), band(-0.10, ndl));
        stone = mix(stone, vec3(0.78, 0.58, 0.44), band(0.42, ndl));
        stone += vec3(0.22, 0.18, 0.14) * (clamp(length(fwidth(n)) * 2.2, 0.0, 1.0) * smoothstep(-0.15, 0.75, ndl));
        body += (stone + vec3(0.08, 0.09, 0.10) * rim) * weights.w;
    }
    body = mix(body, vec3(1.0, 0.95, 0.68), mood.x * rim);

    HALF float mask = smoothstep(0.1, 0.3, dot(local, uEye.xyz)) * mix(1.0, smoothstep(0.015, 0.06, above), m);
    HALF vec3 white = mix(vec3(1.0, 0.995, 0.96), vec3(0.063, 0.103, 0.18), weights.y);
    body *= 1.0 - mix(0.42, 0.62, m) * mix(0.58, 0.75, m) * mask * (1.0 - band(1.14, eye));
    body = mix(body, white, mask * (1.0 - band(1.0, eye)));
    finalColor = vec4(body, melt.y * skirt);
}
