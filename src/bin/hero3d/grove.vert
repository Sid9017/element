// Matte Gouache Storybook World Vertex Shader:
// xy of the upper field are the two bend angles. The lower layer
// carries water displacement in metres, moisture and compression.
// vertexTexCoord.y (`stream`) encodes surface class:
//   >  0.0  : Stylized translucent water surface (depth = stream - 1.0)
//   == -0.01: Meadow & cliff terrain (vertexNormal = true terrain normal!)
//   -0.15..-0.45: Sculpted props (vertexNormal = true 3D shading normal, uv.x = base AO / crown weight)
//      -0.20 = matte weathered stone & moss
//      -0.25 = warm living firefly lantern core (emissive)
//      -0.30 = matte gnarled tree bark & mossy roots/logs
//      -0.40 = layered painterly leaf-cluster canopy (with gentle wind sway!)
//   -1.0    : Lush Option 7 emerald meadow grass & wildflower stems (vertexNormal = stalk root)
//   -2.0    : Tall Option 2 swaying Silvergrass / Pampas stalks & feathery plumes (vertexNormal = stalk root)
in vec3 vertexPosition;
in vec4 vertexColor;
in vec2 vertexTexCoord;
in vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 lightVP;
uniform sampler2D texture0;
uniform vec4 grid;      // size, spacing, contact radius, surface elevation
uniform vec4 player;    // hero.x, hero.z, hero.height, hero.time
uniform vec4 mergeInfo; // water_merge, vx, vz, radius
uniform vec4 waterFlow; // x: river flow, y: breeze intensity
out vec3 world;
out vec3 pigment;
out float stream;
out vec3 wave;
out vec3 growth;
out vec3 surfNormal;
out float propAux;
out vec4 vLightSpace;

