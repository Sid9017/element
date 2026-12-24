// Unit sphere -> constant-volume squash, inertial lean, element silhouettes,
// and seamless liquid meniscus merge when Water form enters a water body.
in vec3 vertexPosition;
uniform mat4 mvp;
uniform vec4 positionTime;
uniform vec4 sizeAlpha;
uniform vec4 motion;     // vx, vz, lift spring, height
uniform vec4 forms;      // water, wind, flame, stone
uniform vec4 waterMerge; // merge (0..1), live_water_y, edge_dist, speed
uniform vec4 morphFx;    // strain, burst_swell, cool_p, ripple
uniform vec4 stoneQuat;  // unit quaternion for physical Earth boulder rolling
uniform vec4 misty;      // how thick the mist is left and right of his feet, left and right of the top of his head
out float distanceToEye;
out vec3 local;
out vec3 normal;
out vec3 shell;
out vec3 worldPos;
#ifdef LITE
// All that is the same everywhere on Hero, or changes evenly, is worked out here: see `lite_actor.frag`.
uniform vec4 uEye;
uniform vec4 face;       // yaw, pitch, blink, morph
uniform vec4 waterFlow;
out vec4 look;
out float above;
out vec4 drift;
flat out vec4 weights;
flat out vec4 eyes;
flat out vec4 lids;
flat out vec4 mood;
flat out vec4 melt;
flat out vec3 creek;
#endif

// Inverse-rotate vector v by unit quaternion q = (x, y, z, w)
vec3 qRotInv(vec4 q, vec3 v) {
    vec3 u = -q.xyz;
    vec3 t = 2.0 * cross(u, v);
    return v + q.w * t + cross(u, t);
}

