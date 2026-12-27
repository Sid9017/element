// Ground of the light tier that has no painting: the horizon, and chunks whose turn has not come. Its colour is
// that of `grove.frag`, told per vertex.
in vec3 vertexPosition;
in vec2 vertexTexCoord; // x = how trodden
in vec3 vertexNormal;
in vec4 vertexColor;    // as in `grove.vert`
out vec3 color;
out vec3 patches; // how much brighter the light patches of the meadow are than the dark ones
out vec2 spot;

void main() {
    vec3 world = vertexPosition;
    float worn = vertexTexCoord.x;
    vec3 grass = meadowTone(world);
    vec3 ground = meadowPatch(grass, 0.46);
    float bare = smoothstep(0.38, 0.62, worn) * (1.0 - smoothstep(66.0, 82.0, world.y));
    ground = mix(ground, vec3(0.70, 0.55, 0.37), bare);
    vec3 rock = CLIFF_TONE * mix(vec3(1.0), vec3(0.91, 0.94, 0.99), smoothstep(56.0, 88.0, world.y));
    float sheer = smoothstep(0.82, 0.68, vertexNormal.y + 0.42 * (1.0 - vertexColor.r));
    ground = mix(ground, rock, sheer);
    float white = smoothstep(80.0, 92.0, world.y) * smoothstep(0.40, 0.76, vertexNormal.y);
    ground = mix(ground, SNOW_TONE, white);
    float cool = smoothstep(72.0, 96.0, world.y);
    vec3 shaded = mix(vec3(0.54, 0.66, 0.69), vec3(0.72, 0.82, 0.93), cool);
    vec3 lit = mix(vec3(1.02, 1.00, 0.92), vec3(1.01, 1.02, 1.04), cool);
    vec3 light = mix(shaded, lit, smoothstep(-0.14, 0.30, dot(vertexNormal, SUN_DIR)))
               * (1.0 - vec3(0.36, 0.30, 0.24) * (1.0 - vertexColor.g) + 0.18 * (1.0 - vertexColor.b));
    vec3 gain = vec3(1.0);
    vec3 glow = vec3(0.0);
    haze(world, gain, glow);
    color = ground * light * gain + glow;
    patches = (meadowPatch(grass, 1.0) - meadowPatch(grass, 0.0)) * ((1.0 - bare) * (1.0 - sheer) * (1.0 - white)) * light * gain;
    spot = world.xz / CARPET;
    gl_Position = mvp * vec4(world, 1.0);
#ifdef CUT
    cut(world, world.y, true);
#endif
}