void main() {
    vec3 p = vertexPosition;
    float flex = vertexTexCoord.x;
    stream = vertexTexCoord.y;
    bool blade = stream < -.5;
    bool isProp = stream < -.12 && stream > -.48;
    bool isTerrain = stream < 0.0 && !isProp && !blade;
    vec2 at = blade ? vertexNormal.xz : p.xz;
    vec2 cell = clamp(at/grid.y+.5*grid.x+.5,vec2(1.5),vec2(grid.x-1.5));
    vec2 uv = cell/vec2(grid.x,2.*grid.x);
    vec2 low = uv+vec2(0.,.5);
    pigment = vertexColor.rgb;
    wave = vec3(0.);
    growth = vec3(0.);
    if (isProp || isTerrain) {
        surfNormal = normalize(vertexNormal + vec3(0., 0.0001, 0.));
    } else {
        surfNormal = vec3(0., 1., 0.);
    }
    propAux = flex;

    if (stream > 0.) {
        vec2 texel = vec2(1.,.5)/grid.x;
        float h = texture(texture0,low).x;
        float sx = texture(texture0,low+vec2(texel.x,0.)).x - texture(texture0,low-vec2(texel.x,0.)).x;
        float sz = texture(texture0,low+vec2(0.,texel.y)).x - texture(texture0,low-vec2(0.,texel.y)).x;
        vec2 grad = vec2(sx,sz)/(2.*grid.y);
        float m = mergeInfo.x;
        if (m > 0.001) {
            vec2 delta = p.xz - player.xy;
            float r = max(0.2, mergeInfo.w * 1.25);
            float d2 = dot(delta, delta);
            float swell = 0.032 * m * exp(-d2 / (r * r));
            h += swell;
            grad += (-2.0 * swell / (r * r)) * delta;
        }
        p.y += h;
        wave = vec3(grad, h);
    } else if (isProp) {
        if (stream < -0.36 && stream > -0.44) {
            vec4 state = texture(texture0, uv);
            float t = player.w;
            float phase = dot(p.xz, vec2(1.7, 2.3)) + p.y * 1.9;
            float flutter = 0.045 * sin(t * 2.4 + phase) + 0.025 * cos(t * 3.7 - phase * 0.7);
            float swayWeight = clamp(flex, 0.25, 1.0);
            p.x += (state.x * 0.14 + flutter) * swayWeight;
            p.z += (state.y * 0.14 + flutter * 0.7) * swayWeight;
            p.y += 0.020 * sin(t * 2.9 + phase) * swayWeight;
        }
    } else if (flex < 0.) {
        p.y += texture(texture0, low).x;
    } else if (stream < 0.) {
        vec4 state = texture(texture0, uv);
        vec4 surface = texture(texture0, low);
        growth = vec3(state.zw, surface.y);
        if (blade) {
            bool isPampas = stream < -1.75;
            float t = player.w;
            float breeze = waterFlow.y;
            vec3 v = p - vertexNormal;
            float seed = fract(dot(vertexNormal.xz, vec2(64.26, 33.25)));
            float stiffness = .84 + .26 * seed;

            // Synchronized diagonal Option 7 wind-gust wave (matching fragment shader cel highlight ribbons!)
            vec2 windDir = normalize(vec2(-0.80, -0.60));
            vec2 windPerp = vec2(-windDir.y, windDir.x);
            float along = dot(vertexNormal.xz, windDir);
            float across = dot(vertexNormal.xz, windPerp);
            float waveWarp = sin(across * 0.26 + t * 0.42) * 1.45
                           + sin(along * 0.14 - across * 0.19 + t * 0.25) * 1.25;
            // Slow, peaceful centered upright breathing sway (ZERO permanent upper-left lean, ZERO flicker!)
            float gustSpeed = 0.60 + breeze * 1.2;
            float gustPhase = (along + waveWarp) * 0.24 - t * gustSpeed * 0.24;
            float gustWave = sin(gustPhase) * 0.5 + 0.5;
            float flutter = sin(t * (isPampas ? 1.55 : 1.25) + seed * 6.283 + along * 0.9) * (isPampas ? 0.048 : 0.026);
            float crossSway = cos(t * 1.05 + seed * 9.1 + across * 0.7) * (isPampas ? 0.042 : 0.024);

            // Centered around zero at rest so blades grow upright & sway smoothly without flickering
            float calmSway = (gustWave - 0.5) * 0.14 + flutter;
            float gustPush = (0.08 + 0.22 * gustWave) * breeze;
            vec2 gustVec = windDir * (calmSway + gustPush) + windPerp * crossSway;
            vec2 totalBend = state.xy + gustVec * (isPampas ? 1.0 : 0.75);

            // Smooth interactive Hero parting + gentle foreground camera-ray parting so Hero's eyes stay 100% clear!
            vec2 fromHero = vertexNormal.xz - player.xy;
            float hDist = length(fromHero);
            float heroLow = 1.0 - smoothstep(0.14, 0.96, player.z);
            float partRad = isPampas ? 1.55 : 0.76;
            float partMask = (1.0 - smoothstep(0.16, partRad, hDist)) * heroLow;
            vec2 partDir = fromHero / max(0.001, hDist);
            // Also part stalks sitting slightly in front of the Hero toward the SE camera (+0.31, +0.95)
            vec2 fgAnchor = player.xy + vec2(0.24, 0.72);
            vec2 fromFg = vertexNormal.xz - fgAnchor;
            float fgDist = length(fromFg);
            float fgMask = (1.0 - smoothstep(0.15, isPampas ? 1.15 : 0.62, fgDist)) * heroLow;
            vec2 fgDir = fromFg / max(0.001, fgDist);
            totalBend += partDir * partMask * (isPampas ? 1.65 : 1.05) + fgDir * fgMask * (isPampas ? 1.25 : 0.55);

            float magnitude = length(totalBend);
            vec2 direction = totalBend / max(.001, magnitude);
            float maxAngle = isPampas ? 1.38 : 1.40;
            float angle = min(maxAngle, magnitude * stiffness * (.34 + .66 * flex) + state.z * .51);
            float stub = .09 + .20 * fract(dot(vertexNormal.xz, vec2(83.33, 17.7)));
            float reach = v.y * mix(1., stub, state.z);
            pigment *= mix(1., .62, state.z * flex);
            p.xz -= v.xz * state.z * .55;
            p.xz += direction * reach * sin(angle);
            float squashY = 1.0 - (isPampas ? 0.56 : 0.74) * max(surface.z, max(partMask, fgMask) * 0.58);
            p.y = vertexNormal.y + reach * cos(angle) * squashY;
            // Subtle sunlit wind-bend modulation (ultra-low contrast so blades never flicker!)
            float glint = sin(angle) * (.32 - .24 * direction.x);
            pigment *= .98 + .06 * glint * flex + .03 * flex;
            wave = vec3(gustWave, partMask, angle);
        }
    }
    world = p;
    vLightSpace = lightVP * vec4(p, 1.0);
    gl_Position = mvp * vec4(p, 1.);
}
