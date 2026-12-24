in vec3 world;
in float foot;
uniform vec4 camPos;
out vec4 finalColor;

void main() {
    if (veilCuts(veilAt(world, foot, camPos.xyz).x)) {
        discard;
    }
    finalColor = vec4(0.0);
}
