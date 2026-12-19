// Unit sphere -> constant-volume squash, inertial lean, element silhouettes,
// and seamless liquid meniscus merge when Water form enters a water body.
in vec3 vertexPosition;
uniform mat4 mvp;
uniform vec4 positionTime;
uniform vec4 sizeAlpha;
uniform vec4 motion;     // vx, vz, lift spring, height
uniform vec4 forms;      // water, wind, flame, stone
uniform vec4 waterMerge; // merge (0..1), live_water_y, edge_dist, speed
out float distanceToEye;
out vec3 local;
out vec3 normal;
out vec3 shell;
out vec3 worldPos;

vec3 surface(vec3 d) {
    float t = positionTime.w;
    vec2 v = motion.xy * .25;
    float wet = forms.x, air = forms.y, fire = forms.z, rock = forms.w;
    float squash = 1.0 + motion.z;
    float y = d.y;
    float lobe = sin(d.x*5.0 + t*2.8)*cos(d.z*5.0 - t*1.9);
    vec3 p = d;

    // Continuous superellipsoid limit for a softened, heavy stone.
    vec3 p6 = pow(abs(d), vec3(6.0));
    p = mix(p, d*pow(p6.x+p6.y+p6.z,-1.0/6.0)*.91, rock);
    float fold = .5+.5*cos(8.0*d.x+t*1.6)*sin(6.0*d.z+t*1.1);
    p *= 1.0 + air*(fold-.5)*.139 + wet*lobe*.034 + .014*lobe*(1.0-rock);
    float belly = (1.0-rock)*(.20 + wet*.12)*y;
    p.xz *= (1.0-belly)*(1.06 + wet*.14 + air*.08 - fire*.1 - rock*.04)*inversesqrt(squash);
    p.y = (p.y + 1.0) * (.90 - wet*.19 - air*.10 - rock*.04)*squash;
    // Flatten only the area touching the floor.
    p.y = max(0.0, p.y - (1.0-smoothstep(.0,.24,motion.w))*.16*(1.0-rock));
    p.y += air*(.24+.095*sin(4.2*t));
    p.xz += v * (y*.17 - (1.0-rock)*(.57-.45*air-.3*wet-.4*fire)*pow(clamp(-dot(d.xz,v),0.0,1.05),4.0)
                    * smoothstep(.01,.45,motion.w));
    // Lift the flame on the back of the head so its tips never cross the eyes.
    float up = smoothstep(.1,.98,y*.8-d.z*.6);
    float x = d.x+.09*sin(t*5.2+d.z*4.5);
    float tongue = (.87+.16*sin(t*9.3))*exp(-x*x*20.0)
                 + (.56+.16*sin(t*7.1))*exp(-pow(abs(x+.55),2.)*38.)
                 + (.72+.19*cos(t*8.2))*exp(-pow(abs(x-.54),2.)*42.);
    p.y += fire*up*(.16+.89*tongue);
    p.xz += fire*up*(vec2(.16*sin(t*5.0)-.12,-.32)-v*.25);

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

void main() {
    vec3 n = vertexPosition;
    vec3 a = normalize(cross(n, abs(n.y) > .95 ? vec3(1,0,0) : vec3(0,1,0)));
    vec3 b = cross(n,a);
    vec3 da = surface(normalize(n+a*.005))-surface(normalize(n-a*.005));
    vec3 db = surface(normalize(n+b*.005))-surface(normalize(n-b*.005));
    normal = normalize(cross(da,db));
    local = n;
    shell = surface(n);
    worldPos = positionTime.xyz + sizeAlpha.x * shell;
    gl_Position = mvp * vec4(worldPos, 1.);
    distanceToEye = gl_Position.w;
}
