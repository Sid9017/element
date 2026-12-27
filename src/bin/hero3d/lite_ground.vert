// The ground in the light tier: it shows the painting that `lite.rs` has made of its chunk. Most of the picture is
// ground, so each chunk gets the shader that does no more than it needs: only around Hero there is his shade and what he
// did to the ground (`NEAR`), only high up there is snow (`SNOWY`), and only before him it may be cut open (`CUT`).
in vec3 vertexPosition;
in vec2 vertexTexCoord;    // x = how trodden
in vec3 vertexNormal;
uniform vec4 uChunk;       // corner of the chunk
out vec3 world;
out vec2 at;               // place in the painting
out vec2 brushed;          // place in the strokes
out float lean;            // how far the painted blades reach there
out vec3 gain;
out vec3 glow;
out float metre;           // see `fineness`
flat out float facet;      // above 0 a facet of rock faces sideways rather than towards the camera
#ifdef SNOWY
out float snowy;           // whether bare ground is snow there
#endif
#ifdef NEAR
uniform sampler2D uFields; // `physics.rs`: height of the water, moisture, charred, heat
uniform vec4 grid;         // size, spacing, contact radius, surface elevation
uniform vec4 uGridOrigin;
uniform vec4 forms;
out vec4 shade;            // place in Hero's shade, whose rim lies at 1; how deep it is; the glow of his fire
#endif

void main() {
    world = vertexPosition;
    at = ((world.xz - uChunk.xy) * (511.0 / 32.0) + 0.5) / 512.0;
    brushed = world.xz / CARPET;
    facet = abs(vertexNormal.x) - abs(vertexNormal.z);
    // Only where grass grows does a blade cover what lies behind it: neither on lanes nor at the foot of rocks.
    lean = (CARPET_HEIGHT * 1.34 / 32.0) * clamp(1.0 - 2.4 * vertexTexCoord.x, 0.0, 1.0) * smoothstep(0.80, 0.94, vertexNormal.y);
#ifdef SNOWY
    snowy = smoothstep(72.0, 84.0, world.y);
#endif
    gain = 1.0 + lanternAt(world, uLantern0) + lanternAt(world, uLantern1);
    glow = vec3(0.0);
#ifdef NEAR
    vec2 cell = (world.xz - uGridOrigin.xy) / grid.y + 0.5;
    if (cell.x > 1.5 && cell.x < grid.x - 1.5 && cell.y > 1.5 && cell.y < grid.x - 1.5) {
        vec4 field = textureLod(uFields, cell / grid.x, 0.0);
        float burnt = smoothstep(0.0, 0.91, field.z);
        gain *= mix(vec3(1.0), vec3(0.57, 0.83, 0.96), field.y * 0.66) * (1.0 - 0.86 * burnt);
        glow = vec3(0.10, 0.075, 0.066) * burnt + vec3(1.0, 0.20, 0.025) * (0.6 * smoothstep(0.40, 0.98, field.w));
    }
    float r = grid.z;
    float h = player.z;
    vec2 away = world.xz - player.xy - vec2(0.41, 0.24) * (r * 0.6 + h);
    float below = (1.0 - smoothstep(0.35, 0.7, world.y - grid.w - h)) * (1.0 - smoothstep(0.9, 1.8, grid.w - world.y));
    shade = vec4(away / (r * 1.28 + 0.3 * h), below / (1.0 + 0.65 * h), forms.z * below / (1.0 + h));
#endif
    haze(world, gain, glow);
    gl_Position = mvp * vec4(world, 1.0);
    metre = fineness(vertexNormal);
#ifdef CUT
    cut(world, world.y, true);
#endif
}
