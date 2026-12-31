// Creeks and pools in the light tier.
in vec3 vertexPosition;
in vec4 vertexColor;       // in the gorge: which way it runs, and how fast
in vec2 vertexTexCoord;    // y = 1 + depth, below 1 past the shoreline; x = 1 a brook of the gorge, 2 the same in a cave
uniform sampler2D uFields;
uniform vec4 grid;
uniform vec4 uGridOrigin;
uniform vec4 mergeInfo;    // how far Hero has melted into the water, his velocity, his radius
uniform vec4 waterFlow;
out vec3 world;
out vec4 carried;          // where its pattern has got to, in two layers that take turns
out vec4 bed;              // the colour of its bed; a = 0 in the valley, 1 in the gorge
out vec2 turns;            // which of the two layers is seen; how fast the water runs
out float depth;
out float wave;
out vec4 drift;            // where the two layers of light have wandered to
out vec3 shade;            // place in Hero's shade, whose rim lies at 1; how deep it is
out vec2 fromHero;
flat out vec3 melt;        // how far he has melted into the water, one over his radius, phase of the rings around him

void main() {
    vec3 p = vertexPosition;
    depth = vertexTexCoord.y - 1.0;
    wave = 0.0;
    vec2 cell = (p.xz - uGridOrigin.xy) / grid.y + 0.5;
    if (cell.x > 1.5 && cell.x < grid.x - 1.5 && cell.y > 1.5 && cell.y < grid.x - 1.5) {
        wave = textureLod(uFields, cell / grid.x, 0.0).x;
    }
    if (mergeInfo.x > 0.001) {
        vec2 away = p.xz - player.xy;
        float r = max(0.2, mergeInfo.w * 1.25);
        wave += 0.032 * mergeInfo.x * exp(-dot(away, away) / (r * r));
    }
    p.y += wave;
    float t = player.w;
    vec2 run = (vertexColor.rg * 2.0 - 1.0) * (vertexColor.b * 4.0);
    float first = fract(t / 2.4), second = fract(first + 0.5);
    carried = vec4(p.xz - run * (first * 2.4), p.xz - run * (second * 2.4) + 5.3) * 3.1;
    turns = vec2(abs(2.0 * first - 1.0), length(run));
    bed = vec4(vertexTexCoord.x > 1.5 ? vec3(0.29, 0.38, 0.41) : vec3(0.37, 0.39, 0.30), min(vertexTexCoord.x, 1.0));
    drift = creekDrift(vertexPosition, t, waterFlow.x);
    float h = max(0.0, player.z + grid.w - p.y); // he may sit on something above the water
    vec2 away = p.xz - player.xy - vec2(0.41, 0.24) * (grid.z * 0.6 + h);
    float near = (1.0 - smoothstep(0.35, 0.7, p.y - grid.w - player.z)) * (1.0 - smoothstep(0.9, 1.8, grid.w - p.y));
    shade = vec3(away / (grid.z * 1.28 + 0.3 * h), (1.0 - 0.97 * mergeInfo.x) * near / (1.0 + 0.65 * h));
    fromHero = p.xz - player.xy;
    melt = EACH(vec3(mergeInfo.x, 1.0 / max(0.18, mergeInfo.w), mod(t * 2.8, 6.2831853)));
    world = p;
    gl_Position = mvp * vec4(p, 1.0);
}
