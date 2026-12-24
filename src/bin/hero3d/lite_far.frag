in HALF vec3 color;
in HALF vec3 patches;
in vec2 spot;
uniform sampler2D uStrokes;
uniform sampler2D uPlots; // the patches of the meadow
out HALF vec4 finalColor;

void main() {
    HALF float tone = texture(uPlots, spot * (CARPET / PLOTS)).r;
    finalColor = vec4((color + patches * (tone - 0.46)) * (0.90 + 0.20 * texture(uStrokes, spot).r), 1.0);
#ifdef CUT
    finalColor.rgb = mix(finalColor.rgb, MIST, opening());
#endif
}
