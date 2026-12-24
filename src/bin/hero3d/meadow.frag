in HALF vec3 paint;
out HALF vec4 finalColor;

void main() {
    // Alpha 0 keeps the ink outlines of what lies behind out of the grass (`POST_FS`).
    finalColor = vec4(paint, 0.0);
}
