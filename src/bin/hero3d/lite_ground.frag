in vec3 world;
in vec2 at;
in HALF float lean;
in HALF float snowy;
in HALF vec3 gain;
in HALF vec3 glow;
in HALF vec4 shade;
in HALF vec4 even;
uniform sampler2D uPainting; // colour in sun and shade; a = 0 meadow, 0.5 earth or snow, 1 rock
uniform sampler2D uStrokes;  // height and lightness of the painted blades, strokes on earth and on snow (0.5 = none)
uniform sampler2D uTexCliff;
out HALF vec4 finalColor;

void main() {
    vec3 across = dFdx(world);
    vec3 along = dFdy(world);
    // Metres per pixel, as a power of 2. Neighbouring pixels may take other branches below, so no texture can
    // tell by itself how fine it has to be.
    HALF float metre = 0.5 * log2(max(dot(across, across), dot(along, along)));
#ifdef CUT
    HALF float mist = opening();
    if (mist > 0.99) {
        finalColor = vec4(MIST, 1.0);
        return;
    }
#endif
    HALF vec4 stroke = textureLod(uStrokes, world.xz / CARPET, metre + 6.0);
    // Each blade in the paint has the tone of the spot it roots in, like the real ones above it.
    HALF vec4 paint = textureLod(uPainting, at + CAMERA_SIDE * (stroke.r * lean), metre + 4.0);
    if (paint.a > 0.55 && lean > 0.0) {
        paint = textureLod(uPainting, at, metre + 4.0); // but none roots in the face of a cliff
    }
    HALF float blades = (0.88 + 0.17 * stroke.r) * (0.95 + 0.09 * stroke.g);
    HALF float bare = min(paint.a * 2.0, 1.0);
    // The hollows between drifts are bluer than their crests.
    HALF vec3 drift = 1.0 + (stroke.a * 2.0 - 1.0) * vec3(0.72, 0.44, 0.26);
    HALF vec3 color = paint.rgb * mix(vec3(blades), mix(vec3(stroke.b * 2.0), drift, snowy), bare);
    if (paint.a > 0.55) {
        // Strata of the cliffs, seen from the side they face
        vec2 face = abs(vec2(across.y * along.z - across.z * along.y, across.x * along.y - across.y * along.x));
        HALF float side = smoothstep(0.35, 0.65, face.x / (face.x + face.y + 1e-7));
        HALF vec3 rock = mix(textureLod(uTexCliff, world.xy * 0.14, metre + even.w).rgb, textureLod(uTexCliff, world.zy * 0.14, metre + even.w).rgb, side);
        color = mix(color, paint.rgb * rock * even.rgb, smoothstep(0.55, 0.90, paint.a));
    }
    HALF float dim = max(1.0 - dot(shade.xy, shade.xy), 0.0);
    color *= 1.0 - vec3(0.58, 0.46, 0.32) * (dim * (2.0 - dim) * shade.z);
    color += vec3(0.38, 0.11, 0.025) * (shade.w * max(1.0 - 0.33 * dot(shade.xy, shade.xy), 0.0));
    finalColor = vec4(color * gain + glow, 1.0);
#ifdef CUT
    finalColor.rgb = mix(finalColor.rgb, MIST, mist);
#endif
}