float smin(float a, float b, float k) {
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

float clipPlane(float cur, vec3 q, vec3 n, float h) {
    float proj = dot(q, n);
    float d = h / max(0.06, proj);
    return smin(cur, d, 0.042);
}

// Asymmetric 14-face hand-chiseled polygonal stone boulder (true flat facets + crisp beveled ridges!)
float stonePolyRadius(vec3 q) {
    float r = 2.0;
    // 6 slightly asymmetric primary rock faces (broad flat bottom at -y)
    r = clipPlane(r, q, vec3( 0.000, -1.000,  0.000), 0.86);
    r = clipPlane(r, q, normalize(vec3( 0.09,  0.99, -0.08)), 0.90);
    r = clipPlane(r, q, normalize(vec3( 0.06,  0.09,  0.99)), 0.88);
    r = clipPlane(r, q, normalize(vec3(-0.08,  0.05, -0.99)), 0.90);
    r = clipPlane(r, q, normalize(vec3( 0.99,  0.06, -0.07)), 0.89);
    r = clipPlane(r, q, normalize(vec3(-0.99, -0.05,  0.08)), 0.87);
    // 8 asymmetric diagonal chiseled chamfer facets
    r = clipPlane(r, q, normalize(vec3( 0.72,  0.62,  0.58)), 0.88);
    r = clipPlane(r, q, normalize(vec3(-0.68,  0.65,  0.60)), 0.93);
    r = clipPlane(r, q, normalize(vec3( 0.66,  0.60, -0.64)), 0.91);
    r = clipPlane(r, q, normalize(vec3(-0.70,  0.62, -0.58)), 0.86);
    r = clipPlane(r, q, normalize(vec3( 0.68, -0.60,  0.62)), 0.90);
    r = clipPlane(r, q, normalize(vec3(-0.64, -0.62,  0.64)), 0.87);
    r = clipPlane(r, q, normalize(vec3( 0.65, -0.64, -0.58)), 0.89);
    r = clipPlane(r, q, normalize(vec3(-0.70, -0.58, -0.60)), 0.94);
    return r;
}

vec3 surface(vec3 d) {
    float t = positionTime.w;
    vec2 v = motion.xy * .25;
    float wet = forms.x, air = forms.y, fire = forms.z, rock = forms.w;
    float strain = morphFx.x;
    float swell = morphFx.y;
    float coolP = morphFx.z;
    float ripple = morphFx.w;
    float squash = 1.0 + motion.z;
    float y = d.y;
    float lobe = sin(d.x*5.0 + t*2.8)*cos(d.z*5.0 - t*1.9);
    vec3 p = d;

    // Chiseled 14-face polygonal stone boulder rotating in world space via stoneQuat!
    if (rock > 0.0) {
        vec3 rockQ = qRotInv(stoneQuat, d);
        vec3 rockP = d * stonePolyRadius(rockQ);
        p = mix(p, rockP, rock);
    }
    float fold = .5+.5*cos(8.0*d.x+t*1.6)*sin(6.0*d.z+t*1.1);
    // Subtle organic straining micro-wobble (smooth low-frequency, zero striping) & Water capillary ripple
    float strainVib = strain * strain * 0.012 * sin(d.x*3.2 + t*48.0) * cos(d.z*3.2 - t*42.0);
    float waterWave = ripple * 0.052 * sin(d.x*5.5 + t*10.5) * cos(d.z*5.5 - t*9.2);
    p *= 1.0 + air*(fold-.5)*.139 + wet*lobe*.034 + .014*lobe*(1.0-rock) + strainVib + waterWave;
    float belly = (1.0-rock)*(.20 + wet*.12)*y;
    p.xz *= (1.0-belly)*(1.06 + wet*.14 + air*.08 - fire*.1 - rock*.02)*inversesqrt(mix(squash, 1.0 + (squash - 1.0)*0.35, rock));
    p.y = (p.y + mix(1.0, 0.94, rock)) * (.90 - wet*.19 - air*.10 + rock*.04) * mix(squash, 1.0 + (squash - 1.0)*0.35, rock);
    // Morph anticipation brace / explosive radial burst swell / heavy petrify squash
    if (swell > 0.0) {
        p.xz *= 1.0 + swell * 0.56;
        p.y *= 1.0 + swell * 0.48;
    } else if (swell < 0.0) {
        p.xz *= 1.0 - swell * 0.55;
        p.y *= 1.0 + swell * 0.45;
    }
    // Flatten only the soft forms touching the floor; the rolling polygonal stone keeps crisp flat facets!
    p.y = max(0.0, p.y - (1.0-smoothstep(.0,.24,motion.w))*.16*(1.0-rock));
    p.y += air*(.24+.095*sin(4.2*t));
    p.xz += v * (y*.17*(1.0-rock) - (1.0-rock)*(.57-.45*air-.3*wet-.4*fire)*pow(clamp(-dot(d.xz,v),0.0,1.05),4.0)
                    * smoothstep(.01,.45,motion.w));
    // Lift the flame on the back of the head so its tips never cross the eyes.
    // Smoothly retract flame tips during Fire cooling (`coolP`) & flare outward during ignition burst!
    float fireAlive = fire * (1.0 - smoothstep(0.0, 0.85, coolP));
    if (fireAlive > 0.0) {
        float fireFlare = 1.0 + max(0.0, swell) * 0.65;
        float up = smoothstep(.1,.98,y*.8-d.z*.6);
        float x = d.x+.09*sin(t*5.2+d.z*4.5);
        float tongue = (.87+.16*sin(t*9.3))*exp(-x*x*20.0)
                     + (.56+.16*sin(t*7.1))*exp(-pow(abs(x+.55),2.)*38.)
                     + (.72+.19*cos(t*8.2))*exp(-pow(abs(x-.54),2.)*42.);
        p.y += fireAlive*up*(.16+.89*tongue)*fireFlare;
        p.xz += fireAlive*up*(vec2(.16*sin(t*5.0)-.12,-.32)-v*.25);
    }

    p *= 0.76;

    // Seamless Water-Body Merge: strictly monotonic Gaussian liquid mound rising
    // straight out of the creek surface — zero fold-over, zero pinch, pure meniscus!
    float m = waterMerge.x;
    if (m > 0.001) {
        float waterLocalY = (waterMerge.y - positionTime.y) / max(0.05, sizeAlpha.x);
        float bob = 0.020 * sin(t * 3.1);
        float headH = 0.52 + bob;
        // u = 0 at outer water rim -> 1 at top crown apex.
        float u = clamp((d.y + 1.0) * 0.5, 0.0, 1.0);
        // Strictly monotonic radius from 1.55 (waterline skirt) down to 0 (crown apex).
        float flaredR = 1.55 * pow(1.0 - u, 0.82);
        // Smooth Gaussian dome + concave capillary meniscus meeting waterLocalY tangentially!
        float dome = exp(-1.85 * flaredR * flaredR);
        float profileY = waterLocalY - 0.006 + headH * dome;

        vec2 radialDir = d.xz / max(0.0001, length(d.xz));
        vec2 mergedXZ = radialDir * flaredR;

        // Gentle swim lean on the emerging head & silky trailing wake in the liquid skirt.
        float spd = length(motion.xy);
        if (spd > 0.05) {
            vec2 fwd = motion.xy / spd;
            float wake = clamp(-dot(radialDir, fwd), 0.0, 1.0);
            mergedXZ += fwd * (0.075 * clamp(spd * 0.25, 0.0, 1.0) * dome);
            mergedXZ -= fwd * (0.34 * clamp(spd * 0.28, 0.0, 1.0) * (1.0 - dome) * wake);
        }
        profileY += 0.007 * sin(d.x * 6.0 + t * 3.8) * cos(d.z * 6.0 - t * 2.9) * dome;

        vec3 merged = vec3(mergedXZ.x, profileY, mergedXZ.y);
        p = mix(p, merged, m);
    }

    return p;
}

#ifdef LITE
void readyForPaint() {
    const float TURN = 6.2831853;
    float t = positionTime.w;
    float a = face.x, shut = face.z;
    float m = waterMerge.x;
    float level = waterMerge.y;
    weights = EACH(forms);
    above = worldPos.y - level;

    // The middle of what the camera sees of him, then his face on it, turned the way he looks
    float onLand = 0.76 * ((0.90 - 0.19 * forms.x - 0.10 * forms.y - 0.04 * forms.w) * (1.0 + motion.z)
                         - 0.16 * (1.0 - forms.w) * (1.0 - smoothstep(0.0, 0.24, motion.w))
                         + forms.y * (0.24 + 0.095 * sin(4.2 * t)));
    float middle = mix(onLand, (level - positionTime.y) / max(0.05, sizeAlpha.x) + 0.25, m);
    vec3 across = normalize(cross(vec3(0.0, 1.0, 0.0), uEye.xyz));
    vec2 disc = vec2(dot(shell, across), dot(shell - vec3(0.0, middle, 0.0), cross(uEye.xyz, across)));
    vec2 gaze = mix(vec2(0.53 * sin(a), 0.46 * sin(face.y) - 0.045 + 0.07 * forms.w), vec2(0.28 * sin(a), 0.14 * sin(face.y) + 0.025), m);
    look = vec4(disc - gaze, disc);
    look.y -= look.x * (0.12 * a + 0.04 * motion.x);

    float turned = cos(a * 0.64);
    eyes = EACH(vec4(mix(0.236, 0.178, m) * cos(a * 0.86),
                     1.0 / (mix(0.101, 0.082, m) * turned),
                     1.0 / mix(mix(0.196 + motion.z * 0.15, 0.025, shut), mix(0.152, 0.020, shut), m),
                     shut));
    vec2 lid = vec2(0.124 * turned, 0.086);
    lids = EACH(vec4(smoothstep(0.08, 0.36, morphFx.x), 0.056 * turned, lid.x, 1.0 / dot(lid, lid)));
    float burst = max(0.0, morphFx.y);
    mood = EACH(vec4(clamp(face.w * 0.72 + burst * 0.85 + morphFx.x * 0.32, 0.0, 1.0), burst * 0.45, clamp(morphFx.z, 0.0, 1.0), mod(5.0 * t, TURN)));
    melt = EACH(vec4(m, sizeAlpha.y, mod(4.0 * t, TURN), mod(t, TURN)));
    creek = EACH(creekTone(waterMerge.z, level));
    drift = creekDrift(vec3(worldPos.x, level, worldPos.z), t, waterFlow.x);
}
#endif

// Blades of grass and banks of snow that went under in the mist no longer hide him: where it is thick he counts as so
// much nearer to the camera that he comes before them. Elsewhere he goes on wading through the grass.
void comeBeforeTheMist(vec3 away) {
    vec2 at = vec2(dot(away.xz, vec2(0.951, -0.310)) / 0.90 + 0.5, (away.y - 0.745 * dot(away.xz, vec2(0.310, 0.951))) / 0.82);
    at = clamp(at, 0.0, 1.0);
    float thick = mix(mix(misty.x, misty.y, at.x), mix(misty.z, misty.w, at.x), at.y);
    vec3 toCamera = vec3(0.2486, 0.5974, 0.7626);
    vec4 nearer = mvp * vec4(worldPos + toCamera * (2.0 * smoothstep(0.1, 0.5, thick)), 1.0);
    gl_Position.z = nearer.z / nearer.w * gl_Position.w;
}

void main() {
    vec3 n = vertexPosition;
    vec3 a = normalize(cross(n, abs(n.y) > .95 ? vec3(1,0,0) : vec3(0,1,0)));
    vec3 b = cross(n,a);
    local = n;
    shell = surface(n);
#ifdef LITE
    // One step to either side will do: a handheld spends more on these than on all else about a point.
    vec3 da = surface(normalize(n+a*.005))-shell;
    vec3 db = surface(normalize(n+b*.005))-shell;
#else
    vec3 da = surface(normalize(n+a*.005))-surface(normalize(n-a*.005));
    vec3 db = surface(normalize(n+b*.005))-surface(normalize(n-b*.005));
#endif
    normal = normalize(cross(da,db));
    worldPos = positionTime.xyz + sizeAlpha.x * shell;
    gl_Position = mvp * vec4(worldPos, 1.);
    distanceToEye = gl_Position.w;
    if (dot(misty, vec4(1.0)) > 0.0) {
        comeBeforeTheMist(worldPos - positionTime.xyz);
    }
#ifdef LITE
    readyForPaint();
#endif
}
