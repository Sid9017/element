// Soft ink, translucent water (synchronized with 3-layer flowmap + Voronoi caustics +
// perspective specular glints), cloud, fire and stone.
in float distanceToEye;
uniform vec4 filmView;
uniform vec4 camPos;
in vec3 local;
in vec3 normal;
in vec3 shell;
in vec3 worldPos;
uniform vec4 sizeAlpha;
uniform vec4 motion;
uniform vec4 forms;
uniform vec4 face;       // yaw, pitch, blink, morph
uniform vec4 positionTime;
uniform vec4 waterMerge; // merge (0..1), live_water_y, edge_dist, speed
uniform vec4 morphFx;    // strain, burst_swell, cool_p, ripple
out vec4 finalColor;

float band(float edge, float v) {
    float w = max(.001, fwidth(v)*.65);
    return smoothstep(edge-w, edge+w, v);
}

float hash(vec2 p) {
    vec3 q = fract(p.xyx*vec3(.1031,.1030,.0973));
    q += dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}

vec2 hash2(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * vec3(.1031, .1030, .0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f*f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2(1.,0.)),f.x),
               mix(hash(i+vec2(0.,1.)),hash(i+vec2(1.)),f.x),f.y);
}

vec2 noiseGrad(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3. - 2. * f);
    vec2 du = 6. * f * (1. - f);
    float a = hash(i), b = hash(i + vec2(1., 0.)), c = hash(i + vec2(0., 1.)), d = hash(i + vec2(1., 1.));
    return vec2(du.x * (b - a + (a - b - c + d) * u.y), du.y * (c - a + (a - b - c + d) * u.x));
}

float voronoiEdge(vec2 p) {
    vec2 n = floor(p), f = fract(p);
    float d1 = 8.0, d2 = 8.0;
    for (int j = -1; j <= 1; j++) {
        for (int i = -1; i <= 1; i++) {
            vec2 g = vec2(float(i), float(j));
            vec2 r = g + hash2(n + g) - f;
            float d = dot(r, r);
            if (d < d1) { d2 = d1; d1 = d; }
            else if (d < d2) { d2 = d; }
        }
    }
    return sqrt(d2) - sqrt(d1);
}

// Identical 3-layer flowmap + Voronoi caustics + perspective sparkle creek match from grove.frag!
vec3 matchCreek(vec2 p, float t, float depth, vec3 V, vec3 L) {
    vec2 flow = vec2(-0.14 + 0.10 * sin(p.y * 0.7), 0.72);
    vec2 dc = p - vec2(-11.6, -10.2);
    float lc = length(dc);
    flow += (dc / max(0.12, lc)) * (1.55 * exp(-lc * lc * 0.35));
    vec2 dw = p - vec2(-9.8, -7.2);
    float lw = length(dw);
    flow += (dw / max(0.12, lw)) * (1.25 * exp(-lw * lw * 0.55));

    float pA = fract(t * 0.36), pB = fract(t * 0.36 + 0.5);
    float wA = 1.0 - abs(1.0 - 2.0 * pA), wB = 1.0 - abs(1.0 - 2.0 * pB);
    vec2 uvA = p - flow * pA * 0.95;
    vec2 uvB = p - flow * pB * 0.95 + vec2(3.7, 5.1);
    vec2 micro = (noiseGrad(uvA * 2.6) * 0.72 + noiseGrad(uvA * 5.2 + vec2(1.4, -2.1)) * 0.28) * wA
               + (noiseGrad(uvB * 2.6) * 0.72 + noiseGrad(uvB * 5.2 + vec2(-1.7, 2.3)) * 0.28) * wB
               + noiseGrad(p * 3.8 + vec2(t * 0.45, -t * 0.32)) * 0.18;
    vec3 N = normalize(vec3(-micro.x * 0.145, 1.0, -micro.y * 0.145));
    vec3 Lwater = normalize(vec3(-0.76, 0.53, -0.37));
    vec3 H = normalize(Lwater + V);

    vec2 refracted = p + N.xz * 0.15;
    float shallow = 1.0 - smoothstep(0.05, 1.55, depth);
    float midDeep = smoothstep(0.06, 2.35, depth + 0.08 * noise(refracted * 1.4 - flow * t * 0.2));
    float bedTex = noise(refracted * 3.4) * 0.68 + noise(refracted * 7.2) * 0.32;
    vec3 bedColor = mix(vec3(0.32, 0.64, 0.55), vec3(0.56, 0.75, 0.61), bedTex);
    vec3 col = mix(vec3(0.22, 0.75, 0.73), vec3(0.045, 0.42, 0.59), midDeep);
    col = mix(col, mix(col, bedColor, 0.36), shallow * 0.72);

    vec2 cUv1 = refracted * 1.85 - flow * t * 0.22;
    vec2 cUv2 = refracted * 2.20 * mat2(0.88, -0.47, 0.47, 0.88) - flow * t * 0.16 + vec2(1.9, -2.3);
    float v1 = 1.0 - smoothstep(0.015, 0.115, voronoiEdge(cUv1));
    float v2 = 1.0 - smoothstep(0.015, 0.125, voronoiEdge(cUv2));
    float caustic = clamp((v1 + v2) * 0.46 + v1 * v2 * 0.65, 0.0, 1.0);
    col += vec3(0.24, 0.44, 0.40) * caustic * mix(0.07, 0.48, shallow);

    float ndh = max(0.0, dot(N, H));
    float fresnel = pow(1.0 - max(0.0, dot(N, V)), 3.2);
    col = mix(col, vec3(0.46, 0.80, 0.88), fresnel * 0.28);
    col += clamp(dot(N, Lwater) - 0.53, -0.14, 0.14) * vec3(0.42, 0.54, 0.52);
    float specFw = clamp(fwidth(ndh) * 1.8, 0.006, 0.028);
    float specBand = smoothstep(0.968 - specFw, 0.990 + specFw, ndh);
    col += vec3(1.0, 0.97, 0.86) * (specBand * 0.34);
    return col;
}

