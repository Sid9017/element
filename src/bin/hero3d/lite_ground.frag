in vec3 world;
in vec2 at;
in vec2 brushed;
in HALF float lean;
in HALF vec3 gain;
in HALF vec3 glow;
in HALF float metre;
flat in HALF float facet;
#ifdef SNOWY
in HALF float snowy;
#endif
#ifdef NEAR
in HALF vec4 shade;
#endif
uniform sampler2D uPainting; // colour in sun and shade; a = 0 meadow, 0.5 earth or snow, 1 rock
uniform sampler2D uStrokes;  // height and lightness of the painted blades, strokes on earth and on snow (0.5 = none)
uniform sampler2D uTexCliff;
out HALF vec4 finalColor;

void main() {
#ifdef CUT
    HALF float mist = opening();
    if (mist > 0.99) {
        finalColor = vec4(MIST, 1.0);
        return;
    }
    HALF vec4 stroke = textureLod(uStrokes, brushed, metre + 6.0);
#else
    HALF vec4 stroke = texture(uStrokes, brushed);
#endif
    // Each blade in the paint has the tone of the spot it roots in, like the real ones above it.
    HALF vec4 paint = textureLod(uPainting, at + CAMERA_SIDE * (stroke.r * lean), metre + 4.0);
    HALF vec3 color;
    if (paint.a > 0.55) {
        paint = textureLod(uPainting, at, metre + 4.0); // but none roots in the face of a cliff
        // Strata of the cliffs, seen from the side each facet has
        HALF vec3 rock = textureLod(uTexCliff, (facet > 0.0 ? world.zy : world.xy) * 0.14, metre + CLIFF_FINE).rgb;
        color = paint.rgb * mix(vec3(stroke.b * 2.0), rock / CLIFF_TONE, smoothstep(0.55, 0.90, paint.a));
    } else {
        HALF vec3 bare = vec3(stroke.b * 2.0);
#ifdef SNOWY
        // The hollows between drifts are bluer than their crests.
        bare = mix(bare, 1.0 + (stroke.a * 2.0 - 1.0) * vec3(0.72, 0.44, 0.26), snowy);
#endif
        color = paint.rgb * mix(vec3((0.88 + 0.17 * stroke.r) * (0.95 + 0.09 * stroke.g)), bare, min(paint.a * 2.0, 1.0));
    }
#ifdef NEAR
    HALF float off = dot(shade.xy, shade.xy);
    if (off < 3.0) {
        HALF float dim = max(1.0 - off, 0.0);
        color *= 1.0 - vec3(0.58, 0.46, 0.32) * (dim * (2.0 - dim) * shade.z);
        color += vec3(0.38, 0.11, 0.025) * (shade.w * (1.0 - 0.33 * off));
    }
#endif
    finalColor = vec4(color * gain + glow, 1.0);
#ifdef CUT
    finalColor.rgb = mix(finalColor.rgb, MIST, mist);
#endif
}
