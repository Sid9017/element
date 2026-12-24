in vec3 world;
in HALF vec3 normal;
in HALF vec3 color;
in HALF vec4 glow;
in HALF vec3 shade;
flat in HALF float mat;
uniform sampler2D uTexStone;
uniform sampler2D uTexWood;
uniform sampler2D uTexSnowIce;
uniform sampler2D uStrokes;
out HALF vec4 finalColor;

void main() {
#ifdef CUT
    HALF float mist = opening();
#endif
    // Painted from the side the surface faces most
    HALF vec3 n = abs(normal);
    vec2 at = (n.y > max(n.x, n.z)) ? world.xz : (n.x > n.z) ? world.zy : world.xy;
    // Where the side changes the texture cannot tell by itself how fine it has to be.
    vec3 across = dFdx(world);
    vec3 along = dFdy(world);
    HALF float metre = 0.5 * log2(max(dot(across, across), dot(along, along)));
    HALF vec3 brush = vec3(1.0);
    if (mat > -0.12) {
        brush = textureLod(uTexSnowIce, at * 0.16, metre + log2(0.16 * float(textureSize(uTexSnowIce, 0).x))).rgb;
    } else if (mat > -0.225) {
        brush = textureLod(uTexStone, at * 0.24, metre + log2(0.24 * float(textureSize(uTexStone, 0).x))).rgb;
    } else if (mat < -0.275 && mat > -0.35) {
        brush = textureLod(uTexWood, at * 0.22, metre + log2(0.22 * float(textureSize(uTexWood, 0).x))).rgb;
    } else if (mat < -0.35 && mat > -0.45) {
        brush = vec3(0.62 + 0.76 * textureLod(uStrokes, at * 0.31, metre + 7.31).b);
    }
    // Snow covers the grain below it. The colour already counts on that being half bright.
    HALF vec3 paint = color * mix(brush, vec3(0.555), glow.a);
    HALF float dim = max(1.0 - dot(shade.xy, shade.xy), 0.0);
    paint *= 1.0 - vec3(0.58, 0.46, 0.32) * (dim * (2.0 - dim) * shade.z);
    finalColor = vec4(paint + glow.rgb, 1.0);
#ifdef CUT
    finalColor.rgb = mix(finalColor.rgb, MIST, mist);
#endif
}