vec3 applyCanopy(vec3 col, vec2 p, float t) {
    vec2 q = p + vec2(.10 * sin(t * .32 + p.y * 0.45), .06 * cos(t * .42 + p.x * 0.45));
    float canopy = noise(q * .32) + .22 * noise(q * 1.10);
    float shade = smoothstep(.70, .98, canopy) * .54;
    return mix(col, col * vec3(.56, .75, .88) + vec3(.018, .038, .064), shade);
}

void main() {
    if(sizeAlpha.z>.5){
        float z=gl_FragCoord.z*255.;
        finalColor=vec4(floor(z)/255.,fract(z),0.,1.);
        return;
    }
    vec3 n = normalize(normal);
    vec3 d = normalize(local);
    // True perspective view vector from worldPos to camera!
    vec3 V = normalize(filmView.w > 0. ? filmView.xyz : (camPos.xyz - worldPos));
    vec3 L = normalize(vec3(-.46, .80, -.38));
    vec3 H = normalize(L + V);
    float t = positionTime.w;
    float ndl = dot(n, L);
    float view = clamp(dot(n, V), 0., 1.);
    float rim = pow(1. - view, 2.3);
    float top = smoothstep(.34, .99, ndl);
    float base = smoothstep(-.55, .05, -d.y);
    float h = max(0., dot(n, H));

    float m = waterMerge.x;
    float waterLocalY = (waterMerge.y - positionTime.y) / max(0.05, sizeAlpha.x);

    float cyLand = .76*((.90-.19*forms.x-.10*forms.y-.04*forms.w)*(1.+motion.z)
                     -.16*(1.-forms.w)*(1.-smoothstep(0.,.24,motion.w))
                     +forms.y*(.24+.095*sin(4.2*t)));
    float cyMerged = waterLocalY + 0.25;
    float cy = mix(cyLand, cyMerged, m);

    vec3 across=normalize(cross(vec3(0.,1.,0.),V));
    vec2 screen = vec2(dot(shell,across),dot(shell-vec3(0.,cy,0.),cross(V,across)));
    float a = face.x;
    vec2 gaze = vec2(.53*sin(a),.46*sin(face.y)-.045+.07*forms.w);
    gaze = mix(gaze, vec2(.28*sin(a), .14*sin(face.y) + 0.025), m);
    vec2 uv = screen-gaze;
    uv.y -= uv.x*(.12*a+.04*motion.x);
    uv.x = abs(uv.x) - mix(.236, .178, m)*cos(a*.86);
    float smile = .022 - .88*abs(uv.x);
    float eyeW = mix(.101, .082, m) * cos(a*.64);
    float eyeH = mix(mix(.196+motion.z*.15,.025,face.z), mix(.152,.020,face.z), m);
    float eyeOval = length(vec2(uv.x/eyeW, (uv.y-face.z*smile)/eyeH));
    // Straining `> <` chevron squint (mirrored in abs(uv.x) & abs(uv.y), apex pointing inward toward nose!)
    float strainAmt = smoothstep(0.08, 0.36, morphFx.x);
    vec2 cp = vec2(uv.x, abs(uv.y));
    vec2 ca = vec2(-0.056 * cos(a * .64), 0.0);
    vec2 cb = vec2(0.068 * cos(a * .64), 0.086);
    vec2 cba = cb - ca;
    float ch = clamp(dot(cp - ca, cba) / max(0.0001, dot(cba, cba)), 0.0, 1.0);
    float chevDist = length(cp - ca - cba * ch) / 0.032;
    float eye = mix(eyeOval, chevDist, strainAmt);
    float shine = (.22*pow(h,20.)+.26*band(.971,h)+.41*band(.991,h))*smoothstep(1.4,2.7,eye);

    vec3 ink = mix(vec3(.022,.024,.047),vec3(.068,.075,.124),smoothstep(-.16,.8,ndl));
    ink += top*vec3(.048,.052,.066) + .012*base*vec3(1.,.35,1.);
    ink += vec3(.049,.066,.087)*rim + vec3(.034,.036,.032)*max(0.,-n.y);
    ink *= .86+.14*smoothstep(.0,.12,view);

    vec3 waterLand = mix(vec3(.025,.29,.70),vec3(.09,.76,.99),smoothstep(.0,.84,ndl));
    waterLand += vec3(.06,.56,.44)*smoothstep(.1,.72,-n.y) + .35*rim;
    waterLand += vec3(.38,.68,.82)*band(.54,rim)+.71*shine;
    waterLand += .24*band(.7,sin(d.x*11.+t*4.+d.z*7.)*sin(d.y*14.+t))*smoothstep(.15,.65,-d.y);

    float above = worldPos.y - waterMerge.y;
    vec3 water = waterLand;
    if (m > 0.0) {
        // Merged in water: seamless skirt melting into the 3-layer creek, rising into a clearly
        // readable, cute translucent cerulean-aqua head dome with wet crown shine!
        vec3 creekBase = matchCreek(worldPos.xz, t, waterMerge.z, V, L);
        float domeGrad = smoothstep(0.020, 0.155, above);
        // Gentle deeper sapphire-teal shade on the curved cheek + luminous sea-glass highlight on top crown
        // so the emerging head silhouette reads effortlessly while the skirt remains 100% seamless!
        vec3 crownDark = mix(creekBase * vec3(0.56, 0.78, 0.96), vec3(0.05, 0.44, 0.76), 0.48);
        vec3 crownLit = mix(creekBase * vec3(0.95, 1.08, 1.12), vec3(0.18, 0.84, 0.95), 0.55);
        vec3 crown = mix(crownDark, crownLit, smoothstep(-0.12, 0.82, ndl));
        crown += vec3(0.48, 0.92, 0.98) * rim * 0.56 * smoothstep(0.055, 0.17, above);
        crown += 0.95 * shine * smoothstep(0.040, 0.13, above);
        vec3 waterMerged = mix(creekBase, crown, domeGrad);
        waterMerged = applyCanopy(waterMerged, worldPos.xz, t);
        water = mix(waterLand, waterMerged, m);
    }

    vec3 wind = mix(vec3(.29,.74,.74),vec3(.84,.96,.89),smoothstep(-.4,.8,ndl));
    wind += vec3(.065,.05,.04)*band(.44,ndl)+rim*.2;

    float center = 1.-length(vec2(screen.x*1.5, (screen.y+.19)*1.32)) + .095*sin(12.*d.x-5.*t+d.z*9.);
    float igniteFlash = max(0., morphFx.y) * 0.45;
    vec3 fire = mix(vec3(.98,.15,.035),vec3(1.,.54,.045),smoothstep(.08,.42,center + igniteFlash));
    fire = mix(fire,vec3(1.,.88,.30),smoothstep(.39,.76,center + igniteFlash));
    fire += rim*vec3(1.,.55,.06);
    // Dying ember shift when extinguishing Fire back to Origin Ink (`cool_p`)
    if (morphFx.z > 0.001) {
        float cpCool = clamp(morphFx.z, 0.0, 1.0);
        vec3 ember = mix(vec3(.78,.16,.05), vec3(.10,.04,.05), clamp(cpCool * 1.15 + (1.0 - clamp(center, 0.0, 1.0)) * 0.35 * cpCool, 0.0, 1.0));
        fire = mix(fire, ember, clamp(cpCool * 1.35, 0.0, 1.0));
    }

    // Bold crack-free 3-tone stepped polygonal iron-umber & sandstone rock shading + crisp bevel edge highlight!
    vec3 stoneDark = vec3(.25, .20, .18);
    vec3 stoneMid  = vec3(.48, .38, .32);
    vec3 stoneLit  = vec3(.78, .58, .44);
    vec3 stone = mix(stoneDark, stoneMid, band(-0.10, ndl));
    stone = mix(stone, stoneLit, band(0.42, ndl));
    // Subtle sunlit top-bevel catchlight along chiseled polygon edges
    float edgeCrease = clamp(length(fwidth(n)) * 2.2, 0.0, 1.0);
    stone += vec3(.22, .18, .14) * edgeCrease * smoothstep(-0.15, 0.75, ndl);
    stone += vec3(.08, .09, .10) * rim;

    vec3 body = ink * max(0.,1.-dot(forms,vec4(1.))) + forms.x*water + forms.y*wind + forms.z*fire + forms.w*stone;
    float rimGlow = clamp(face.w * 0.72 + max(0., morphFx.y) * 0.85 + morphFx.x * 0.32, 0.0, 1.0);
    body = mix(body, vec3(1.,.95,.68), rimGlow * rim);
    float mask = smoothstep(.1,.3,dot(d,V)) * mix(1.0, smoothstep(0.015, 0.06, above), m);
    vec3 white = mix(vec3(1.,.995,.96),vec3(.063,.103,.18),forms.y);
    body = mix(body, body * mix(.58, .38, m), mask * (1. - band(1.14, eye)) * mix(.58, .75, m));
    body = mix(body,white,mask*(1.-band(1.,eye)));

    if (filmView.w>0.) {
        vec3 cel=mix(vec3(.039,.052,.099),vec3(.089,.093,.157),smoothstep(-.214,-.174,ndl));
        cel+=vec3(.078,.096,.117)*smoothstep(.54,.583,ndl);
        cel+=vec3(.061,.075,.099)*smoothstep(.72,.79,rim)*top;
        vec3 forward=vec3(sin(a)*cos(face.y),sin(face.y),cos(a)*cos(face.y));
        vec3 tangent=vec3(cos(a),0.,-sin(a));
        vec2 paint=vec2(dot(d,tangent),dot(d,cross(forward,tangent)));
        paint.x=abs(paint.x)-.29;
        float arc=.035-.82*abs(paint.x);
        float inkEye=length(vec2(paint.x/.123,(paint.y-face.z*arc)/mix(.266,.035,face.z)));
        body=mix(cel,white,smoothstep(.05,.2,dot(d,forward))*(1.-band(1.,inkEye)));
        finalColor = vec4(body,filmView.w/(filmView.w+distanceToEye));
    } else {
        float skirtAlpha = smoothstep(0.0, 0.055, above);
        float outAlpha = mix(sizeAlpha.y, sizeAlpha.y * skirtAlpha, m);
        if (m > 0.05 && outAlpha < 0.01) discard;
        finalColor = vec4(body, outAlpha);
    }
}
