// Whatever stands in the valley, lit per vertex. The materials are those of `grove.vert`.
in vec3 vertexPosition;
in vec4 vertexColor;    // a = how far below the vertex its object stands: (1 - a) * 16 m
in vec2 vertexTexCoord; // x = shade in nooks, y = material
in vec3 vertexNormal;
uniform mat4 mvp;
uniform vec4 waterFlow; // y = breeze
uniform sampler2D uTexMeadow;
uniform sampler2D uTexSnowIce;
out vec3 world;
out vec3 normal;
out vec3 color;
out vec4 glow; // a = how much snow lies on it
out vec3 shade; // place in Hero's shade, whose rim lies at 1; how deep it is
uniform vec4 grid;
flat out float mat;

void main() {
    vec3 p = vertexPosition;
    float open = clamp(vertexTexCoord.x, 0.0, 1.0);
    float foot = p.y - (1.0 - vertexColor.a) * 16.0;
    mat = vertexTexCoord.y;
    normal = vertexNormal;
    vec3 base = vertexColor.rgb;
    float facing = dot(vertexNormal, SUN_DIR);
    vec3 light = daylight(facing);
    float up = vertexNormal.y;
    vec3 snow = textureLod(uTexSnowIce, vec2(0.5), 20.0).rgb;
    float cap = smoothstep(80.0, 92.0, p.y) * smoothstep(0.45, 0.82, up);
    vec3 moss = textureLod(uTexMeadow, vec2(0.5), 20.0).rgb * vec3(0.72, 0.76, 0.62);
    float mossy = smoothstep(0.62, 0.95, up) * (1.0 - smoothstep(65.0, 84.0, p.y));
    if (mat > -0.12) { // decks of ice and of snow
        color = (mat < -0.025 ? vec3(0.87, 1.02, 1.08) : vec3(1.0)) * light;
        cap = 0.0;
    } else if (mat > -0.225) { // stone
        color = mix(vec3(0.62) + base * 0.54, moss * 2.0, mossy * 0.34) * light * mix(0.68, 1.0, open);
    } else if (mat > -0.275) { // the core of a lantern
        float pulse = 0.90 + 0.10 * sin(player.w * 2.8 + p.x * 1.3 + p.z * 0.9);
        color = vec3(1.14, 0.90, 0.46) * pulse;
    } else if (mat > -0.35) { // bark
        color = mix(vec3(0.66) + base * 0.53, moss * 2.4, mossy * 0.40) * light * mix(0.62, 1.0, open);
    } else if (mat > -0.45) { // leaves
        float t = player.w;
        float phase = dot(p.xz, vec2(1.7, 2.3)) + p.y * 1.9;
        float flutter = 0.045 * sin(t * 2.4 + phase) + 0.025 * cos(t * 3.7 - phase * 0.7);
        float weight = clamp(vertexTexCoord.x, 0.25, 1.0);
        p.x += (flutter - 0.11 * waterFlow.y) * weight;
        p.z += (flutter * 0.7 - 0.06 * waterFlow.y) * weight;
        vec3 brush = textureLod(uTexMeadow, vec2(0.5), 20.0).rgb;
        vec3 leaf = mix(base, brush * (base * 1.65 + vec3(0.14)), 0.56);
        color = mix(leaf * vec3(0.46, 0.66, 0.68), leaf * vec3(1.01, 1.05, 0.86), smoothstep(-0.20, 0.34, facing));
        color = mix(color, mix(leaf * vec3(1.16, 1.20, 0.82), vec3(0.76, 0.90, 0.38), 0.30), smoothstep(0.36, 0.80, facing + up * 0.22) * 0.44);
        color = mix(color, snow, smoothstep(82.0, 96.0, p.y) * smoothstep(0.56, 0.88, up) * 0.72) * mix(0.74, 1.02, open);
    } else {
        color = base * light * mix(0.66, 1.0, open);
    }
    if (mat > -0.35 && cap > 0.0) {
        color = mix(color, snow * 1.8 * light, cap * 0.90);
    }
    float h = player.z;
    vec2 away = p.xz - player.xy - vec2(0.41, 0.24) * (grid.z * 0.6 + h);
    shade = vec3(away / (grid.z * 1.28 + 0.3 * h), smoothstep(0.3, 0.8, up) * (1.0 - smoothstep(0.35, 0.7, p.y - grid.w - h)) * (1.0 - smoothstep(0.9, 1.8, grid.w - p.y)) / (1.0 + 0.65 * h));
    vec3 gain = 1.0 + lanternAt(p, uLantern0) + lanternAt(p, uLantern1);
    vec3 mist = vec3(0.0);
    haze(p, gain, mist);
    glow = vec4(mist, mat > -0.35 ? cap * 0.90 : 0.0);
    color *= gain;
    world = p;
    gl_Position = mvp * vec4(p, 1.0);
#ifdef CUT
    cut(p, foot);
#endif
}
