// What stands between the camera and Hero turns translucent. Every world shader cuts it out of the solid
// pass along this one opening, and the veil pass lays it over Hero again, thinned.
uniform vec4 uVeilHero;  // xyz = Hero's centre, w = strength (0..1)
uniform vec4 uVeilPass;  // x = height of the ground under Hero, y = 0 off, 1 solid pass, 2 veil pass, 3 its depth alone, z = foot of the prop being drawn, w = time
uniform vec4 uVeilSlope; // x = how far all of the slope before Hero has opened, not just the spot that hides him (0..1)

// In the depth pass no paint is needed: a shader may stop as soon as it knows what to cut.
bool veilDepthOnly() {
    return uVeilPass.y > 2.5;
}

bool veilPaints() {
    return uVeilPass.y > 1.5 && uVeilPass.y < 2.5;
}

float veilHash(vec2 p) {
    return fract(sin(dot(p, vec2(41.3, 289.1))) * 17453.7);
}

float veilNoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(veilHash(i), veilHash(i + vec2(1.0, 0.0)), f.x),
               mix(veilHash(i + vec2(0.0, 1.0)), veilHash(i + vec2(1.0, 1.0)), f.x), f.y);
}

// x = how translucent `pos` is, y = how far it has dissolved into mist, z = how bright the mist is there.
// `foot` is the height at which it stands.
vec3 veilAt(vec3 pos, float foot, vec3 cam) {
    float ground = uVeilPass.x;
    if (uVeilPass.y < 0.5 || uVeilHero.w <= 0.004 || pos.y < ground + 0.12) {
        return vec3(0.0); // nothing lower than Hero's feet ever hides him
    }
    vec3 toHero = uVeilHero.xyz - cam;
    float heroDist = length(toHero);
    vec3 sight = toHero / max(heroDist, 0.001);
    vec3 ray = pos - cam;
    float along = dot(ray, sight);
    // Measured where the line of sight passes Hero, not at the fragment: everything on one line of sight
    // shares one opening, so near and far layers fade out along the same edge.
    vec3 off = ray * (heroDist / max(along, 0.001)) - sight * heroDist;
    vec3 right = normalize(cross(sight, vec3(0.0, 1.0, 0.0)));
    float dx = dot(off, right);
    float dy = dot(off, cross(right, sight));

    // The ground Hero walks on stays: lanes climb less steeply than this bank, the line of sight more.
    float away = distance(pos.xz, uVeilHero.xz);
    float bank = ground + 0.12 + 0.55 * away;
    float open = (1.0 - smoothstep(0.45, 1.0, length(vec2(dx / 2.6, (dy - 0.55) / 2.05))))
               * smoothstep(-0.95, -0.10, dy)
               * (1.0 - smoothstep(heroDist - 0.90, heroDist - 0.20, along))
               * smoothstep(bank, bank + 0.42, pos.y);
    float mist = 0.0;
    float puff = 0.0;
    if (uVeilSlope.x > 0.0) {
        // Behind the mountain all slopes piled up in front dissolve. What stands on Hero's own lane stays, and so
        // does what lies behind him. `mist.rs` fills the cut.
        float shelf = ground + 0.15 + 0.30 * away;
        float mass = smoothstep(shelf, shelf + 0.6, foot) * uVeilSlope.x;
        float wide = 1.0 - smoothstep(0.55, 1.0, length(vec2(dx / 18.0, (dy - 1.0) / 11.5)));
        float front = 1.0 - smoothstep(heroDist - 3.0, heroDist - 1.0, along);
        mist = mass * front * smoothstep(1.2, 5.0, pos.y - ground);
        open = max(open, max(mass * wide * front, 0.09 * mist));
        if (veilPaints() && mist > 0.0) {
            // The mist hangs still over the spot where the line of sight meets the height of Hero's lane.
            vec2 land = cam.xz + ray.xz * ((ground - cam.y) / min(ray.y, -0.01));
            float t = uVeilPass.w;
            puff = veilNoise(land * 0.34 + vec2(t * 0.05, 0.0)) * 0.65 + veilNoise(land * 0.95 - vec2(0.0, t * 0.08)) * 0.35;
        }
    }
    return vec3(open * uVeilHero.w, mist, puff);
}

// The veil begins a little before the cut: laid over itself it hides the seam and the ink along the edge.
bool veilCuts(float open) {
    return (uVeilPass.y > 1.5) ? open <= 0.004 : (uVeilPass.y > 0.5 && open > 0.03);
}

vec4 veilPaint(vec3 color, vec3 veil) {
    if (!veilPaints()) {
        return vec4(color, 1.0);
    }
    vec3 cloud = mix(vec3(0.80, 0.86, 0.86), vec3(0.97, 0.96, 0.92), smoothstep(0.22, 0.78, veil.z));
    return vec4(mix(color, cloud, veil.y), mix(1.0, mix(0.24, 0.12, veil.y), veil.x));
}
