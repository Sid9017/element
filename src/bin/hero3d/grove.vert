// Matte Gouache Storybook World Vertex Shader (560m × 520m Chunked LOD + Sliding Clipmap):
// vertexTexCoord.y (`stream`) encodes surface class:
//   >  0.0  : Stylized translucent water surface (depth = stream - 1.0); uv.x = 1 a brook of the gorge, 2 the same in a cave
//   -0.01..-0.02: beside the water of the gorge, the nearer the lower
//   == -0.01: Ground: meadow, lanes, rock and snow (vertexNormal = true terrain normal, uv.x = how trodden the ground is, 2 = bare stone of a cave,
//             1 - rgb = how far turf covers it however steep it is, whether it lies in a hollow, on a crest)
//   == -0.04: Slick Alpine Glaze Ice ramp / frost rock
//   -0.15..-0.55: Sculpted props (vertexNormal = true 3D shading normal, uv.x = base AO / crown weight)
//      -0.20 = matte weathered stone & moss
//      -0.25 = warm living firefly lantern core (emissive)
//      -0.30 = matte gnarled tree bark & mossy roots/logs
//      -0.40 = layered painterly leaf-cluster canopy (with gentle wind sway!)
//      -0.50 = plain matte paint: petals, toadstools, cut wood
//      -0.54 = cut stone in its own colour: the slabs of the altar
// The blades that grow on the ground have a shader of their own: `meadow.vert`.
in vec3 vertexPosition;
in vec4 vertexColor;      // a = how far below the vertex its object stands: (1 - a) * 16 m
in vec2 vertexTexCoord;
in vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 lightVP;
uniform sampler2D uFields; // `physics.rs`: height of the water, moisture, charred, heat
uniform vec4 grid;        // size, spacing, contact radius, surface elevation
uniform vec4 uGridOrigin; // xy = sliding physics clipmap world origin
uniform vec4 player;      // hero.x, hero.z, hero.height, hero.time
uniform vec4 mergeInfo;   // water_merge, vx, vz, radius
uniform vec4 waterFlow;   // x: river flow, y: breeze intensity
out vec3 world;
out vec3 pigment;
out float stream;
out vec3 wave;
out vec3 growth;
out vec3 surfNormal;
out float propAux;
out float foot;
out vec4 vLightSpace;

#ifdef BAKE
// Ground alone, dry and unburnt, for the paintings of the light tier
void main() {
    world = vertexPosition;
    pigment = meadowTone(world);
    stream = vertexTexCoord.y;
    wave = 1.0 - vertexColor.rgb;
    growth = vec3(0.0);
    surfNormal = vertexNormal;
    propAux = vertexTexCoord.x;
    foot = world.y;
    vLightSpace = lightVP * vec4(world, 1.0);
    gl_Position = mvp * vec4(world, 1.0);
}
#else
void main() {
    vec3 p = vertexPosition;
    float flex = vertexTexCoord.x;
    stream = vertexTexCoord.y;
    bool isProp = stream < -.12;
    vec2 localCell = (p.xz - uGridOrigin.xy) / grid.y + 0.5;
    bool inClipmap = localCell.x > 1.5 && localCell.x < (grid.x - 1.5) && localCell.y > 1.5 && localCell.y < (grid.x - 1.5);
    vec2 cell = clamp(localCell, vec2(1.5), vec2(grid.x - 1.5));
    vec2 uv = cell / grid.x;
    pigment = (stream < 0. && !isProp) ? meadowTone(p) : vertexColor.rgb;
    foot = p.y - (1.0 - vertexColor.a) * 16.0;
    wave = vec3(0.);
    growth = vec3(0.);
    surfNormal = (stream < 0.) ? normalize(vertexNormal + vec3(0., 0.0001, 0.)) : vec3(0., 1., 0.);
    propAux = flex;

    if (stream > 0.) {
        float texel = 1. / grid.x;
        float h = inClipmap ? texture(uFields, uv).x : 0.0;
        vec2 grad = vec2(0.0);
        if (inClipmap) {
            float sx = texture(uFields, uv + vec2(texel, 0.)).x - texture(uFields, uv - vec2(texel, 0.)).x;
            float sz = texture(uFields, uv + vec2(0., texel)).x - texture(uFields, uv - vec2(0., texel)).x;
            grad = vec2(sx, sz) / (2. * grid.y);
        }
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
            float t = player.w;
            float phase = dot(p.xz, vec2(1.7, 2.3)) + p.y * 1.9;
            float flutter = 0.045 * sin(t * 2.4 + phase) + 0.025 * cos(t * 3.7 - phase * 0.7);
            float swayWeight = clamp(flex, 0.25, 1.0);
            p.x += (flutter - 0.11 * waterFlow.y) * swayWeight;
            p.z += (flutter * 0.7 - 0.06 * waterFlow.y) * swayWeight;
            p.y += 0.020 * sin(t * 2.9 + phase) * swayWeight;
        }
    } else if (flex < 0.) {
        if (inClipmap) {
            p.y += texture(uFields, uv).x;
        }
    } else if (stream < 0.) {
        wave = 1.0 - vertexColor.rgb;
        if (inClipmap) {
            growth = texture(uFields, uv).zwy;
        }
    }
    world = p;
    vLightSpace = lightVP * vec4(p, 1.0);
    gl_Position = mvp * vec4(p, 1.);
}
#endif
